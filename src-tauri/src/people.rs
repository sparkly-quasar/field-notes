// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! More than one person on one server, each with a journal only they can open.
//!
//! The owner (person 1, `devices::OWNER`) is whoever installed Field Notes: their
//! journal is `journal.db` and nothing about it changes here. Everyone else is
//! listed in `people.json` and has their own folder, `people/<id>/`, holding their
//! own `journal.db`. Separate files rather than a person column in shared tables,
//! so a missed `WHERE` can't leak one person's entries into another's.
//!
//! ## The privacy rules
//!
//! 1. **The person comes from the device, never the request.** `devices.json` says
//!    whose device a token is; no portal command takes a person. A phone has no way
//!    to ask for someone else's journal.
//! 2. **Another person's journal is always encrypted, with a password they choose
//!    on their own device.** The server keeps the opened connection in memory and
//!    never writes the password anywhere, unless that person turns on "keep my
//!    journal unlocked on this server" (`keychain::set_person`). A restart forgets
//!    it and the journal locks again.
//! 3. **The owner can't read it.** The desktop app shows names, device counts and
//!    locked or unlocked, never entries, and there's no command that opens another
//!    person's journal without their password.
//! 4. **Wrong passwords are slowed down,** per device, so a phone can't be used to
//!    guess.
//! 5. **A PIN is a shortcut on one device, never a key on the server.** A person can
//!    set a short PIN on a device that already knows their password. The server
//!    seals the password under a fresh random key and hands the sealed copy to that
//!    device, keeping only the key and a stretched hash of the PIN (`pins.json` in
//!    their folder). Neither half opens anything alone: the owner, holding the
//!    server's files, has no sealed copy; someone holding the phone has no key, and
//!    the server forgets the key after [`PIN_TRIES`] wrong PINs. So the password
//!    stays the only thing that can be guessed offline, and it stays long.
//!
//! 6. **An open journal closes itself.** A person can lock their journal from their
//!    own device at any time, and it locks by itself once nobody has used it for a
//!    while ([`LOCK_CHOICES`], their choice, [`DEFAULT_LOCK_MINS`] unless they pick
//!    another). Only what reads or writes the journal counts as using it, not a
//!    phone checking in. A journal kept unlocked here (rule 2) stays open, except
//!    on a community server.
//! 7. **On a community server the password is never kept.** The owner can say this
//!    server hosts a community (`ServerPrefs::community_hosting`). Then nobody's
//!    password goes in the keychain (any that were are forgotten at once), and
//!    every journal locks when it isn't being used: "until a restart" isn't offered.
//!
//! 8. **A forgotten password has one way back, and only its person holds it.** A
//!    person can have a recovery code: random, long, shown once on their device and
//!    never written here. What the server keeps (`recovery.json` in their folder) is
//!    the password sealed under that code, which opens nothing without it, and at
//!    [`CODE_LEN`] random characters it can't be guessed offline. Making one needs
//!    the password; using one means choosing a new password, and replaces the code.
//!    With no code, the owner can let them start over ([`People::start_over`]):
//!    that opens nothing, and sets the locked journal aside rather than deleting it.
//!
//! The limit, said plainly in the app too: while a journal is unlocked it is open in
//! this program's memory, so someone with full control of the computer and the
//! skill to inspect a running process could reach it. Rules 6 and 7 shorten that
//! window; only encryption on the person's own device would close it.

use crate::{db, devices::OWNER, keychain, Db};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The shortest password a person may choose. Their journal can't be recovered
/// without it, and nobody else can reset it, so it's worth a real one.
pub const MIN_PASSWORD: usize = 8;
/// Wrong passwords allowed from one device before it has to wait.
const FREE_TRIES: u32 = 5;
/// A PIN is digits, this many or more (and at most [`MAX_PIN`]).
pub const MIN_PIN: usize = 4;
pub const MAX_PIN: usize = 12;
/// Wrong PINs allowed on one device before the server forgets that device's PIN
/// and only the password will do. Counted on disk, so a restart doesn't reset it.
pub const PIN_TRIES: u32 = 5;
/// How long a journal may sit open and unused before it locks itself, in minutes,
/// as a person may choose it. 0 is "only when the server restarts".
pub const LOCK_CHOICES: &[u32] = &[60, 8 * 60, 24 * 60, 0];
/// Unless they choose otherwise: long enough to outlast most sits without asking
/// for the password again, short enough that a journal doesn't stay open for days.
pub const DEFAULT_LOCK_MINS: u32 = 8 * 60;

/// A recovery code's characters (rule 8): no I, L, O or U, so it survives being
/// copied by hand. 32 of them, so each is 5 random bits.
const CODE_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// How many, shown in groups of four: 100 random bits.
const CODE_LEN: usize = 20;

/// One device's PIN (rule 5). `key` unseals the copy of the password that only that
/// device holds; on its own it opens nothing.
#[derive(Clone, Serialize, Deserialize)]
struct Pin {
    salt: String,
    hash: String,
    key: String,
    #[serde(default)]
    fails: u32,
}

#[derive(Clone, Serialize, Deserialize)]
struct Person {
    id: u32,
    name: String,
    created_at: u64,
    /// The password is kept in the keychain so the journal reopens after a restart.
    #[serde(default)]
    remembered: bool,
    /// Their choice from [`LOCK_CHOICES`]; `None` is [`DEFAULT_LOCK_MINS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lock_after: Option<u32>,
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    next_id: u32,
    people: Vec<Person>,
}

/// What the owner's Settings may see about a person: never entries.
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct PersonInfo {
    pub id: u32,
    pub name: String,
    pub created_at: u64,
    /// They've chosen a password and their journal exists.
    pub has_journal: bool,
    pub unlocked: bool,
    pub remembered: bool,
    /// They have a recovery code, so they can get past a forgotten password alone.
    pub recovery: bool,
}

/// `db_status` for another person's device.
#[derive(Serialize)]
pub struct PersonStatus {
    pub encrypted: bool,
    pub unlocked: bool,
    pub opening: bool,
    pub error: Option<String>,
    /// No journal yet: the phone asks them to choose a password.
    pub new_journal: bool,
    pub person_name: String,
    pub remembered: bool,
    /// The device asking has a PIN it can unlock with.
    pub pin: bool,
    /// They have a recovery code (rule 8).
    pub recovery: bool,
    /// Minutes unused before the journal locks itself; 0 is only on a restart.
    pub lock_after: u32,
    /// This server hosts a community (rule 7): no keeping the password, no
    /// "only on a restart".
    pub community: bool,
}

struct Tries {
    fails: u32,
    until: Option<Instant>,
}

