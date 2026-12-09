// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Updating the server from a paired phone.
//!
//! Seeing that the server has an update waiting is always allowed. **Installing**
//! is the first thing a phone can do that installs software and restarts the
//! server, so it is guarded, and every guard is re-checked at install time:
//!
//! - **Off until someone turns it on at the computer** (`phone_can_update` in
//!   `server.json`). The setting itself is not on the portal's allowlist.
//! - **Other people on the server** may install too, but only once the owner also
//!   turns on `others_can_update` at the computer. They never see the owner's
//!   session title or who else is unlocked, and they never get "Install anyway":
//!   locking someone else's journal stays the owner's call.
//! - **The server must come back by itself**, or a phone that pressed "Install"
//!   would lose its journal until someone walked to the desk: device access has to
//!   start at launch (`serve_on_launch`), and an encrypted journal has to be able to
//!   unlock itself (its password saved in the keychain).
//! - **Your own open session doesn't stop you; anyone else's does.** The session
//!   itself survives a restart (it's a row with no end time), and the phone that
//!   pressed "Install" waits, reconnects and keeps what's logged in the meantime in
//!   its outbox. So the person holding the phone may update mid-sit, told first
//!   what happens (`live_note`). Someone else's open session still blocks it, as
//!   long as one of their devices has been in touch lately (`CONNECTED_WITHIN`):
//!   their access would drop mid-sit without their say. A session nobody has
//!   touched in hours was most likely just never ended, and the owner can't end it
//!   for them. For anyone but the owner, the owner's open session is someone else's.
//! - **Other people's journals locking is the owner's call.** A journal kept
//!   unlocked only in memory locks on restart. That's an inconvenience, not a
//!   danger, so the phone names who it would affect and offers "Install anyway".
//!
//! What gets installed is decided by the same Tauri updater as the desktop's own
//! "Install & restart": only a release signed with the app's key, from the app's own
//! update URL. A phone can choose *when*, never *what*.

use crate::{db, devices::OWNER, keychain, prefs::Prefs, Db};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::UpdaterExt;

/// How long a check is reused. The phone asks whenever Today opens; GitHub
/// doesn't need to hear about every one of those.
const RECHECK_AFTER: Duration = Duration::from_secs(15 * 60);

/// How long a check is reused when someone taps "Check again": long enough that
/// tapping it over and over doesn't hammer GitHub, short enough that a release
/// published a minute ago shows up on the next tap.
const RECHECK_ON_REQUEST: Duration = Duration::from_secs(30);

/// Whether the last check is too old to reuse. `checked` is how long ago it ran,
/// `None` if it never has; `fresh` is someone having asked for a new one.
pub(crate) fn is_stale(checked: Option<Duration>, fresh: bool) -> bool {
    let limit = if fresh { RECHECK_ON_REQUEST } else { RECHECK_AFTER };
    checked.is_none_or(|age| age > limit)
}

/// How recently one of a person's devices must have made a request for their open
/// session to count as going on now. Phones don't check in by themselves, so this
/// is generous: someone deep in a sit can go a long while without touching theirs.
const CONNECTED_WITHIN: u64 = 2 * 60 * 60;

#[derive(Default)]
pub struct ServerUpdate {
    inner: Mutex<Inner>,
}