pub struct People {
    file: PathBuf,
    dir: PathBuf,
    reg: Mutex<Registry>,
    dbs: Mutex<HashMap<u32, Arc<Db>>>,
    tries: Mutex<HashMap<u64, Tries>>,
    /// Held while `pins.json` is read and rewritten.
    pins: Mutex<()>,
    /// When each open journal was last read or written (rule 6). Only in memory.
    used: Mutex<HashMap<u32, Instant>>,
    /// Rule 7. Mirrors `ServerPrefs::community_hosting`; set at launch and when it changes.
    community: std::sync::atomic::AtomicBool,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl People {
    /// `dir` is the app's data folder, beside the owner's `journal.db`.
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("people.json");
        let reg = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str::<Registry>(&s).ok())
            .unwrap_or_default();
        People {
            file,
            dir: dir.to_path_buf(),
            reg: Mutex::new(reg),
            dbs: Mutex::new(HashMap::new()),
            tries: Mutex::new(HashMap::new()),
            pins: Mutex::new(()),
            used: Mutex::new(HashMap::new()),
            community: std::sync::atomic::AtomicBool::new(false),
        }
    }

    fn save(&self, reg: &Registry) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(reg).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.file).map_err(|e| e.to_string())
    }

    fn folder(&self, id: u32) -> PathBuf {
        self.dir.join("people").join(id.to_string())
    }

    pub fn journal_path(&self, id: u32) -> PathBuf {
        self.folder(id).join("journal.db")
    }

    /// A person other than the owner, who is still on the list.
    pub fn exists(&self, id: u32) -> bool {
        id != OWNER && self.reg.lock().unwrap().people.iter().any(|p| p.id == id)
    }

    pub fn name(&self, id: u32) -> Option<String> {
        self.reg.lock().unwrap().people.iter().find(|p| p.id == id).map(|p| p.name.clone())
    }

    fn info(&self, p: &Person) -> PersonInfo {
        PersonInfo {
            id: p.id,
            name: p.name.clone(),
            created_at: p.created_at,
            has_journal: self.journal_path(p.id).exists(),
            unlocked: self.dbs.lock().unwrap().get(&p.id).is_some_and(|d| d.is_unlocked()),
            remembered: p.remembered,
            recovery: self.recovery_path(p.id).exists(),
        }
    }

    pub fn list(&self) -> Vec<PersonInfo> {
        let people = self.reg.lock().unwrap().people.clone();
        people.iter().map(|p| self.info(p)).collect()
    }

    /// Add a person. Their journal doesn't exist until they choose a password.
    pub fn add(&self, name: &str) -> Result<PersonInfo, String> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err("Give them a name you'll recognise.".into());
        }
        let mut reg = self.reg.lock().unwrap();
        if reg.people.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("There's already someone called {name}."));
        }
        reg.next_id = reg.next_id.max(OWNER) + 1;
        let p = Person { id: reg.next_id, name, created_at: now(), remembered: false, lock_after: None };
        reg.people.push(p.clone());
        self.save(&reg)?;
        drop(reg);
        Ok(self.info(&p))
    }

    /// Change how a person appears to everyone else on this server. They do this
    /// themselves, from their own device; `taken` is everyone else's name (the
    /// owner's included), so two people never look the same in a tag.
    pub fn rename(&self, id: u32, name: &str, taken: &[String]) -> Result<String, String> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err("Give a name others here will recognise.".into());
        }
        if taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
            return Err(format!("There's already someone called {name}."));
        }
        let mut reg = self.reg.lock().unwrap();
        let Some(p) = reg.people.iter_mut().find(|p| p.id == id) else {
            return Err("No such person.".into());
        };
        p.name = name.clone();
        self.save(&reg)?;
        Ok(name)
    }

    /// Remove a person and delete their journal. The caller un-pairs their devices.
    pub fn remove(&self, id: u32) -> Result<(), String> {
        if id == OWNER {
            return Err("The owner can't be removed.".into());
        }
        let mut reg = self.reg.lock().unwrap();
        if !reg.people.iter().any(|p| p.id == id) {
            return Err("No such person.".into());
        }
        // Close their journal before deleting the file under it.
        if let Some(db) = self.dbs.lock().unwrap().remove(&id) {
            *db.conn.lock().unwrap() = None;
        }
        let folder = self.folder(id);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(|e| format!("Couldn't delete their journal: {e}"))?;
        }
        let _ = keychain::forget_person(id);
        self.used.lock().unwrap().remove(&id);
        reg.people.retain(|p| p.id != id);
        self.save(&reg)
    }

    /// Remove everyone: used when the whole server's data is erased.
    pub fn remove_all(&self) {
        let ids: Vec<u32> = self.reg.lock().unwrap().people.iter().map(|p| p.id).collect();
        for id in ids {
            let _ = self.remove(id);
        }
        let _ = std::fs::remove_dir_all(self.dir.join("people"));
    }

    /// That person's journal, open or locked. `None` for the owner (use the app's
    /// `Db`) and for anyone not on the list.
    pub fn db(&self, id: u32) -> Option<Arc<Db>> {
        if !self.exists(id) {
            return None;
        }
        let mut dbs = self.dbs.lock().unwrap();
        Some(dbs.entry(id).or_insert_with(|| Arc::new(Db::new(None, self.journal_path(id)))).clone())
    }

    /// `device` is the one asking, for whether it has a PIN.
    pub fn status(&self, id: u32, device: u64) -> Option<PersonStatus> {
        let db = self.db(id)?;
        let reg = self.reg.lock().unwrap();
        let p = reg.people.iter().find(|p| p.id == id)?;
        Some(PersonStatus {
            encrypted: true,
            unlocked: db.is_unlocked(),
            opening: false,
            error: None,
            new_journal: !db.path.exists(),
            person_name: p.name.clone(),
            remembered: p.remembered,
            pin: self.read_pins(id).contains_key(&device),
            recovery: self.recovery_path(id).exists(),
            lock_after: self.lock_mins(p),
            community: self.is_community(),
        })
    }

    // ---- locking (rules 6 and 7) ----

    pub fn is_community(&self) -> bool {
        self.community.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Rule 7. Turning it on forgets every kept password at once, so what the
    /// owner sees in Settings ("passwords aren't kept") is true from that moment.
    pub fn set_community(&self, on: bool) -> Result<(), String> {
        self.community.store(on, std::sync::atomic::Ordering::SeqCst);
        if !on {
            return Ok(());
        }
        let mut reg = self.reg.lock().unwrap();
        let mut changed = false;
        for p in reg.people.iter_mut().filter(|p| p.remembered) {
            let _ = keychain::forget_person(p.id);
            p.remembered = false;
            changed = true;
        }
        if changed {
            self.save(&reg)?;
        }
        Ok(())
    }

    /// Minutes, as the person sees their choice. On a community server "only on a
    /// restart" isn't allowed, so it reads as the default.
    fn lock_mins(&self, p: &Person) -> u32 {
        match p.lock_after.unwrap_or(DEFAULT_LOCK_MINS) {
            0 if self.is_community() => DEFAULT_LOCK_MINS,
            m => m,
        }
    }

    /// How long this journal may sit unused, or `None` if it never locks itself.
    fn idle_limit(&self, p: &Person) -> Option<Duration> {
        if p.remembered && !self.is_community() {
            return None; // They chose to keep it open here (rule 2).
        }
        match self.lock_mins(p) {
            0 => None,
            m => Some(Duration::from_secs(u64::from(m) * 60)),
        }
    }

    /// Their choice of how soon it locks, from their own device.
    pub fn set_lock_after(&self, id: u32, minutes: u32) -> Result<(), String> {
        if !LOCK_CHOICES.contains(&minutes) {
            return Err("That isn't one of the choices.".into());
        }
        if minutes == 0 && self.is_community() {
            return Err("This server hosts a community, so journals always lock when they're not in use.".into());
        }
        let mut reg = self.reg.lock().unwrap();
        let p = reg.people.iter_mut().find(|p| p.id == id).ok_or("No such person.")?;
        p.lock_after = (minutes != DEFAULT_LOCK_MINS).then_some(minutes);
        self.save(&reg)
    }

    /// Their journal was just read or written.
    pub fn touch(&self, id: u32) {
        self.touch_at(id, Instant::now());
    }

    fn touch_at(&self, id: u32, at: Instant) {
        self.used.lock().unwrap().insert(id, at);
    }

    /// Close this person's journal now. Locking one that's already locked is fine.
    pub fn lock(&self, id: u32) {
        if let Some(db) = self.dbs.lock().unwrap().get(&id) {
            *db.conn.lock().unwrap() = None;
        }
        self.used.lock().unwrap().remove(&id);
    }

    /// Lock every journal unused for longer than its person allows. Returns whose
    /// were locked. Called once a minute (`lib.rs`).
    pub fn lock_idle(&self, now: Instant) -> Vec<u32> {
        let people = self.reg.lock().unwrap().people.clone();
        let mut locked = Vec::new();
        for p in &people {
            let open = self.dbs.lock().unwrap().get(&p.id).is_some_and(|d| d.is_unlocked());
            let Some(limit) = self.idle_limit(p).filter(|_| open) else { continue };
            // Open with no use on record (kept unlocked, then that was turned
            // off): the clock starts now rather than locking out of the blue.
            let last = *self.used.lock().unwrap().entry(p.id).or_insert(now);
            if now.saturating_duration_since(last) >= limit {
                self.lock(p.id);
                locked.push(p.id);
            }
        }
        locked
    }

    /// How long this device must wait before another try, if at all.
    fn wait(&self, device: u64) -> Option<Duration> {
        let tries = self.tries.lock().unwrap();
        let t = tries.get(&device)?;
        t.until.and_then(|u| u.checked_duration_since(Instant::now()))
    }

    fn failed(&self, device: u64) {
        let mut tries = self.tries.lock().unwrap();
        let t = tries.entry(device).or_insert(Tries { fails: 0, until: None });
        t.fails += 1;
        if t.fails >= FREE_TRIES {
            // 30 s, then doubling, capped at an hour.
            let secs = 30u64.saturating_mul(1 << (t.fails - FREE_TRIES).min(7)).min(3600);
            t.until = Some(Instant::now() + Duration::from_secs(secs));
        }
    }

    /// Open (or, the first time, create) this person's journal with their password.
    /// Returns the journal so the caller can load the dose reference into it.
    pub fn unlock(&self, id: u32, device: u64, password: &str) -> Result<Arc<Db>, String> {
        let db = self.db(id).ok_or("No such person.")?;
        if db.is_unlocked() {
            return Ok(db);
        }
        if let Some(w) = self.wait(device) {
            return Err(format!("Too many wrong passwords. Try again in {} seconds.", w.as_secs().max(1)));
        }
        let conn = if db.path.exists() {
            match db::open(&db.path, Some(password)) {
                Ok(c) => c,
                Err(_) => {
                    self.failed(device);
                    return Err("That password didn't open your journal.".into());
                }
            }
        } else {
            if password.chars().count() < MIN_PASSWORD {
                return Err(format!("Choose a password of at least {MIN_PASSWORD} characters."));
            }
            if let Some(dir) = db.path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            db::open(&db.path, Some(password)).map_err(|e| format!("Couldn't create your journal: {e}"))?
        };
        self.tries.lock().unwrap().remove(&device);
        let mut guard = db.conn.lock().unwrap();
        if guard.is_none() {
            *guard = Some(conn);
        }
        drop(guard);
        self.touch(id);
        Ok(db)
    }

    /// Keep (or stop keeping) this person's password in the keychain, so their
    /// journal reopens by itself after a restart. Only from their own device.
    pub fn set_remember(&self, id: u32, device: u64, remember: bool, password: Option<&str>) -> Result<(), String> {
        let db = self.db(id).ok_or("No such person.")?;
        if remember && self.is_community() {
            return Err("This server hosts a community, so it never keeps anyone's password.".into());
        }
        if remember {
            let pw = password.filter(|p| !p.is_empty()).ok_or("Type your password to keep it on the server.")?;
            if let Some(w) = self.wait(device) {
                return Err(format!("Too many wrong passwords. Try again in {} seconds.", w.as_secs().max(1)));
            }
            // Prove it's the right one before storing it.
            if db::open(&db.path, Some(pw)).is_err() {
                self.failed(device);
                return Err("That password didn't open your journal.".into());
            }
            keychain::set_person(id, pw)?;
        } else {
            keychain::forget_person(id)?;
        }
        let mut reg = self.reg.lock().unwrap();
        if let Some(p) = reg.people.iter_mut().find(|p| p.id == id) {
            p.remembered = remember;
        }
        self.save(&reg)
    }

    /// Change this person's password, from their own device. Their journal is
    /// re-encrypted under the new one. Needs the current password even though the
    /// journal is open: an unlocked phone left on a table shouldn't be enough to
    /// lock its owner out.
    pub fn change_password(&self, id: u32, device: u64, current: &str, new: &str) -> Result<(), String> {
        let db = self.db(id).ok_or("No such person.")?;
        if let Some(w) = self.wait(device) {
            return Err(format!("Too many wrong passwords. Try again in {} seconds.", w.as_secs().max(1)));
        }
        if new.chars().count() < MIN_PASSWORD {
            return Err(format!("Choose a new password of at least {MIN_PASSWORD} characters."));
        }
        if new == current {
            return Err("That's the password you already have.".into());
        }
        // Hold the connection's lock throughout, so another device of theirs waits
        // for a moment rather than finding the journal closed and showing "locked".
        let mut guard = db.conn.lock().unwrap();
        if guard.is_none() {
            return Err(Db::locked_err());
        }
        if db::open(&db.path, Some(current)).is_err() {
            self.failed(device);
            return Err("That isn't your current password.".into());
        }
        self.tries.lock().unwrap().remove(&device);
        *guard = None; // release the file so it can be rewritten
        if let Err(e) = db::convert(&db.path, Some(current), Some(new)) {
            // Not changed: reopen with the old one so they aren't left locked out.
            *guard = db::open(&db.path, Some(current)).ok();
            return Err(format!("Couldn't change your password: {e}"));
        }
        *guard = Some(db::open(&db.path, Some(new)).map_err(|e| e.to_string())?);
        drop(guard);
        // Every device's sealed copy is of the old password now. Forget their PINs
        // so they ask for the password once and can set a PIN again.
        let _ = self.write_pins(id, &HashMap::new());
        // So is what the recovery code opens. Their device asks for a new code.
        let _ = remove_if_there(&self.recovery_path(id));
        // Keep a remembered password in step, or the next restart can't open it.
        // If the keychain won't take it, stop remembering rather than keep a stale one.
        let mut reg = self.reg.lock().unwrap();
        if let Some(p) = reg.people.iter_mut().find(|p| p.id == id && p.remembered) {
            if keychain::set_person(id, new).is_err() {
                let _ = keychain::forget_person(id);
                p.remembered = false;
                self.save(&reg)?;
            }
        }
        Ok(())
    }

    // ---- a PIN on one device (rule 5) ----

    fn pins_path(&self, id: u32) -> PathBuf {
        self.folder(id).join("pins.json")
    }

    fn read_pins(&self, id: u32) -> HashMap<u64, Pin> {
        std::fs::read_to_string(self.pins_path(id))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn write_pins(&self, id: u32, pins: &HashMap<u64, Pin>) -> Result<(), String> {
        let path = self.pins_path(id);
        if pins.is_empty() {
            return remove_if_there(&path);
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(pins).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Set a PIN for this device, proving the password first. Returns the sealed
    /// copy of the password for the device to keep; the server never stores it.
    pub fn set_pin(&self, id: u32, device: u64, password: &str, pin: &str) -> Result<String, String> {
        let db = self.db(id).ok_or("No such person.")?;
        let pin = pin.trim();
        if pin.len() < MIN_PIN || pin.len() > MAX_PIN || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("Choose a PIN of {MIN_PIN} to {MAX_PIN} digits."));
        }
        if let Some(w) = self.wait(device) {
            return Err(format!("Too many wrong passwords. Try again in {} seconds.", w.as_secs().max(1)));
        }
        if !db.path.exists() || db::open(&db.path, Some(password)).is_err() {
            self.failed(device);
            return Err("That password didn't open your journal.".into());
        }
        self.tries.lock().unwrap().remove(&device);
        let (key, sealed) = seal(password)?;
        let salt = crate::devices::new_token()?;
        let rec = Pin { hash: crate::owner_auth::stretch(&salt, pin), salt, key, fails: 0 };
        let _g = self.pins.lock().unwrap();
        let mut pins = self.read_pins(id);
        pins.insert(device, rec);
        self.write_pins(id, &pins)?;
        Ok(sealed)
    }

    /// Turn this device's PIN off. Turning off one that isn't on is fine.
    pub fn forget_pin(&self, id: u32, device: u64) -> Result<(), String> {
        let _g = self.pins.lock().unwrap();
        let mut pins = self.read_pins(id);
        if pins.remove(&device).is_some() {
            self.write_pins(id, &pins)?;
        }
        Ok(())
    }

    /// Open this person's journal with this device's PIN and the sealed password
    /// the device kept. [`PIN_TRIES`] wrong PINs and the PIN is gone.
    pub fn unlock_with_pin(&self, id: u32, device: u64, pin: &str, sealed: &str) -> Result<Arc<Db>, String> {
        let db = self.db(id).ok_or("No such person.")?;
        if db.is_unlocked() {
            return Ok(db);
        }
        let _g = self.pins.lock().unwrap();
        let mut pins = self.read_pins(id);
        let gone = || "This device's PIN is off. Unlock with your password, then you can set a PIN again.".to_string();
        let rec = pins.get_mut(&device).ok_or_else(gone)?;
        let right = crate::devices::constant_time_eq(&rec.hash, &crate::owner_auth::stretch(&rec.salt, pin.trim()));
        if !right {
            rec.fails += 1;
            if rec.fails >= PIN_TRIES {
                pins.remove(&device);
                self.write_pins(id, &pins)?;
                return Err("That's not your PIN, and that was the last try. Unlock with your password.".into());
            }
            let left = PIN_TRIES - rec.fails;
            self.write_pins(id, &pins)?;
            return Err(format!("That's not your PIN. {left} tr{} left before it turns off.", if left == 1 { "y" } else { "ies" }));
        }
        // The right PIN, but the sealed copy must still open the journal: it won't
        // if it was tampered with or the password changed some other way.
        let conn = unseal(&rec.key, sealed).and_then(|pw| db::open(&db.path, Some(&pw)).ok());
        let Some(conn) = conn else {
            pins.remove(&device);
            self.write_pins(id, &pins)?;
            return Err(gone());
        };
        if rec.fails > 0 {
            rec.fails = 0;
            self.write_pins(id, &pins)?;
        }
        drop(_g);
        let mut guard = db.conn.lock().unwrap();
        if guard.is_none() {
            *guard = Some(conn);
        }
        drop(guard);
        self.touch(id);
        Ok(db)
    }

    // ---- a forgotten password (rule 8) ----

    fn recovery_path(&self, id: u32) -> PathBuf {
        self.folder(id).join("recovery.json")
    }

    /// Make a recovery code, proving the password first. Returned once, for the
    /// person to write down; it replaces any code they had.
    pub fn set_recovery(&self, id: u32, device: u64, password: &str) -> Result<String, String> {
        let db = self.db(id).ok_or("No such person.")?;
        if let Some(w) = self.wait(device) {
            return Err(format!("Too many wrong passwords. Try again in {} seconds.", w.as_secs().max(1)));
        }
        if !db.path.exists() || db::open(&db.path, Some(password)).is_err() {
            self.failed(device);
            return Err("That password didn't open your journal.".into());
        }
        self.tries.lock().unwrap().remove(&device);
        let code = new_code()?;
        let rec = Recovery { sealed: seal_with(&code_key(&code), password)? };
        let path = self.recovery_path(id);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(&rec).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(code)
    }

    /// Open this person's journal with their recovery code and give it a new
    /// password. Wrong codes count towards the same wait as wrong passwords.
    /// Returns the journal, and the code that replaces the one just used (`None` if
    /// it couldn't be made: the new password works, and they can ask for a code later).
    pub fn recover(&self, id: u32, device: u64, code: &str, new: &str) -> Result<(Arc<Db>, Option<String>), String> {
        let db = self.db(id).ok_or("No such person.")?;
        if let Some(w) = self.wait(device) {
            return Err(format!("Too many wrong tries. Try again in {} seconds.", w.as_secs().max(1)));
        }
        if new.chars().count() < MIN_PASSWORD {
            return Err(format!("Choose a new password of at least {MIN_PASSWORD} characters."));
        }
        let rec: Recovery = std::fs::read_to_string(self.recovery_path(id))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .ok_or("This journal has no recovery code.")?;
        let opened = clean_code(code)
            .and_then(|c| unseal(&code_key(&c), &rec.sealed))
            .filter(|_| db.path.exists())
            .and_then(|pw| db::open(&db.path, Some(&pw)).ok().map(|conn| (pw, conn)));
        let Some((old, conn)) = opened else {
            self.failed(device);
            return Err("That recovery code didn't open your journal. Check it and try again.".into());
        };
        self.tries.lock().unwrap().remove(&device);
        {
            let mut guard = db.conn.lock().unwrap();
            if guard.is_none() {
                *guard = Some(conn);
            }
        }
        // The "new" password may be the one they'd forgotten: then it's already right.
        if new != old {
            if let Err(e) = self.change_password(id, device, &old, new) {
                self.lock(id); // As it was: still locked, and the code still works.
                return Err(e);
            }
        }
        self.touch(id);
        Ok((db, self.set_recovery(id, device, new).ok()))
    }

    /// For someone with no password, PIN or code: put their locked journal aside and
    /// let them choose a password for a new one, from the devices they already have.
    /// The owner does this at the computer. It opens nothing and deletes nothing of
    /// what they wrote: returns the folder the old journal is now in, where its
    /// password still opens it. Refused while it's open, when they can still get
    /// their entries out.
    pub fn start_over(&self, id: u32) -> Result<PathBuf, String> {
        let db = self.db(id).ok_or("No such person.")?;
        // Held throughout, so nothing opens it halfway.
        let guard = db.conn.lock().unwrap();
        if guard.is_some() {
            return Err("Their journal is open right now. Ask them to export anything they want to keep and lock it first.".into());
        }
        if !db.path.exists() {
            return Err("They don't have a journal yet. Their phone will ask them to choose a password.".into());
        }
        let folder = self.folder(id);
        let aside = (0..)
            .map(|n| folder.join(format!("set-aside-{}{}", now(), if n == 0 { String::new() } else { format!("-{n}") })))
            .find(|p| !p.exists())
            .unwrap();
        std::fs::create_dir(&aside).map_err(|e| format!("Couldn't set their journal aside: {e}"))?;
        // The -wal and -shm files, if a crash left them, hold part of the journal and
        // go with it, under the same names. The journal goes last: until it moves,
        // this is still their journal, so on any failure put the others back.
        let mut moved: Vec<&str> = Vec::new();
        for name in ["journal.db-wal", "journal.db-shm", "journal.db"] {
            if !folder.join(name).exists() {
                continue;
            }
            if let Err(e) = std::fs::rename(folder.join(name), aside.join(name)) {
                for m in moved {
                    let _ = std::fs::rename(aside.join(m), folder.join(m));
                }
                let _ = std::fs::remove_dir(&aside);
                return Err(format!("Couldn't set their journal aside: {e}"));
            }
            moved.push(name);
        }
        // Any recovery code still belongs to the old journal, so it stays with it.
        let recovery = self.recovery_path(id);
        if recovery.exists() {
            std::fs::rename(&recovery, aside.join("recovery.json")).map_err(|e| e.to_string())?;
        }
        {
            let _g = self.pins.lock().unwrap();
            self.write_pins(id, &HashMap::new())?;
        }
        drop(guard);
        let _ = keychain::forget_person(id);
        let mut reg = self.reg.lock().unwrap();
        if let Some(p) = reg.people.iter_mut().find(|p| p.id == id) {
            p.remembered = false;
        }
        self.save(&reg)?;
        Ok(aside)
    }

    /// A copy of this person's journal, for them to keep: still encrypted with
    /// their password, so it's as private on their phone as it is here. It opens
    /// in Field Notes on any computer (Settings, Restore a backup) with that password.
    pub fn backup(&self, id: u32) -> Result<Vec<u8>, String> {
        let db = self.db(id).ok_or("No such person.")?;
        let mut name = [0u8; 8];
        getrandom::getrandom(&mut name).map_err(|e| e.to_string())?;
        let hex: String = name.iter().map(|b| format!("{b:02x}")).collect();
        // Beside their journal, so it never sits anywhere less private than that.
        let tmp = self.folder(id).join(format!("backup-{hex}.tmp"));
        let made = db.with(|c| db::backup_to(c, &tmp));
        let bytes = made.and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&tmp);
        bytes
    }

    /// At launch: reopen every journal whose person chose to keep it unlocked here.
    /// Returns the ones that opened, for the dose reference to be loaded into.
    pub fn open_remembered(&self) -> Vec<Arc<Db>> {
        if self.is_community() {
            return Vec::new(); // Rule 7; `set_community` already forgot them.
        }
        let ids: Vec<u32> = self.reg.lock().unwrap().people.iter().filter(|p| p.remembered).map(|p| p.id).collect();
        let mut opened = Vec::new();
        for id in ids {
            let Some(db) = self.db(id) else { continue };
            let Some(pw) = keychain::get_person(id) else { continue };
            if let Ok(c) = db::open(&db.path, Some(&pw)) {
                *db.conn.lock().unwrap() = Some(c);
                opened.push(db);
            }
        }
        opened
    }

    /// Whose journals are open only in memory, so a restart would lock them until
    /// they unlock them again from their own device. For the owner's update prompt,
    /// which shows only names and locked-or-unlocked: what Settings already shows (rule 3).
    /// `except` is the person asking, whose own journal locking is their call.
    pub fn would_lock(&self, except: u32) -> Vec<String> {
        self.list().into_iter().filter(|p| p.id != except && p.unlocked && !p.remembered).map(|p| p.name).collect()
    }

    /// Who has a session that hasn't been ended, among the journals open right now.
    /// Only whether one is open: never its title or anything else in it. A locked
    /// journal can't be read, and nobody can be mid-session in one.
    pub fn in_session(&self) -> Vec<u32> {
        let open: Vec<(u32, Arc<Db>)> = self.dbs.lock().unwrap().iter().map(|(id, d)| (*id, d.clone())).collect();
        open.into_iter()
            .filter(|(_, d)| {
                d.with(|c| {
                    c.query_row(
                        "SELECT EXISTS(SELECT 1 FROM experiences WHERE kind = 'session' AND ended_at IS NULL)",
                        [],
                        |r| r.get::<_, bool>(0),
                    )
                })
                .unwrap_or(false)
            })
            .map(|(id, _)| id)
            .collect()
    }
}