#[derive(Default, Clone)]
struct Inner {
    checked: Option<Instant>,
    available: Option<Available>,
    installing: bool,
    checking: bool,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Available {
    pub version: String,
    pub notes: String,
}

#[derive(Serialize)]
pub struct ServerUpdateStatus {
    /// The version running on the server.
    pub current: String,
    /// A newer version, if the last check found one.
    pub available: Option<Available>,
    /// Why a phone can't install it right now, in words for the person holding
    /// the phone. `None` means it can.
    pub blocked: Option<String>,
    /// The phone may install anyway after saying so: what `blocked` describes only
    /// locks other people's journals, and nobody else is mid-session.
    pub can_override: bool,
    /// The asker's own live trip report is open: what the restart does to it, for
    /// the phone to say before installing. Doesn't block anything.
    pub live_note: Option<String>,
    pub installing: bool,
    /// A check is running in the background; ask again in a few seconds.
    pub checking: bool,
    /// The last check or install failure, if any.
    pub error: Option<String>,
}

/// Everything the install decision depends on, gathered so the rule is testable.
pub(crate) struct Gates {
    /// The owner is the one asking. Anyone else gets no names and no override.
    pub by_owner: bool,
    pub allowed: bool,
    pub serve_on_launch: bool,
    pub encrypted: bool,
    pub remembered: bool,
    /// Title of the asker's own session that hasn't been ended, if there is one.
    pub open_session: Option<String>,
    /// People whose journals are unlocked only in memory: a restart would lock them
    /// until they unlock them again from their own device.
    pub others_would_lock: Vec<String>,
    /// Someone else has a session open and one of their devices was in touch lately.
    pub others_live_session: bool,
    /// Someone else has a session open but none of their devices has been in touch
    /// for a while: most likely a session nobody ended.
    pub others_stale_session: bool,
}

pub(crate) struct Blocked {
    pub why: String,
    pub can_override: bool,
}

fn hard(why: impl Into<String>) -> Option<Blocked> {
    Some(Blocked { why: why.into(), can_override: false })
}

/// "Sam", "Sam and Alex", "Sam, Alex and Jo".
fn names(n: &[String]) -> String {
    match n {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub(crate) fn blocked_reason(g: &Gates) -> Option<Blocked> {
    if !g.allowed {
        return hard(if g.by_owner {
            "Installing from a phone is turned off. It can be turned on in Settings on the computer."
        } else {
            "Installing updates from other people's phones is turned off. The computer's owner can turn it on in Settings."
        });
    }
    if !g.serve_on_launch {
        return hard("The computer isn't set to turn device access on when Field Notes opens, so this phone would lose access after the restart. Install it at the computer.");
    }
    if g.encrypted && !g.remembered {
        return hard("The journal is encrypted and its password isn't saved on the computer, so it would stay locked after the restart. Install it at the computer.");
    }
    if g.others_live_session {
        return hard("Someone else on this server has a live trip report going. Wait until it's ended: the restart would cut them off.");
    }
    if g.others_would_lock.is_empty() && !g.others_stale_session {
        return None;
    }
    // Who's unlocked is the owner's to know, and so is the choice to lock them out.
    if !g.by_owner {
        return hard("Restarting now would lock someone else's journal on this server, or close a trip report they never ended. The computer's owner can still install it, so ask them.");
    }
    let mut why = Vec::new();
    match g.others_would_lock.as_slice() {
        [] => {}
        [one] => why.push(format!("{one}'s journal is unlocked on this server, and restarting would lock it until they unlock it again from their phone.")),
        many => why.push(format!("{}'s journals are unlocked on this server, and restarting would lock them until they unlock them again from their phones.", names(many))),
    }
    if g.others_stale_session {
        why.push("Someone else has a live trip report that was never ended, but nobody has used it in over two hours.".into());
    }
    why.push(if g.open_session.is_some() {
        "Nobody else has a live trip report going right now.".into()
    } else {
        "Nobody has a live trip report going right now.".into()
    });
    Some(Blocked { why: why.join(" "), can_override: true })
}

/// What a restart does to the asker's own open session, said before installing.
/// The owner sees its title; anyone else gets the same words without one, as in
/// every other message here.
pub(crate) fn live_note(g: &Gates) -> Option<String> {
    let t = g.open_session.as_ref()?;
    let named = if g.by_owner && !t.trim().is_empty() { format!(" (\"{}\")", t.trim()) } else { String::new() };
    Some(format!(
        "Your live trip report{named} stays open through the restart, with everything logged so far. \
         While the computer restarts, doses and moments you log here are kept on this phone and sent \
         once it's back; edits wait until then."
    ))
}

/// The title of the session in `db` that hasn't been ended, if there is one.
fn open_session_in(db: &Db) -> Option<String> {
    db.with(|c| {
            use rusqlite::OptionalExtension;
            c.query_row(
                "SELECT title FROM experiences WHERE kind = 'session' AND ended_at IS NULL
                 ORDER BY started_at DESC LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
        })
        .ok()
        .flatten()
}

/// The gates as they stand for `asker` (a person id; [`OWNER`] is the owner).
fn gates<R: Runtime>(app: &AppHandle<R>, asker: u32) -> Gates {
    let p = app.state::<Prefs>().get();
    let db = app.state::<Db>();
    let by_owner = asker == OWNER;
    let people = app.try_state::<crate::people::People>();
    let owner_session = open_session_in(&db);
    // The asker's own session; for anyone else, the owner's counts as someone
    // else's, and always as going on now: the owner's devices aren't tracked here.
    let (open_session, mut live) = if by_owner {
        (owner_session, false)
    } else {
        let own = people.as_ref().and_then(|p| p.db(asker)).and_then(|d| open_session_in(&d));
        (own, owner_session.is_some())
    };
    // Someone else's open session, split by whether they've been in touch lately.
    let mut stale = false;
    if let Some(p) = &people {
        let devices = app.state::<crate::devices::Devices>().list();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        for id in p.in_session().into_iter().filter(|&id| id != asker) {
            let recent = devices
                .iter()
                .any(|d| d.person == id && d.last_seen.is_some_and(|t| now.saturating_sub(t) < CONNECTED_WITHIN));
            if recent {
                live = true;
            } else {
                stale = true;
            }
        }
    }
    Gates {
        by_owner,
        allowed: p.phone_can_update && (by_owner || p.others_can_update),
        serve_on_launch: p.serve_on_launch,
        encrypted: db::is_encrypted(&db.path),
        remembered: keychain::remembered(),
        open_session,
        others_would_lock: people.as_ref().map(|p| p.would_lock(asker)).unwrap_or_default(),
        others_live_session: live,
        others_stale_session: stale,
    }
}

async fn check_now<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Available>, String> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| e.to_string())?;
    Ok(found.map(|u| Available { version: u.version, notes: u.body.unwrap_or_default() }))
}

/// What the phone shows. Never waits on the network: the portal answers one
/// request at a time, so a slow check would stall the phone. When the last check is
/// older than 15 minutes (30 seconds when `fresh`, someone having tapped "Check
/// again"), a new one starts in the background and this returns what was known,
/// with `checking` set.
pub fn status<R: Runtime>(app: &AppHandle<R>, asker: u32, fresh: bool) -> ServerUpdateStatus {
    let state = app.state::<ServerUpdate>();
    let start = {
        let mut s = state.inner.lock().unwrap();
        let stale = is_stale(s.checked.map(|t| t.elapsed()), fresh);
        let start = stale && !s.installing && !s.checking;
        if start {
            s.checking = true;
        }
        start
    };
    if start {
        let handle = app.clone();
        std::thread::spawn(move || {
            // A panicking check (no updater configured, say) must not leave
            // `checking` stuck on, so catch it and record it as a failed check.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tauri::async_runtime::block_on(check_now(&handle))
            }))
            .unwrap_or_else(|_| Err("the update check stopped unexpectedly".into()));
            let state = handle.state::<ServerUpdate>();
            let mut s = state.inner.lock().unwrap_or_else(|e| e.into_inner());
            s.checking = false;
            s.checked = Some(Instant::now());
            match result {
                Ok(a) => {
                    s.available = a;
                    s.error = None;
                }
                // Offline is normal for this app; keep what we knew and say why.
                Err(e) => s.error = Some(format!("Couldn't check for updates: {e}")),
            }
        });
    }
    // Copy what we need and let go of the lock before gates(), which reads the
    // database: a slow query there shouldn't hold up the background check.
    let s = state.inner.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let g = s.available.is_some().then(|| gates(app, asker));
    let blocked = g.as_ref().and_then(blocked_reason);
    let note = g.as_ref().and_then(live_note);
    ServerUpdateStatus {
        current: app.package_info().version.to_string(),
        available: s.available.clone(),
        can_override: blocked.as_ref().is_some_and(|b| b.can_override),
        blocked: blocked.map(|b| b.why),
        live_note: note,
        installing: s.installing,
        checking: s.checking,
        error: s.error.clone(),
    }
}