/// Sealing a password for one device's PIN (rule 5). A fresh random key per seal,
/// used once, as a SHA-256 keystream; padded to a multiple of 256 bytes so the
/// sealed copy doesn't give away the password's length. A wrong or altered copy
/// unseals to something that doesn't open the journal, which is all that's checked.
fn keystream(key: &[u8], data: &mut [u8]) {
    use sha2::{Digest, Sha256};
    for (i, chunk) in data.chunks_mut(32).enumerate() {
        let block = Sha256::new().chain_update(key).chain_update((i as u64).to_le_bytes()).finalize();
        chunk.iter_mut().zip(block.iter()).for_each(|(b, k)| *b ^= k);
    }
}

/// Returns (the key, hex, for the server; the sealed password, base64, for the device).
fn seal(password: &str) -> Result<(String, String), String> {
    let key = crate::devices::new_token()?;
    let sealed = seal_with(&key, password)?;
    Ok((key, sealed))
}

/// Seal under a key (hex) that must never be used for anything else.
fn seal_with(key_hex: &str, password: &str) -> Result<String, String> {
    use base64::Engine;
    let key = unhex(key_hex).ok_or("Couldn't seal the password.")?;
    let pw = password.as_bytes();
    let len = u16::try_from(pw.len()).map_err(|_| "That password is too long to use with a PIN or a recovery code.")?;
    let mut buf = vec![0u8; (pw.len() + 2).div_ceil(256) * 256];
    getrandom::getrandom(&mut buf).map_err(|e| e.to_string())?;
    buf[..2].copy_from_slice(&len.to_le_bytes());
    buf[2..2 + pw.len()].copy_from_slice(pw);
    keystream(&key, &mut buf);
    Ok(base64::engine::general_purpose::STANDARD.encode(buf))
}

fn unhex(hex: &str) -> Option<Vec<u8>> {
    (0..hex.len()).step_by(2).map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

/// What `recovery.json` holds (rule 8): the password, sealed under the code.
#[derive(Serialize, Deserialize)]
struct Recovery {
    sealed: String,
}

/// A fresh code, as it's shown: `XXXX-XXXX-XXXX-XXXX-XXXX`.
fn new_code() -> Result<String, String> {
    let mut raw = [0u8; CODE_LEN];
    getrandom::getrandom(&mut raw).map_err(|e| e.to_string())?;
    let chars: Vec<char> = raw.iter().map(|b| CODE_ALPHABET[(b & 31) as usize] as char).collect();
    Ok(chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
}

/// A code as typed, put back the way it was shown: any case, with or without the
/// dashes, and the letters the alphabet leaves out read as the digits they look like.
/// `None` if it can't be one.
fn clean_code(typed: &str) -> Option<String> {
    let chars: Vec<char> = typed
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    let good = chars.len() == CODE_LEN && chars.iter().all(|c| c.is_ascii() && CODE_ALPHABET.contains(&(*c as u8)));
    good.then(|| chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
}

/// The key a code seals with. Every code is random and seals once.
fn code_key(code: &str) -> String {
    crate::owner_auth::stretch("fieldnotes-recovery", code)
}

fn remove_if_there(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn unseal(key_hex: &str, sealed: &str) -> Option<String> {
    use base64::Engine;
    let key = unhex(key_hex)?;
    let mut buf = base64::engine::general_purpose::STANDARD.decode(sealed.trim()).ok()?;
    if buf.len() < 2 {
        return None;
    }
    keystream(&key, &mut buf);
    let len = u16::from_le_bytes([buf[0], buf[1]]) as usize;
    String::from_utf8(buf.get(2..2 + len)?.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(tag: &str) -> People {
        let dir = std::env::temp_dir().join(format!("fn-people-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        People::load(&dir)
    }

    #[test]
    fn a_new_person_chooses_a_password_and_only_that_password_opens_it() {
        let p = people("pw");
        let sam = p.add("Sam").unwrap();
        assert_eq!(sam.id, 2);
        assert!(!sam.has_journal && !sam.unlocked);
        assert!(p.status(2, 7).unwrap().new_journal);

        // Too short to be the only key to a journal nobody can recover.
        assert!(p.unlock(2, 7, "short").err().unwrap().contains("at least"));
        p.unlock(2, 7, "correct horse battery").unwrap();
        assert!(p.list()[0].has_journal && p.list()[0].unlocked);
        // Encrypted on disk.
        assert!(db::is_encrypted(&p.journal_path(2)));

        // Locked again (a restart), the wrong password doesn't open it.
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        assert!(p.unlock(2, 7, "wrong password").is_err());
        assert!(!p.db(2).unwrap().is_unlocked());
        p.unlock(2, 7, "correct horse battery").unwrap();
        assert!(p.db(2).unwrap().is_unlocked());
    }

    #[test]
    fn a_journal_left_unused_locks_itself_and_using_it_keeps_it_open() {
        let p = people("idle");
        p.add("Sam").unwrap();
        p.unlock(2, 7, "correct horse battery").unwrap();
        let t0 = Instant::now();
        let hour = Duration::from_secs(3600);
        p.touch_at(2, t0);
        // Not yet: the default is eight hours.
        assert!(p.lock_idle(t0 + 7 * hour).is_empty());
        assert!(p.db(2).unwrap().is_unlocked());
        // Used at seven hours, so eight hours after that it's still open...
        p.touch_at(2, t0 + 7 * hour);
        assert!(p.lock_idle(t0 + 14 * hour).is_empty());
        // ...and at fifteen it locks, and says whose.
        assert_eq!(p.lock_idle(t0 + 15 * hour), vec![2]);
        assert!(!p.db(2).unwrap().is_unlocked());
        assert_eq!(p.status(2, 7).unwrap().lock_after, DEFAULT_LOCK_MINS);
    }

    #[test]
    fn each_person_chooses_how_soon_and_only_from_the_list() {
        let p = people("choose");
        p.add("Sam").unwrap();
        p.unlock(2, 7, "correct horse battery").unwrap();
        assert!(p.set_lock_after(2, 5).is_err(), "not a choice");
        p.set_lock_after(2, 60).unwrap();
        assert_eq!(p.status(2, 7).unwrap().lock_after, 60);
        let t0 = Instant::now();
        p.touch_at(2, t0);
        assert_eq!(p.lock_idle(t0 + Duration::from_secs(61 * 60)), vec![2]);

        // "Only on a restart": never by itself. The choice survives a reload.
        p.unlock(2, 7, "correct horse battery").unwrap();
        p.set_lock_after(2, 0).unwrap();
        p.touch_at(2, t0);
        assert!(p.lock_idle(t0 + Duration::from_secs(30 * 24 * 3600)).is_empty());
        assert_eq!(People::load(&p.dir).status(2, 7).unwrap().lock_after, 0);
    }

    #[test]
    fn locking_by_hand_closes_it_now_and_twice_is_fine() {
        let p = people("lock");
        p.add("Sam").unwrap();
        p.unlock(2, 7, "correct horse battery").unwrap();
        p.lock(2);
        p.lock(2);
        assert!(!p.db(2).unwrap().is_unlocked());
        // Their PIN-free way back in is the password, as after a restart.
        p.unlock(2, 7, "correct horse battery").unwrap();
        assert!(p.db(2).unwrap().is_unlocked());
    }

    #[test]
    fn a_community_server_keeps_no_password_and_always_locks() {
        let p = people("community");
        p.add("Sam").unwrap();
        p.unlock(2, 7, "correct horse battery").unwrap();
        p.set_lock_after(2, 0).unwrap();
        // Kept unlocked here, as a household server allows. (Set directly: the
        // keychain isn't there in tests.)
        p.reg.lock().unwrap().people[0].remembered = true;
        let t0 = Instant::now();
        p.touch_at(2, t0);
        assert!(p.lock_idle(t0 + Duration::from_secs(48 * 3600)).is_empty(), "kept open by their choice");

        p.set_community(true).unwrap();
        let st = p.status(2, 7).unwrap();
        assert!(st.community);
        assert!(!st.remembered, "turning it on forgets kept passwords at once");
        assert_eq!(st.lock_after, DEFAULT_LOCK_MINS, "'only on a restart' reads as the default");
        assert!(!People::load(&p.dir).list()[0].remembered, "and that's saved");
        assert!(p.set_remember(2, 7, true, Some("correct horse battery")).unwrap_err().contains("community"));
        assert!(p.set_lock_after(2, 0).unwrap_err().contains("community"));
        assert!(p.open_remembered().is_empty());
        assert_eq!(p.lock_idle(t0 + Duration::from_secs(9 * 3600)), vec![2]);
    }

    #[test]
    fn a_person_renames_themselves_and_the_new_name_sticks() {
        let p = people("rename");
        p.add("Sam").unwrap();
        p.add("Kit").unwrap();
        assert_eq!(p.rename(2, "  Samira  ", &["Ari".into(), "Kit".into()]).unwrap(), "Samira");
        assert_eq!(p.name(2).as_deref(), Some("Samira"));
        assert_eq!(p.name(3).as_deref(), Some("Kit"), "nobody else is touched");
        // Not someone else's name, any case, and not blank.
        assert!(p.rename(2, "kit", &["Ari".into(), "Kit".into()]).is_err());
        assert!(p.rename(2, "  ", &[]).is_err());
        assert!(p.rename(OWNER, "Ari", &[]).is_err(), "the owner's name lives in tagging.rs");
        // Saved: a restart still knows them by it.
        let again = People::load(p.dir.as_path());
        assert_eq!(again.name(2).as_deref(), Some("Samira"));
    }

    #[test]
    fn wrong_passwords_are_slowed_down_per_device() {
        let p = people("tries");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        for _ in 0..FREE_TRIES {
            assert!(p.unlock(2, 1, "nope nope nope").err().unwrap().contains("didn't open"));
        }
        // Now even the right password waits, from that device.
        assert!(p.unlock(2, 1, "correct horse battery").err().unwrap().contains("Too many"));
        // Another device isn't held up by the first one's mistakes.
        p.unlock(2, 2, "correct horse battery").unwrap();
    }

    #[test]
    fn changing_the_password_needs_the_old_one_and_only_the_new_one_opens_it_after() {
        let p = people("change");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        assert!(p.change_password(2, 1, "correct horse battery", "short").unwrap_err().contains("at least"));
        assert!(p.change_password(2, 1, "not my password", "a brand new password").unwrap_err().contains("current"));
        p.change_password(2, 1, "correct horse battery", "a brand new password").unwrap();
        // Still open for them, with no gap.
        assert!(p.db(2).unwrap().is_unlocked());
        // After a restart, only the new one opens it.
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        assert!(p.unlock(2, 1, "correct horse battery").is_err());
        p.unlock(2, 1, "a brand new password").unwrap();
    }

    #[test]
    fn a_wrong_current_password_counts_towards_the_wait() {
        let p = people("change-tries");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        for _ in 0..FREE_TRIES {
            assert!(p.change_password(2, 1, "guess guess guess", "a brand new password").is_err());
        }
        assert!(p.change_password(2, 1, "correct horse battery", "a brand new password").unwrap_err().contains("Too many"));
    }

    #[test]
    fn a_backup_is_their_journal_still_encrypted_with_their_password() {
        let p = people("backup");
        p.add("Sam").unwrap();
        assert!(p.backup(2).is_err(), "nothing to copy before they've unlocked it");
        let db = p.unlock(2, 1, "correct horse battery").unwrap();
        db.with(|c| c.execute_batch("CREATE TABLE marker (x TEXT); INSERT INTO marker VALUES ('SAMSECRET')")).unwrap();
        let bytes = p.backup(2).unwrap();
        // No temporary copy left behind.
        let left: Vec<_> = std::fs::read_dir(p.folder(2)).unwrap().filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(left.is_empty());
        // The secret isn't readable in the bytes, and only their password opens them.
        assert!(!bytes.windows(9).any(|w| w == b"SAMSECRET"));
        let out = p.folder(2).join("restored.db");
        std::fs::write(&out, &bytes).unwrap();
        assert!(db::is_encrypted(&out));
        assert!(db::open(&out, Some("wrong password!")).is_err());
        let c = db::open(&out, Some("correct horse battery")).unwrap();
        let x: String = c.query_row("SELECT x FROM marker", [], |r| r.get(0)).unwrap();
        assert_eq!(x, "SAMSECRET");
    }

    #[test]
    fn a_restart_names_who_it_would_lock_and_sees_only_whether_a_session_is_open() {
        let p = people("restart");
        p.add("Sam").unwrap();
        p.add("Alex").unwrap();
        assert!(p.would_lock(0).is_empty() && p.in_session().is_empty());
        let sam = p.unlock(2, 1, "correct horse battery").unwrap();
        p.unlock(3, 2, "another good password").unwrap();
        assert_eq!(p.would_lock(0), vec!["Sam".to_string(), "Alex".to_string()]);
        assert!(p.in_session().is_empty());
        sam.with(|c| c.execute("INSERT INTO experiences (kind, title, started_at) VALUES ('session', 'x', '2026-10-02T10:00:00Z')", []))
            .unwrap();
        assert_eq!(p.in_session(), vec![2]);
        sam.with(|c| c.execute("UPDATE experiences SET ended_at = '2026-10-02T14:00:00Z'", [])).unwrap();
        assert!(p.in_session().is_empty());
    }

    #[test]
    fn the_owner_is_never_a_listed_person_and_removing_someone_deletes_their_journal() {
        let p = people("remove");
        assert!(p.db(OWNER).is_none());
        assert!(!p.exists(OWNER));
        assert!(p.remove(OWNER).is_err());
        p.add("Sam").unwrap();
        assert!(p.add("sam").unwrap_err().contains("already"));
        p.unlock(2, 1, "correct horse battery").unwrap();
        assert!(p.journal_path(2).exists());
        p.remove(2).unwrap();
        assert!(!p.journal_path(2).exists());
        assert!(p.db(2).is_none());
        assert!(p.list().is_empty());
        // Ids aren't reused, so an old device record can't land on a new person.
        assert_eq!(p.add("Alex").unwrap().id, 3);
    }

    #[test]
    fn a_pin_reopens_the_journal_on_its_own_device_only() {
        let p = people("pin");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        assert!(p.set_pin(2, 1, "correct horse battery", "12").unwrap_err().contains("digits"));
        assert!(p.set_pin(2, 1, "correct horse battery", "12ab").unwrap_err().contains("digits"));
        assert!(p.set_pin(2, 1, "not my password", "4821").unwrap_err().contains("didn't open"));
        let sealed = p.set_pin(2, 1, "correct horse battery", "4821").unwrap();
        assert!(p.status(2, 1).unwrap().pin && !p.status(2, 9).unwrap().pin);

        // Neither the server's file nor the device's copy holds the password or PIN.
        // The server's file is one record per device: a salt, a stretched hash and a
        // key, each 64 hex characters of random or hashed bytes, so a short PIN could
        // turn up inside them by chance. Check what each field is instead of
        // searching their text, then check that nothing outside them holds a secret.
        let stored = std::fs::read_to_string(p.pins_path(2)).unwrap();
        assert!(!stored.contains("correct horse"));
        let mut file: serde_json::Value = serde_json::from_str(&stored).unwrap();
        let devices = file.as_object_mut().unwrap();
        assert_eq!(devices.keys().collect::<Vec<_>>(), ["1"], "only this device has a PIN");
        let rec = devices.get_mut("1").unwrap().as_object_mut().unwrap();
        let mut fields: Vec<&str> = rec.keys().map(String::as_str).collect();
        fields.sort_unstable();
        assert_eq!(fields, ["fails", "hash", "key", "salt"], "no other field to hold a secret");
        let hex = |v: &serde_json::Value| {
            let s = v.as_str().unwrap().to_string();
            assert!(s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()), "32 bytes as hex, not a secret: {s}");
            s
        };
        let (salt, hash, key) = (hex(&rec["salt"]), hex(&rec["hash"]), hex(&rec["key"]));
        assert_eq!(hash, crate::owner_auth::stretch(&salt, "4821"), "the PIN is kept only as its stretched hash");
        assert_eq!(unseal(&key, &sealed).as_deref(), Some("correct horse battery"), "the key unseals the device's copy");
        let key_bytes: Vec<u8> = (0..64).step_by(2).map(|i| u8::from_str_radix(&key[i..i + 2], 16).unwrap()).collect();
        assert!(!key_bytes.windows(7).any(|w| w == b"correct"), "the key is not the password");
        for f in ["salt", "hash", "key"] {
            rec.insert(f.into(), serde_json::Value::Null);
        }
        let rest = serde_json::to_string(&file).unwrap();
        assert!(!rest.contains("4821") && !rest.contains("correct"), "nothing else in the file holds them: {rest}");
        assert!(!sealed.contains("correct horse"));
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD.decode(&sealed).unwrap();
        assert!(!raw.windows(7).any(|w| w == b"correct"));
        assert_eq!(raw.len() % 256, 0, "padded, so its length says nothing");

        // After a restart the PIN opens it, from that device.
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        assert!(p.unlock_with_pin(2, 9, "4821", &sealed).err().unwrap().contains("off"), "another device has no PIN");
        assert!(!p.db(2).unwrap().is_unlocked());
        p.unlock_with_pin(2, 1, "4821", &sealed).unwrap();
        assert!(p.db(2).unwrap().is_unlocked());

        // A tampered copy doesn't open it, and the PIN turns off.
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        let mut bad = raw.clone();
        bad[5] ^= 1;
        let bad = base64::engine::general_purpose::STANDARD.encode(bad);
        assert!(p.unlock_with_pin(2, 1, "4821", &bad).err().unwrap().contains("off"));
        assert!(!p.status(2, 1).unwrap().pin);
    }

    #[test]
    fn wrong_pins_turn_the_pin_off_even_across_a_restart() {
        let p = people("pin-tries");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        let sealed = p.set_pin(2, 1, "correct horse battery", "4821").unwrap();
        *p.db(2).unwrap().conn.lock().unwrap() = None;
        for _ in 0..PIN_TRIES - 1 {
            assert!(p.unlock_with_pin(2, 1, "0000", &sealed).err().unwrap().contains("not your PIN"));
        }
        // The count is on disk: a fresh `People` (a restart) still has it.
        let p = People::load(&p.dir);
        assert!(p.unlock_with_pin(2, 1, "0000", &sealed).err().unwrap().contains("last try"));
        assert!(p.unlock_with_pin(2, 1, "4821", &sealed).err().unwrap().contains("off"));
        assert!(!p.db(2).unwrap().is_unlocked());
        // The password still works, and a new PIN can be set.
        p.unlock(2, 1, "correct horse battery").unwrap();
        p.set_pin(2, 1, "correct horse battery", "9999").unwrap();
    }

    #[test]
    fn changing_the_password_turns_every_pin_off() {
        let p = people("pin-change");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        p.set_pin(2, 1, "correct horse battery", "4821").unwrap();
        p.set_pin(2, 2, "correct horse battery", "1357").unwrap();
        p.change_password(2, 1, "correct horse battery", "a brand new password").unwrap();
        assert!(!p.status(2, 1).unwrap().pin && !p.status(2, 2).unwrap().pin);
        assert!(!p.pins_path(2).exists());
    }

    #[test]
    fn turning_a_pin_off_leaves_other_devices_alone() {
        let p = people("pin-forget");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        p.set_pin(2, 1, "correct horse battery", "4821").unwrap();
        p.set_pin(2, 2, "correct horse battery", "1357").unwrap();
        p.forget_pin(2, 1).unwrap();
        p.forget_pin(2, 1).unwrap();
        assert!(!p.status(2, 1).unwrap().pin && p.status(2, 2).unwrap().pin);
    }

    #[test]
    fn a_recovery_code_sets_a_new_password_and_keeps_the_entries() {
        let p = people("recover");
        p.add("Sam").unwrap();
        let db = p.unlock(2, 1, "correct horse battery").unwrap();
        db.with(|c| c.execute("INSERT INTO substances (name) VALUES ('KEPTENTRY')", [])).unwrap();
        assert!(p.set_recovery(2, 1, "wrong password").is_err(), "making one needs the password");
        let code = p.set_recovery(2, 1, "correct horse battery").unwrap();
        assert!(p.status(2, 1).unwrap().recovery && p.list()[0].recovery);
        // What's on disk holds neither the code nor the password.
        let disk = std::fs::read_to_string(p.recovery_path(2)).unwrap();
        assert!(!disk.contains(&code) && !disk.contains("correct horse"));

        // After a restart, from a device that has never unlocked it, typed carelessly.
        let p = People::load(&p.dir);
        assert!(p.recover(2, 9, &code, "short").err().unwrap().contains("at least"));
        assert!(p.recover(2, 9, "0000-0000-0000-0000-0000", "a brand new password").is_err());
        assert!(!p.db(2).unwrap().is_unlocked());
        let typed = code.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
        let (db, next) = p.recover(2, 9, &typed, "a brand new password").unwrap();
        let kept = db.with(|c| c.query_row("SELECT count(*) FROM substances WHERE name = 'KEPTENTRY'", [], |r| r.get::<_, i64>(0)));
        assert_eq!(kept.unwrap(), 1);

        // The old password and the used code are done; the new ones work.
        p.lock(2);
        assert!(p.unlock(2, 1, "correct horse battery").is_err());
        assert!(p.recover(2, 1, &code, "yet another password").is_err());
        p.unlock(2, 1, "a brand new password").unwrap();
        p.lock(2);
        // Choosing the password they'd forgotten is fine too.
        p.recover(2, 1, &next.unwrap(), "a brand new password").unwrap();
    }

    #[test]
    fn wrong_recovery_codes_are_slowed_down_like_wrong_passwords() {
        let p = people("recover-tries");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        let code = p.set_recovery(2, 1, "correct horse battery").unwrap();
        p.lock(2);
        for _ in 0..FREE_TRIES {
            assert!(p.recover(2, 1, "not a code", "a brand new password").is_err());
        }
        assert!(p.recover(2, 1, &code, "a brand new password").err().unwrap().contains("Too many"));
        assert!(p.unlock(2, 1, "correct horse battery").err().unwrap().contains("Too many"));
    }

    #[test]
    fn changing_the_password_ends_the_old_recovery_code() {
        let p = people("recover-change");
        p.add("Sam").unwrap();
        p.unlock(2, 1, "correct horse battery").unwrap();
        let code = p.set_recovery(2, 1, "correct horse battery").unwrap();
        p.change_password(2, 1, "correct horse battery", "a brand new password").unwrap();
        assert!(!p.status(2, 1).unwrap().recovery);
        p.lock(2);
        assert!(p.recover(2, 1, &code, "yet another password").is_err());
    }

    #[test]
    fn starting_over_sets_the_locked_journal_aside_whole() {
        let p = people("start-over");
        p.add("Sam").unwrap();
        p.add("Kit").unwrap();
        assert!(p.start_over(2).is_err(), "no journal yet");
        assert!(p.start_over(OWNER).is_err(), "never the owner's");
        p.unlock(2, 1, "correct horse battery").unwrap();
        p.set_pin(2, 1, "correct horse battery", "4821").unwrap();
        p.set_recovery(2, 1, "correct horse battery").unwrap();
        p.unlock(3, 5, "kits own password").unwrap();
        assert!(p.start_over(2).err().unwrap().contains("open right now"));
        p.lock(2);
        std::fs::write(p.folder(2).join("journal.db-wal"), b"").unwrap();

        let aside = p.start_over(2).unwrap();
        let st = p.status(2, 1).unwrap();
        assert!(st.new_journal && !st.pin && !st.recovery);
        assert!(aside.join("journal.db-wal").exists() && aside.join("recovery.json").exists());
        // The old one still opens with its password, and only that.
        assert!(db::open(&aside.join("journal.db"), Some("correct horse battery")).is_ok());
        // A new one, with a new password; someone else's is untouched.
        p.unlock(2, 1, "a brand new password").unwrap();
        assert!(p.db(3).unwrap().is_unlocked());
        // Twice in the same second keeps both.
        p.lock(2);
        assert_ne!(p.start_over(2).unwrap(), aside);
        // Removing the person still deletes everything of theirs.
        p.remove(2).unwrap();
        assert!(!aside.exists());
    }
}