/// Download, install, restart. Returns as soon as it has started; the phone sees
/// `installing`, then the server going away, then the new version. `anyway` is the
/// owner having read who it would lock out; it never gets past a hard guard (and for
/// anyone but the owner every guard is hard), and the guards are checked again
/// here, not taken from what the phone last saw.
pub fn install<R: Runtime>(app: &AppHandle<R>, asker: u32, anyway: bool) -> Result<ServerUpdateStatus, String> {
    if let Some(b) = blocked_reason(&gates(app, asker)) {
        if !(b.can_override && anyway) {
            return Err(b.why);
        }
    }
    {
        let state = app.state::<ServerUpdate>();
        let mut s = state.inner.lock().unwrap();
        if s.installing {
            drop(s);
            return Ok(status(app, asker, false));
        }
        if s.available.is_none() {
            return Err("There's no update to install.".into());
        }
        s.installing = true;
        s.error = None;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let result = tauri::async_runtime::block_on(async {
            let update = handle
                .updater()
                .map_err(|e| e.to_string())?
                .check()
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "The update is no longer available.".to_string())?;
            update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())
        });
        match result {
            Ok(()) => crate::relaunch::relaunch(&handle),
            Err(e) => {
                let state = handle.state::<ServerUpdate>();
                let mut s = state.inner.lock().unwrap();
                s.installing = false;
                s.error = Some(format!("The update didn't install: {e}"));
            }
        }
    });
    Ok(status(app, asker, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Gates {
        Gates {
            by_owner: true,
            allowed: true,
            serve_on_launch: true,
            encrypted: true,
            remembered: true,
            open_session: None,
            others_would_lock: vec![],
            others_live_session: false,
            others_stale_session: false,
        }
    }

    fn why(g: Gates) -> (String, bool) {
        let b = blocked_reason(&g).expect("blocked");
        (b.why, b.can_override)
    }

    #[test]
    fn check_again_asks_github_unless_it_just_did() {
        let mins = |m: u64| Some(Duration::from_secs(m * 60));
        // Never checked: always check.
        assert!(is_stale(None, false));
        assert!(is_stale(None, true));
        // Opening Today reuses a check for 15 minutes.
        assert!(!is_stale(mins(2), false));
        assert!(is_stale(mins(16), false));
        // "Check again" reuses one only for 30 seconds.
        assert!(is_stale(mins(2), true));
        assert!(!is_stale(Some(Duration::from_secs(10)), true));
    }

    #[test]
    fn installs_only_when_the_server_will_come_back_on_its_own() {
        assert!(blocked_reason(&ready()).is_none());
        assert!(blocked_reason(&Gates { encrypted: false, remembered: false, ..ready() }).is_none());
    }

    #[test]
    fn each_guard_blocks_on_its_own() {
        assert!(why(Gates { allowed: false, ..ready() }).0.contains("turned off"));
        assert!(why(Gates { serve_on_launch: false, ..ready() }).0.contains("lose access"));
        assert!(why(Gates { remembered: false, ..ready() }).0.contains("stay locked"));
        assert!(why(Gates { others_live_session: true, ..ready() }).0.contains("trip report going"));
    }

    #[test]
    fn locking_someone_out_is_the_owners_call_but_a_live_session_never_is() {
        let (w, can) = why(Gates { others_would_lock: vec!["Sam".into()], ..ready() });
        assert!(can && w.contains("Sam's journal"), "{w}");
        let (w, _) = why(Gates { others_would_lock: vec!["Sam".into(), "Alex".into(), "Jo".into()], ..ready() });
        assert!(w.contains("Sam, Alex and Jo's journals"), "{w}");
        // A session nobody has touched in hours doesn't hold the server hostage.
        let (w, can) = why(Gates { others_stale_session: true, ..ready() });
        assert!(can && w.contains("never ended"), "{w}");
        // But someone in a session right now always wins, as do the hard guards.
        let live = Gates { others_would_lock: vec!["Sam".into()], others_live_session: true, ..ready() };
        assert!(!why(live).1);
        let off = Gates { others_would_lock: vec!["Sam".into()], serve_on_launch: false, ..ready() };
        assert!(!why(off).1);
    }

    #[test]
    fn your_own_live_session_is_yours_to_restart_but_not_anyone_elses() {
        // Your own open session: nothing blocks, and the phone is told what happens.
        let mine = Gates { open_session: Some("Autumn sit".into()), ..ready() };
        assert!(blocked_reason(&mine).is_none());
        let n = live_note(&mine).unwrap();
        assert!(n.contains("(\"Autumn sit\") stays open") && n.contains("sent once it's back"), "{n}");
        assert!(live_note(&ready()).is_none());
        // An untitled one isn't named.
        let n = live_note(&Gates { open_session: Some(" ".into()), ..ready() }).unwrap();
        assert!(n.starts_with("Your live trip report stays open"), "{n}");
        // Someone else mid-sit still blocks it, yours open or not, with no override.
        let both = Gates { open_session: Some("Autumn sit".into()), others_live_session: true, ..ready() };
        let (w, can) = why(both);
        assert!(!can && w.contains("Someone else"), "{w}");
        // What the owner can wave through doesn't claim nobody's in a session.
        let lock = Gates { open_session: Some("Autumn sit".into()), others_would_lock: vec!["Sam".into()], ..ready() };
        let (w, can) = why(lock);
        assert!(can && w.contains("Nobody else has a live trip report"), "{w}");
        // The hard guards still win over your own session.
        assert!(!why(Gates { open_session: Some("x".into()), serve_on_launch: false, ..ready() }).1);
    }

    #[test]
    fn someone_else_installs_only_when_nothing_is_left_to_the_owner() {
        let them = || Gates { by_owner: false, ..ready() };
        assert!(blocked_reason(&them()).is_none());
        assert!(why(Gates { allowed: false, ..them() }).0.contains("other people's phones"));
        // Their own session doesn't stop them either, and the note has no title.
        let mine = Gates { open_session: Some("Autumn sit".into()), ..them() };
        assert!(blocked_reason(&mine).is_none());
        let n = live_note(&mine).unwrap();
        assert!(n.contains("Your live trip report stays open") && !n.contains("Autumn"), "{n}");
        // What the owner could wave through is a hard stop for anyone else, and
        // doesn't say whose journal it is.
        let (w, can) = why(Gates { others_would_lock: vec!["Sam".into()], ..them() });
        assert!(!can && !w.contains("Sam") && w.contains("owner"), "{w}");
        assert!(!why(Gates { others_stale_session: true, ..them() }).1);
        assert!(!why(Gates { others_live_session: true, ..them() }).1);
    }
}
