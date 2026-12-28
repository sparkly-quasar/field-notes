// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! The phone portal — an **optional, off-by-default** HTTP server that lets a
//! phone on your tailnet reach this journal while the desktop app is running.
//!
//! Field Notes ships as a fully offline, on-device app and stays that way unless
//! the user turns this on. Nothing here runs until they do.
//!
//! ## The four rules
//!
//! 1. **Bind `127.0.0.1` only.** Never `0.0.0.0`. The server is not reachable from
//!    the LAN, a coffee-shop network, or anywhere else — the only way in is through
//!    Tailscale, which fronts loopback with HTTPS on your tailnet: the Tailscale
//!    built into Field Notes (`tailnet.rs`, which never uses Funnel), or the
//!    Tailscale app's `tailscale serve`. Change this line and you have published a
//!    substance journal to the local network.
//! 2. **A token on every API request, tailnet or not.** A tailnet is *not* a trust
//!    boundary for this data — every device you ever added to it is on it, forever.
//!    Each paired device has its own token (see `devices.rs`): compared in constant
//!    time, stored only as a hash, and revocable one device at a time.
//! 3. **Only while the journal is unlocked.** The portal refuses to start against a
//!    locked journal and every request re-checks, so an encrypted journal can never
//!    be reached through it before the passphrase is entered on the desktop.
//! 4. **An allowlist, never a denylist.** [`dispatch`] matches on an explicit list of
//!    commands. A new command added to `commands.rs` is unreachable from the phone
//!    until someone puts it here on purpose. In particular the portal cannot
//!    reconfigure or disable *itself*, read its own token, touch encryption,
//!    export/import backups, or wipe the journal — those are desktop-only, in person.
//!
//! Handlers call the **same** `commands::` functions the desktop calls. There is no
//! second implementation of any rule, so the interaction checker behaves
//! identically whichever screen you're on.

use crate::{commands, devices::{Devices, OWNER}, people::People, Db};
use serde_json::{json, Value};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tiny_http::{Header, Request, Response, Server};

/// Loopback only. See rule 1 — this is not a preference.
const BIND_ADDR: &str = "127.0.0.1";

/// First choice; we walk upward if it's taken (3000 is a popular port).
pub(crate) const PORT_RANGE: std::ops::Range<u16> = 8787..8807;
/// Threads answering requests; `stop` wakes each one.
const WORKERS: usize = 4;

pub struct Portal {
    inner: Mutex<Option<Running>>,
}

struct Running {
    server: Arc<Server>,
    port: u16,
    stopping: Arc<AtomicBool>,
    /// Set the first time a request arrives carrying a paired device's token since
    /// the portal was turned on. Goes false again only by stopping the portal.
    paired: Arc<AtomicBool>,
}

#[derive(serde::Serialize)]
pub struct PortalStatus {
    pub running: bool,
    pub port: Option<u16>,
    /// A paired device has made a request since the portal was turned on. It
    /// says nothing about whether that device is still connected right now.
    pub paired: bool,
}

impl Default for Portal {
    fn default() -> Self {
        Portal { inner: Mutex::new(None) }
    }
}

impl Portal {
    pub fn status(&self) -> PortalStatus {
        let guard = self.inner.lock().unwrap();
        match guard.as_ref() {
            Some(r) => PortalStatus {
                running: true,
                port: Some(r.port),
                paired: r.paired.load(Ordering::SeqCst),
            },
            None => PortalStatus { running: false, port: None, paired: false },
        }
    }

    /// Stop serving. Idempotent — disabling a portal that isn't running is fine.
    pub fn stop(&self) {
        if let Some(r) = self.inner.lock().unwrap().take() {
            r.stopping.store(true, Ordering::SeqCst);
            // `unblock` wakes only one thread blocked in `recv`. Wake every worker,
            // so each drops its handle and the server closes its port.
            for _ in 0..WORKERS {
                r.server.unblock();
            }
        }
    }
}

/// Start the portal. Fails if the journal is locked (rule 3).
pub fn start<R: Runtime>(app: &AppHandle<R>) -> Result<PortalStatus, String> {
    let portal = app.state::<Portal>();
    if portal.status().running {
        return Ok(portal.status());
    }
    if !app.state::<Db>().is_unlocked() {
        return Err("Unlock the journal before turning on device access.".into());
    }
    // A computer whose journal lives on another one has nothing of its own to serve —
    // its local journal is only a cache and an outbox. Chaining servers isn't a thing.
    if crate::remote::is_connected(app) {
        return Err("This computer uses another one as its journal, so it can't serve one too. Disconnect first.".into());
    }

    let (server, port) = bind()?;
    let server = Arc::new(server);
    let stopping = Arc::new(AtomicBool::new(false));
    let paired = Arc::new(AtomicBool::new(false));

    // A small pool, so one slow request (a PDF, a backup) never leaves the phone
    // unable to load the timeline meanwhile.
    for _ in 0..WORKERS {
        let server = Arc::clone(&server);
        let stopping = Arc::clone(&stopping);
        let paired = Arc::clone(&paired);
        let app = app.clone();
        std::thread::spawn(move || {
            while let Ok(req) = server.recv() {
                if stopping.load(Ordering::SeqCst) {
                    break;
                }
                handle(&app, &paired, req);
            }
        });
    }

    *portal.inner.lock().unwrap() = Some(Running { server, port, stopping, paired });
    Ok(portal.status())
}

fn bind() -> Result<(Server, u16), String> {
    // The tests start more portals at once than the range has ports, and the app
    // may be running on this machine too: give each one a port from the OS.
    #[cfg(test)]
    {
        let s = Server::http((BIND_ADDR, 0)).map_err(|e| e.to_string())?;
        let port = s.server_addr().to_ip().map(|a| a.port()).ok_or("no port")?;
        return Ok((s, port));
    }
    #[allow(unreachable_code)]
    for port in PORT_RANGE {
        if let Ok(s) = Server::http((BIND_ADDR, port)) {
            return Ok((s, port));
        }
    }
    Err(format!("no free port in {}–{}", PORT_RANGE.start, PORT_RANGE.end - 1))
}

fn json_response(status: u16, body: Value) -> Response<Cursor<Vec<u8>>> {
    let hdr = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    Response::from_string(body.to_string()).with_status_code(status).with_header(hdr)
}

fn handle<R: Runtime>(app: &AppHandle<R>, paired: &AtomicBool, req: Request) {
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("/").to_string();

    if let Some(command) = path.strip_prefix("/api/") {
        let command = command.to_string();
        return api(app, paired, &command, req);
    }
    assets(app, &path, req);
}

fn api<R: Runtime>(app: &AppHandle<R>, paired: &AtomicBool, command: &str, mut req: Request) {
    // Rule 2: token first, before we even look at the body.
    let given = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer ").map(str::to_string))
        .unwrap_or_default();
    let Some(device) = app.state::<Devices>().verify(&given) else {
        let _ = req.respond(json_response(401, json!({ "error": "Not paired with this journal." })));
        return;
    };
    // Whose journal: from the device record and nothing else (people.rs, rule 1).
    let who = Caller { person: device.person, device: device.id };
    let people = app.try_state::<People>();
    if who.person != OWNER && !people.as_ref().is_some_and(|p| p.exists(who.person)) {
        // Their person was removed; the device record should be gone too.
        let _ = req.respond(json_response(401, json!({ "error": "Not paired with this journal." })));
        return;
    }

    // The token checked out, so a paired device is on the other end. Tell the
    // desktop — the pairing screen has no other way to know a scan worked, and
    // "did it take?" is the whole question the user is holding.
    paired.store(true, Ordering::SeqCst);
    let _ = app.emit("portal-paired", device.id);

    // Rule 3: re-check on every request, not just at startup.
    if who.person == OWNER {
        if !app.state::<Db>().is_unlocked() {
            let _ = req.respond(json_response(
                503,
                json!({ "error": "The journal is locked on the desktop." }),
            ));
            return;
        }
    } else {
        // Another person unlocks their own journal from their own device, so the
        // unlock itself, and everything that needs no journal (Help, the
        // combination checker), still answers while it's locked.
        let locked = people.as_ref().and_then(|p| p.db(who.person)).is_none_or(|d| !d.is_unlocked());
        // Owner-only commands fall through to dispatch's 403, locked or not, as do
        // updates while the owner hasn't let others install them.
        let refused = OWNER_ONLY.contains(&command)
            || (OWNER_UNLESS_ALLOWED.contains(&command) && !others_may_update(app));
        if locked && !LOCKED_OK.contains(&command) && !refused {
            let _ = req.respond(json_response(
                503,
                json!({ "error": "Your journal is locked. Unlock it with your password.", "locked": true }),
            ));
            return;
        }
        // Reading or writing their journal is using it (people.rs, rule 6). A phone
        // checking in, Help and the checker hold no journal data and don't count,
        // or an idle phone left open would keep the journal open forever.
        if !locked && !LOCKED_OK.contains(&command) {
            if let Some(p) = people.as_ref() {
                p.touch(who.person);
            }
        }
    }

    let mut body = String::new();
    if std::io::Read::read_to_string(&mut req.as_reader(), &mut body).is_err() {
        let _ = req.respond(json_response(400, json!({ "error": "unreadable body" })));
        return;
    }
    let args: Value = if body.trim().is_empty() {
        json!({})
    } else {
        match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(e) => {
                let _ = req.respond(json_response(400, json!({ "error": e.to_string() })));
                return;
            }
        }
    };

    let resp = match dispatch_as(app, who, command, args) {
        Ok(Value::String(raw)) if RAW_FILES.contains(&command) => {
            let hdr = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
            Response::from_string(raw).with_header(hdr)
        }
        Ok(v) => json_response(200, v),
        // 403, not 404: the command may well exist — it just isn't reachable from a
        // phone, and saying so plainly beats letting someone think it's a typo.
        Err(DispatchError::NotExposed) => json_response(
            403,
            json!({ "error": format!("`{command}` is desktop-only — it isn't reachable from the phone.") }),
        ),
        Err(DispatchError::Failed(e)) => json_response(400, json!({ "error": e })),
    };
    let _ = req.respond(resp);
}

/// Serve the app's own frontend — the same assets Tauri embedded in the binary, so
/// the phone runs the same build as the desktop and there is no second bundle to
/// keep in sync.
///
/// The frontend is a SPA (`adapter-static` with an `index.html` fallback, `ssr =
/// false`), so `/m` is a **client-side** route with no file behind it. Anything that
/// isn't a real asset therefore falls back to `index.html` and lets the router sort
/// it out — exactly what the Tauri webview does.
fn assets<R: Runtime>(app: &AppHandle<R>, path: &str, req: Request) {
    let resolver = app.asset_resolver();
    let looks_like_a_file = path.rsplit('/').next().is_some_and(|f| f.contains('.'));

    let asset = resolver
        .get(path.to_string())
        .or_else(|| (!looks_like_a_file).then(|| resolver.get("/index.html".into())).flatten());

    match asset {
        Some(asset) => {
            let hdr = Header::from_bytes(&b"Content-Type"[..], asset.mime_type.as_bytes())
                .unwrap_or_else(|_| {
                    Header::from_bytes(&b"Content-Type"[..], &b"application/octet-stream"[..]).unwrap()
                });
            let _ = req.respond(Response::from_data(asset.bytes).with_header(hdr));
        }
        None => {
            let _ = req.respond(Response::from_string("Not found").with_status_code(404));
        }
    }
}

fn owner_auth<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::State<'_, crate::owner_auth::OwnerAuth>, DispatchError> {
    app.try_state::<crate::owner_auth::OwnerAuth>()
        .ok_or_else(|| DispatchError::Failed("Pairing from a phone isn't available on this server.".into()))
}

/// The owner's phone pairing or un-pairing: only with the journal's password or
/// the phone PIN (`owner_auth.rs`). Other people's devices don't come here.
fn owner_check<R: Runtime>(app: &AppHandle<R>, journal: &std::path::Path, args: &Value) -> Result<(), DispatchError> {
    let given: String = arg::<Option<String>>(args, "password")?.unwrap_or_default();
    owner_auth(app)?.verify(journal, &given).map_err(DispatchError::Failed)
}

pub enum DispatchError {
    /// The command exists but is deliberately not reachable from a phone.
    NotExposed,
    Failed(String),
}

/// The caller's own devices, and only theirs, with the one asking marked `this`
/// so the phone can say which is itself.
fn mine<R: Runtime>(app: &AppHandle<R>, who: Caller) -> Vec<Value> {
    app.state::<Devices>()
        .list()
        .into_iter()
        .filter(|d| d.person == who.person)
        .map(|d| {
            let this = d.id == who.device;
            let mut v = json!(d);
            v["this"] = json!(this);
            v
        })
        .collect()
}

/// Pull a named argument out of the request body, the way Tauri's `invoke` would.
fn tagging<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::State<'_, crate::tagging::Tagging>, DispatchError> {
    app.try_state::<crate::tagging::Tagging>().ok_or_else(|| DispatchError::Failed("Tagging isn't available.".into()))
}

/// Change how `person` appears to everyone else on this server: the owner's name
/// in tagging.rs, anyone else's in people.rs. The caller says who from the device
/// (or the desk, for the owner), never from the request. No two people may share a
/// name, so a tag can't be sent to the wrong one by mistake.
pub(crate) fn set_my_name<R: Runtime>(app: &AppHandle<R>, person: u32, name: &str) -> Result<String, String> {
    let taken: Vec<String> = everyone(app).into_iter().filter(|(id, _)| *id != person).map(|(_, n)| n).collect();
    if person == OWNER {
        let trimmed: String = name.trim().chars().take(40).collect();
        if trimmed.is_empty() {
            return Err("Give a name others here will recognise.".into());
        }
        if taken.iter().any(|t| t.eq_ignore_ascii_case(&trimmed)) {
            return Err(format!("There's already someone called {trimmed}."));
        }
        let tags = app.try_state::<crate::tagging::Tagging>().ok_or("Tagging isn't available.")?;
        tags.set_owner_name(&trimmed)
    } else {
        app.state::<People>().rename(person, name, &taken)
    }
}

/// Everyone on this server with the name others see them by, the owner first.
pub(crate) fn everyone<R: Runtime>(app: &AppHandle<R>) -> Vec<(u32, String)> {
    let owner = app.try_state::<crate::tagging::Tagging>().map(|t| t.owner_name()).unwrap_or_default();
    let mut all = vec![(OWNER, owner)];
    if let Some(p) = app.try_state::<People>() {
        all.extend(p.list().into_iter().map(|p| (p.id, p.name)));
    }
    all
}

pub(crate) fn name_of<R: Runtime>(app: &AppHandle<R>, id: u32) -> Option<String> {
    everyone(app).into_iter().find(|(i, _)| *i == id).map(|(_, n)| n)
}

fn arg<T: serde::de::DeserializeOwned>(args: &Value, name: &str) -> Result<T, DispatchError> {
    serde_json::from_value(args.get(name).cloned().unwrap_or(Value::Null))
        .map_err(|e| DispatchError::Failed(format!("bad argument `{name}`: {e}")))
}

/// Wrap a command's result back into JSON.
fn ok<T: serde::Serialize>(v: T) -> Result<Value, DispatchError> {
    serde_json::to_value(v).map_err(|e| DispatchError::Failed(e.to_string()))
}

fn done<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, DispatchError> {
    ok(r.map_err(DispatchError::Failed)?)
}

/// **The allowlist (rule 4).** Everything the phone may do, and nothing else.
///
/// Absent on purpose, and each for its own reason:
/// - `unlock_db`, `enable_encryption`, `disable_encryption`, `change_passphrase` —
///   the passphrase is the one secret that must be typed **in person**. Exposing
///   `unlock_db` would turn the portal into a passphrase-guessing oracle.
/// - `export_backup`, `import_backup`, `obsidian_*`, `contribution_save`,
///   `wipe_all_data`, `reveal_data_dir`, `data_dir` — these read and write the
///   **desktop's filesystem**. A phone has no business there.
/// - `pw_update` — it mutates app state and takes an `AppHandle`.
/// - `portal_*` — the portal must not be able to reconfigure, re-token, or disable
///   itself. Turning it off is a thing you do on the machine that's serving it.
///
/// The allowlist itself, as data, so it can be tested without standing up a Tauri
/// app — and so there is exactly one place to look to answer "what can the phone do?".
/// [`dispatch`] refuses anything not on this list *before* matching, which means a
/// command reachable in the `match` below but missing here is still unreachable.
pub const EXPOSED: &[&str] = &[
    "list_experiences",
    "get_experience",
    // Renders one entry to Markdown text and *returns* it — the phone downloads it
    // in the browser. Its sibling `export_experience_file` writes to the desktop's
    // disk and must never appear here.
    "export_experience_markdown",
    "usage_by_substance",
    // Read-only aggregation over the same rows as `usage_by_substance`.
    "usage_stats",
    // Updating the server. Status is a read. Install is the one exposed command
    // that installs software: it's off until enabled at the computer, refuses
    // unless the server will come back by itself, and installs only a signed
    // release from the app's own update URL. See `server_update.rs`. The switch
    // that enables it, `set_phone_can_update`, is deliberately absent, as is
    // `set_others_can_update`, which extends it to other people's devices.
    "server_update_status",
    "server_update_install",
    "list_substances",
    "db_status",
    // Always false: there is no Companion any more. Kept so a phone still running
    // an older, cached page hides its chat instead of failing to ask.
    "companion_enabled",
    // Whether to offer the discreet-mode toggle. Read only; the switch itself,
    // `set_discreet_available`, lives in Settings on the computer.
    "discreet_available",
    // Which version the server runs, for the phone's Settings. Everyone may read
    // it: unlike `server_update_status`, it offers nothing to install.
    "server_version",
    "create_experience",
    "end_experience",
    "log_dose",
    "add_timeline_event",
    "add_substance",
    "update_experience",
    "set_writeup_skipped",
    "update_dose",
    "update_timeline_event",
    "delete_experience",
    "delete_dose",
    "delete_timeline_event",
    "delete_substance",
    "list_unit_kinds",
    "list_strains",
    "save_unit_kind",
    "delete_unit_kind",
    // Plans (plans.rs): the person's own, in their journal, like their entries.
    "list_plans",
    "save_plan",
    "delete_plan",
    "link_plan",
    "set_bedtime",
    "sleep_checkin",
    "log_sleep",
    "set_sleep_checkin",
    "kind_question",
    "pattern_note",
    "answer_kind_question",
    "set_substance_kind",
    "substance_question",
    "substance_question_done",
    "set_substance_classes",
    // Only ever removes an entry that is an exact copy of another. A laptop runs it
    // here at the end of "Sync journal to server".
    "remove_duplicate_entries",
    "check_combo",
    "interaction_classes",
    "list_combos",
    "emergency_resources",
    "pw_status",
    "pw_lookup",
    // How long something lasts, in the person's own words, for a substance the
    // reference has no timings for: in their journal, like their entries.
    "my_ref_get",
    "my_ref_set",
    "my_ref_delete",
    // Suggesting those timings, and substances the reference lacks, back to Field
    // Notes. Read-and-bookkeeping only: they return prefilled GitHub URLs for the
    // phone's browser to open, and send nothing themselves (`suggest.rs`).
    "ref_suggestions",
    "ref_suggestion_issues",
    "ref_suggestion_mark",
    "ref_suggestion_later",
    "set_ref_suggestion_reminder",
    // Names and street names from the (public) dose reference, for pasted logs.
    "pw_names",
    // Which substance a typed name means ("acid" → LSD), for saving a dose.
    "canonical_name",
    "knowledge_search",
    "knowledge_status",
    // The bundled reference files as shipped (public CC0 data, no journal), for a
    // phone to keep so its combination checker and lookup work offline.
    "offline_reference",
    "offline_corpus",
    // Another person on this server (people.rs), from their own device only: unlock
    // (or, the first time, create) their journal with their password, keep it
    // unlocked across restarts if they choose, and manage their own devices. None
    // of these take a person: it comes from the device.
    "person_unlock",
    "person_remember",
    // A short PIN on one of their devices (people.rs, rule 5): set or turn it off
    // with the journal open, and unlock with it while it's locked.
    "person_set_pin",
    "person_pin_unlock",
    // A recovery code for a forgotten password (people.rs, rule 8): make one with the
    // password, and use one while it's locked to choose a new password.
    "person_set_recovery",
    "person_recover",
    "my_devices",
    "pair_own_device",
    "unpair_my_device",
    "person_change_password",
    "export_my_journal",
    // Closing their own journal on this server now, and choosing how soon it closes
    // by itself when unused (people.rs, rules 6 and 7).
    "person_lock",
    "person_lock_after",
    // The owner's phone, managing the owner's own devices: listing is free, but
    // pairing or un-pairing asks for the journal's password or the phone PIN
    // (owner_auth.rs, owner's request 2026-10-03). This says which to ask for.
    "owner_device_auth",
    // Tagging someone else on this server in a dose (tagging.rs). Each acts as the
    // device's person; the one sent copies a dose from the sender's own journal,
    // and none of them reads or writes anyone else's.
    "tag_people",
    "tag_allow",
    "tag_set_owner_name",
    // Anyone's own name, as everyone else here sees it: the owner's or another
    // person's, whichever the device belongs to. Never someone else's.
    "tag_set_my_name",
    "tag_send",
    "tag_inbox",
    "tag_answer",
    "tag_sent",
    // Tagging someone in a plan: a heads-up, or a copy if the sender opts in.
    "tag_plan",
    "tag_plan_inbox",
    "tag_plan_answer",
    "tag_plan_sent",
    // Sharing a trip report with one person who allowed it, and a sitter handing
    // a sit's record to the person sat for (sharing.rs). What's sent is built from
    // the sender's own journal; accepting writes only into the caller's own.
    "share_people",
    "share_allow",
    "share_preview",
    "share_send",
    "share_sent",
    "share_withdraw",
    "share_inbox",
    "share_answer",
    "shared_reports",
    "shared_report_delete",
];

/// Exposed to the owner's devices only.
pub const OWNER_ONLY: &[&str] = &["owner_device_auth", "tag_set_owner_name"];

/// Installing an update restarts everyone's server, so other people's devices
/// reach these only once the owner allows it at the computer (`others_can_update`,
/// on top of `phone_can_update`). Until then they're as unreachable as OWNER_ONLY.
pub const OWNER_UNLESS_ALLOWED: &[&str] = &["server_update_status", "server_update_install"];

/// The owner has let other people's devices install updates (OWNER_UNLESS_ALLOWED).
fn others_may_update<R: Runtime>(app: &AppHandle<R>) -> bool {
    let p = app.state::<crate::prefs::Prefs>().get();
    p.phone_can_update && p.others_can_update
}

/// Exposed to other people's devices only. The owner's journal unlocks at the desk,
/// as it always has. (The owner may pair from a phone, but only with the journal's
/// password or the phone PIN: see `owner_auth.rs`.)
pub const OTHERS_ONLY: &[&str] = &[
    "person_lock",
    "person_lock_after",
    "person_unlock",
    "person_remember",
    "person_set_pin",
    "person_pin_unlock",
    "person_set_recovery",
    "person_recover",
    "person_change_password",
    "export_my_journal",
];

/// What another person's device may still do while their journal is locked:
/// unlock it, and anything that holds no journal data. Help must never wait on a
/// password.
pub const LOCKED_OK: &[&str] = &[
    "db_status",
    // Locking an already locked journal is a no-op, and must never be refused.
    "person_lock",
    "person_unlock",
    "person_pin_unlock",
    "person_recover",
    "check_combo",
    "interaction_classes",
    "list_combos",
    "emergency_resources",
    "knowledge_search",
    "knowledge_status",
    "offline_reference",
    "offline_corpus",
    "discreet_available",
    "companion_enabled",
    "server_version",
];

/// Commands whose answer is a whole bundled file, sent as it is rather than
/// wrapped in JSON again.
const RAW_FILES: &[&str] = &["offline_reference", "offline_corpus"];

/// Who is asking: whose journal, from which device. Built from the device record
/// in [`api`]; never from anything in the request.
#[derive(Clone, Copy, Debug)]
pub struct Caller {
    pub person: u32,
    pub device: u64,
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn dispatch<R: Runtime>(app: &AppHandle<R>, command: &str, args: Value) -> Result<Value, DispatchError> {
    dispatch_as(app, Caller { person: OWNER, device: 0 }, command, args)
}

/// Run one exposed command for `who`, against their journal and nothing else.
pub fn dispatch_as<R: Runtime>(app: &AppHandle<R>, who: Caller, command: &str, args: Value) -> Result<Value, DispatchError> {
    if !EXPOSED.contains(&command) {
        return Err(DispatchError::NotExposed);
    }
    let is_owner = who.person == OWNER;
    if (is_owner && OTHERS_ONLY.contains(&command)) || (!is_owner && OWNER_ONLY.contains(&command)) {
        return Err(DispatchError::NotExposed);
    }
    if !is_owner && OWNER_UNLESS_ALLOWED.contains(&command) && !others_may_update(app) {
        return Err(DispatchError::NotExposed);
    }
    // Whose journal. The owner's is the app's own `Db`; anyone else's comes from
    // `People`, by the person on the device record.
    let owner_db = app.state::<Db>();
    let theirs: Option<std::sync::Arc<Db>> = if is_owner {
        None
    } else {
        Some(
            app.try_state::<People>()
                .and_then(|p| p.db(who.person))
                .ok_or_else(|| DispatchError::Failed("This device's person is no longer on this server.".into()))?,
        )
    };
    let db: &Db = match &theirs {
        Some(d) => d,
        None => owner_db.inner(),
    };
    match command {
        // --- reading the journal ---
        "list_experiences" => done(commands::list_experiences_in(db)),
        "get_experience" => done(commands::get_experience_in(db, arg(&args, "id")?)),
        "export_experience_markdown" => {
            done(commands::export_experience_markdown_in(db, arg(&args, "id")?))
        }
        "usage_by_substance" => done(commands::usage_by_substance_in(db)),
        "usage_stats" => done(commands::usage_stats_in(db, arg(&args, "since")?)),
        "offline_reference" => crate::pw::read_bundled(app).map(Value::String).map_err(DispatchError::Failed),
        "offline_corpus" => crate::knowledge::read_bundled(app).map(Value::String).map_err(DispatchError::Failed),
        "server_update_status" => ok(crate::server_update::status(
            app,
            who.person,
            arg::<Option<bool>>(&args, "fresh")?.unwrap_or(false),
        )),
        "server_update_install" => done(crate::server_update::install(
            app,
            who.person,
            arg::<Option<bool>>(&args, "anyway")?.unwrap_or(false),
        )),
        "list_substances" => done(commands::list_substances_in(db)),
        "db_status" => match &theirs {
            None => ok(commands::db_status(owner_db)),
            Some(_) => ok(app.state::<People>().status(who.person, who.device)),
        },
        "companion_enabled" => ok(false),
        "discreet_available" => ok(app.state::<crate::prefs::Prefs>().get().discreet_available),
        "server_version" => ok(app.package_info().version.to_string()),

        // --- writing to the journal: the whole point of the portal ---
        "create_experience" => done(commands::create_experience_in(db, arg(&args, "input")?)),
        "end_experience" => done(commands::end_experience_in(
            db,
            arg(&args, "id")?,
            arg(&args, "endedAt")?,
            arg(&args, "rating")?,
            arg(&args, "notes")?,
        )),
        "log_dose" => done(commands::log_dose_in(db, arg(&args, "input")?)),
        "add_timeline_event" => done(commands::add_timeline_event_in(db, arg(&args, "input")?)),
        "add_substance" => done(commands::add_substance_in(db, arg(&args, "input")?)),
        "update_experience" => {
            done(commands::update_experience_in(db, arg(&args, "id")?, arg(&args, "update")?))
        }
        "set_writeup_skipped" => {
            done(commands::set_writeup_skipped_in(db, arg(&args, "id")?, arg(&args, "skipped")?))
        }
        "update_dose" => done(commands::update_dose_in(db, arg(&args, "id")?, arg(&args, "update")?)),
        "update_timeline_event" => {
            done(commands::update_timeline_event_in(db, arg(&args, "id")?, arg(&args, "update")?))
        }
        "delete_experience" => {
            let id: i64 = arg(&args, "id")?;
            commands::delete_experience_in(db, id).map_err(DispatchError::Failed)?;
            // Anything of it shared and not yet answered goes with it.
            if let Some(s) = app.try_state::<crate::sharing::Sharing>() {
                s.withdraw_experience(who.person, id);
            }
            ok(())
        }
        "delete_dose" => done(commands::delete_dose_in(db, arg(&args, "id")?)),
        "list_unit_kinds" => done(commands::list_unit_kinds_in(db, arg(&args, "substance")?)),
        "list_strains" => done(commands::list_strains_in(db, arg(&args, "substance")?)),
        "save_unit_kind" => {
            done(commands::save_unit_kind_in(db, arg(&args, "substance")?, arg(&args, "kind")?))
        }
        "delete_unit_kind" => done(commands::delete_unit_kind_in(db, arg(&args, "id")?)),
        "list_plans" => done(commands::list_plans_in(db)),
        "save_plan" => done(commands::save_plan_in(db, arg(&args, "plan")?)),
        "delete_plan" => {
            let id: i64 = arg(&args, "id")?;
            commands::delete_plan_in(db, id).map_err(DispatchError::Failed)?;
            // Anyone tagged who hasn't answered: the plan is gone, so is the tag.
            if let Ok(t) = tagging(app) {
                t.withdraw_plan(who.person, id);
            }
            ok(())
        }
        "link_plan" => done(commands::link_plan_in(db, arg(&args, "id")?, arg(&args, "outcome")?)),
        "set_bedtime" => done(commands::set_bedtime_in(db, arg(&args, "value")?)),
        "sleep_checkin" => done(commands::sleep_checkin_in(db, arg(&args, "night")?)),
        "log_sleep" => done(commands::log_sleep_in(db, arg(&args, "night")?, arg(&args, "rating")?)),
        "set_sleep_checkin" => done(commands::set_sleep_checkin_in(db, arg(&args, "on")?)),
        "kind_question" => done(commands::kind_question_in(db, arg(&args, "substance")?)),
        "pattern_note" => done(commands::pattern_note_in(db, arg(&args, "substance")?)),
        "substance_question" => done(commands::substance_question_in(db, arg(&args, "substance")?)),
        "substance_question_done" => done(commands::substance_question_done_in(db, arg(&args, "substance")?)),
        "set_substance_classes" => done(commands::set_substance_classes_in(db, arg(&args, "substance")?, arg(&args, "classes")?)),
        "answer_kind_question" => done(commands::answer_kind_question_in(
            db,
            arg(&args, "substance")?,
            arg(&args, "ask")?,
            arg(&args, "answer")?,
        )),
        "set_substance_kind" => {
            done(commands::set_substance_kind_in(db, arg(&args, "substance")?, arg(&args, "kind")?))
        }
        "delete_timeline_event" => done(commands::delete_timeline_event_in(db, arg(&args, "id")?)),
        "delete_substance" => done(commands::delete_substance_in(db, arg(&args, "id")?)),
        "remove_duplicate_entries" => done(commands::remove_duplicate_entries_in(db)),

        // --- safety: the same deterministic layers the desktop uses ---
        "check_combo" => ok(commands::check_combo_in(db, arg(&args, "names")?, arg(&args, "doses")?)),
        "interaction_classes" => ok(commands::interaction_classes()),
        "list_combos" => ok(commands::list_combos()),
        "emergency_resources" => ok(commands::emergency_resources()),

        // --- reference ---
        "pw_status" => done(commands::pw_status_in(db)),
        "pw_lookup" => done(commands::pw_lookup_in(db, arg(&args, "name")?)),
        "my_ref_get" => done(commands::my_ref_get_in(db, arg(&args, "name")?)),
        "my_ref_set" => done(commands::my_ref_set_in(db, arg(&args, "name")?, arg(&args, "timings")?)),
        "my_ref_delete" => done(commands::my_ref_delete_in(db, arg(&args, "name")?)),
        "ref_suggestions" => done(commands::ref_suggestions_in(db, arg(&args, "today")?)),
        "ref_suggestion_issues" => done(commands::ref_suggestion_issues_in(db, arg(&args, "keys")?)),
        "ref_suggestion_mark" => done(commands::ref_suggestion_mark_in(
            db,
            arg(&args, "keys")?,
            arg(&args, "private")?,
            arg(&args, "today")?,
        )),
        "ref_suggestion_later" => done(commands::ref_suggestion_later_in(db, arg(&args, "today")?)),
        "set_ref_suggestion_reminder" => done(commands::set_ref_suggestion_reminder_in(db, arg(&args, "on")?)),
        "pw_names" => done(commands::pw_names_in(db)),
        "canonical_name" => done(commands::canonical_name_in(db, arg(&args, "name")?)),
        "knowledge_search" => ok(commands::knowledge_search(
            app.state(),
            arg(&args, "query")?,
            arg(&args, "limit")?,
        )),
        "knowledge_status" => ok(commands::knowledge_status(app.state())),

        // --- another person on this server: their own journal, their own devices ---
        "person_unlock" => {
            let people = app.state::<People>();
            let password: String = arg(&args, "password")?;
            let opened = people.unlock(who.person, who.device, &password).map_err(DispatchError::Failed)?;
            // The dose reference lives inside each journal; load it into theirs.
            commands::refresh_dose_reference(app, &opened);
            ok(people.status(who.person, who.device))
        }
        "person_pin_unlock" => {
            let people = app.state::<People>();
            let pin: String = arg(&args, "pin")?;
            let sealed: String = arg(&args, "sealed")?;
            let opened = people.unlock_with_pin(who.person, who.device, &pin, &sealed).map_err(DispatchError::Failed)?;
            commands::refresh_dose_reference(app, &opened);
            ok(people.status(who.person, who.device))
        }
        // With a PIN and the password: returns the sealed password for this device to
        // keep. With no PIN: turns this device's PIN off.
        "person_set_pin" => {
            let people = app.state::<People>();
            let pin: Option<String> = arg(&args, "pin")?;
            let sealed = match pin {
                Some(pin) => {
                    let password: String = arg(&args, "password")?;
                    Some(people.set_pin(who.person, who.device, &password, &pin).map_err(DispatchError::Failed)?)
                }
                None => {
                    people.forget_pin(who.person, who.device).map_err(DispatchError::Failed)?;
                    None
                }
            };
            ok(json!({ "status": people.status(who.person, who.device), "sealed": sealed }))
        }
        // The code is in this answer and nowhere else: the server doesn't keep it.
        "person_set_recovery" => {
            let people = app.state::<People>();
            let password: String = arg(&args, "password")?;
            let code = people.set_recovery(who.person, who.device, &password).map_err(DispatchError::Failed)?;
            ok(json!({ "status": people.status(who.person, who.device), "code": code }))
        }
        "person_recover" => {
            let people = app.state::<People>();
            let code: String = arg(&args, "code")?;
            let new: String = arg(&args, "new")?;
            let (opened, next) = people.recover(who.person, who.device, &code, &new).map_err(DispatchError::Failed)?;
            commands::refresh_dose_reference(app, &opened);
            ok(json!({ "status": people.status(who.person, who.device), "code": next }))
        }
        "person_remember" => {
            let people = app.state::<People>();
            let remember: bool = arg(&args, "remember")?;
            let password: Option<String> = arg(&args, "password")?;
            people
                .set_remember(who.person, who.device, remember, password.as_deref())
                .map_err(DispatchError::Failed)?;
            ok(people.status(who.person, who.device))
        }
        "person_lock" => {
            let people = app.state::<People>();
            people.lock(who.person);
            ok(people.status(who.person, who.device))
        }
        "person_lock_after" => {
            let people = app.state::<People>();
            people.set_lock_after(who.person, arg(&args, "minutes")?).map_err(DispatchError::Failed)?;
            ok(people.status(who.person, who.device))
        }
        "person_change_password" => {
            let people = app.state::<People>();
            let current: String = arg(&args, "current")?;
            let new: String = arg(&args, "new")?;
            people.change_password(who.person, who.device, &current, &new).map_err(DispatchError::Failed)?;
            ok(people.status(who.person, who.device))
        }
        // Their journal as a file, still encrypted with their password. Base64 so it
        // rides in the same JSON as everything else; the phone saves it as a download.
        "export_my_journal" => {
            use base64::Engine;
            let bytes = app.state::<People>().backup(who.person).map_err(DispatchError::Failed)?;
            ok(json!({ "data": base64::engine::general_purpose::STANDARD.encode(bytes) }))
        }
        "my_devices" => ok(mine(app, who)),

        // --- tagging someone else on this server in a dose (tagging.rs) ---
        "tag_people" => {
            let tags = tagging(app)?;
            ok(json!({ "people": tags.people(who.person, &everyone(app)), "owner_name": tags.owner_name() }))
        }
        "tag_allow" => {
            let tags = tagging(app)?;
            let all = everyone(app);
            tags.allow(who.person, arg(&args, "other")?, arg(&args, "allow")?, &all).map_err(DispatchError::Failed)?;
            ok(tags.people(who.person, &all))
        }
        "tag_set_owner_name" => done(tagging(app)?.set_owner_name(&arg::<String>(&args, "name")?)),
        // Renames whoever the device belongs to, so nobody can rename anyone else.
        "tag_set_my_name" => done(set_my_name(app, who.person, &arg::<String>(&args, "name")?)),
        "tag_send" => {
            // Read from the sender's own journal, by id: what travels is what they
            // logged, never anything the request says it was.
            let dose = db.with(|c| crate::db::get_dose(c, arg::<i64>(&args, "doseId").unwrap_or(-1)))
                .map_err(|_| DispatchError::Failed("That dose isn't in your journal.".into()))?;
            let to: Vec<u32> = arg(&args, "to")?;
            done(tagging(app)?.send(who.person, &to, dose.id, (&dose).into()))
        }
        "tag_inbox" => ok(tagging(app)?.inbox(who.person, |id| name_of(app, id))),
        "tag_answer" => done(tagging(app)?.answer(who.person, arg(&args, "id")?, arg(&args, "accept")?)),
        "tag_sent" => ok(tagging(app)?.sent(who.person, |id| name_of(app, id))),
        "tag_plan" => {
            // Read from the sender's own journal, by id, as its share setting says.
            let plan_id: i64 = arg(&args, "planId")?;
            let plan = commands::plan_to_share_in(db, plan_id).map_err(DispatchError::Failed)?;
            let to: Vec<u32> = arg(&args, "to")?;
            done(tagging(app)?.send_plan(who.person, &to, plan_id, plan))
        }
        "tag_plan_inbox" => ok(tagging(app)?.plan_inbox(who.person, |id| name_of(app, id))),
        "tag_plan_answer" => done(tagging(app)?.plan_answer(who.person, arg(&args, "id")?, arg(&args, "accept")?)),
        "tag_plan_sent" => ok(tagging(app)?.plan_sent(who.person, |id| name_of(app, id))),
        // --- sharing a trip report, and a sitter's handoff (sharing.rs) ---
        "share_people" => {
            let s = app.try_state::<crate::sharing::Sharing>().ok_or_else(|| DispatchError::Failed("Sharing isn't available.".into()))?;
            ok(s.people(who.person, &everyone(app)))
        }
        "share_allow" => {
            let s = app.try_state::<crate::sharing::Sharing>().ok_or_else(|| DispatchError::Failed("Sharing isn't available.".into()))?;
            let all = everyone(app);
            s.allow(who.person, arg(&args, "other")?, arg(&args, "allow")?, &all).map_err(DispatchError::Failed)?;
            ok(s.people(who.person, &all))
        }
        "share_preview" => done(commands::share_build_in(db, arg(&args, "experienceId")?, arg(&args, "kind")?, &arg(&args, "picks")?)),
        "share_send" => done(commands::share_send_in(
            app,
            who.person,
            db,
            arg(&args, "experienceId")?,
            arg(&args, "to")?,
            arg(&args, "kind")?,
            &arg(&args, "picks")?,
            arg(&args, "expiresDays")?,
        )),
        "share_sent" => done(commands::share_sent_in(app, who.person, db, arg(&args, "experienceId")?)),
        "share_withdraw" => done(commands::share_withdraw_in(app, who.person, db, arg(&args, "id")?)),
        "share_inbox" => {
            let s = app.try_state::<crate::sharing::Sharing>().ok_or_else(|| DispatchError::Failed("Sharing isn't available.".into()))?;
            ok(s.inbox(who.person, |id| name_of(app, id)))
        }
        "share_answer" => done(commands::share_answer_in(
            app,
            who.person,
            db,
            arg(&args, "id")?,
            arg(&args, "accept")?,
            arg(&args, "keep")?,
            arg(&args, "title")?,
        )),
        "shared_reports" => done(commands::shared_reports_in(db)),
        "shared_report_delete" => done(commands::shared_report_delete_in(db, arg(&args, "id")?)),
        "owner_device_auth" => ok(owner_auth(app)?.method(&owner_db.path)),
        "pair_own_device" => {
            if is_owner {
                owner_check(app, &owner_db.path, &args)?;
            }
            let name: String = arg(&args, "name")?;
            // The phone says where it reached us (its own address bar), so the new
            // device's link and code point at the same place. Only drawn into the
            // code; nothing here is stored.
            let origin: Option<String> = arg(&args, "origin")?;
            let (device, token) =
                app.state::<Devices>().pair_for(&name, who.person).map_err(DispatchError::Failed)?;
            let qr = origin
                .filter(|o| o.starts_with("https://") || o.starts_with("http://"))
                .and_then(|o| commands::portal_qr(format!("{}/m#t={token}", o.trim_end_matches('/'))).ok());
            ok(json!({ "device": device, "token": token, "qr": qr }))
        }
        "unpair_my_device" => {
            if is_owner {
                owner_check(app, &owner_db.path, &args)?;
            }
            let id: u64 = arg(&args, "id")?;
            app.state::<Devices>().revoke_own(who.person, id).map_err(DispatchError::Failed)?;
            if !is_owner {
                let _ = app.state::<People>().forget_pin(who.person, id);
            }
            ok(mine(app, who))
        }

        _ => Err(DispatchError::NotExposed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rule 1. If this test ever needs "fixing", stop and re-read the module docs:
    /// binding anything but loopback publishes a substance journal to the network.
    #[test]
    fn the_portal_binds_loopback_only() {
        assert_eq!(BIND_ADDR, "127.0.0.1");
    }

    /// Rule 4, pinned. Adding any of these to `EXPOSED` should mean deleting a line
    /// here first — deliberately, having read why it's listed.
    #[test]
    fn the_dangerous_commands_are_not_reachable_from_a_phone() {
        let forbidden = [
            // The passphrase is typed in person or not at all.
            "unlock_db",
            "enable_encryption",
            "disable_encryption",
            "change_passphrase",
            // The desktop's filesystem is not the phone's business.
            "export_backup",
            "import_backup",
            "obsidian_export",
            "obsidian_import",
            // (`export_experience_markdown` *is* exposed: it only returns Markdown
            // text. This one writes it to a path on the desktop's disk.)
            "export_experience_file",
            "contribution_save",
            "data_dir",
            "reveal_data_dir",
            // Destroys the journal.
            "wipe_all_data",
            // Mutates app state from the desk only.
            "pw_update",
            // The portal may not reconfigure or disable itself — including publishing
            // itself to the tailnet, which is a decision made at the desk.
            "portal_status",
            "portal_enable",
            "portal_disable",
            "portal_qr",
            "portal_tailscale",
            "portal_serve",
            "portal_unserve",
            // Nor sign the built-in Tailscale in or out, or swap it for the app.
            "tailnet_connect",
            "tailnet_sign_out",
            "tailnet_use_app",
            // Nor pair new devices, list them, or revoke anyone — including itself.
            "portal_pair",
            "portal_devices",
            "portal_revoke",
            // Nor read the remembered passphrase's state or change it.
            "keychain_status",
            "keychain_remember",
            "keychain_forget",
            "server_prefs",
            "set_server_prefs",
            "set_menu_bar",
            // A server must never act as a client of another server on a device's say-so.
            "remote_status",
            "remote_connect",
            "remote_disconnect",
            "remote_call",
            "remote_flush",
            "remote_discard",
            "remote_upload_local",
            // Writes a file to this computer's disk.
            "save_markdown_file",
        ];
        for c in forbidden {
            assert!(!EXPOSED.contains(&c), "`{c}` must not be reachable from the phone");
        }
    }

    /// The allowlist is only load-bearing if `dispatch` consults it. A `match` arm
    /// added without a matching `EXPOSED` entry must stay unreachable.
    #[test]
    fn the_allowlist_is_checked_before_anything_else() {
        let src = include_str!("portal.rs");
        let guard = "if !EXPOSED.contains(&command) {\n        return Err(DispatchError::NotExposed);";
        assert!(src.contains(guard), "dispatch() must reject non-allowlisted commands up front");
    }

    // ---- Over a real socket ----
    //
    // The portal's surface is HTTP, so these stand up the actual server and talk to
    // it the way a phone would. Security properties asserted against the real
    // request path, not against a function in isolation.

    use crate::Knowledge;

    /// A running portal backed by a real (temporary) journal.
    fn serving() -> (tauri::AppHandle<tauri::test::MockRuntime>, u16, String) {
        serving_with(Knowledge(None))
    }

    fn serving_with(knowledge: Knowledge) -> (tauri::AppHandle<tauri::test::MockRuntime>, u16, String) {
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("mock app");

        let dir = std::env::temp_dir().join(format!("fn-portal-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{:?}.db", std::thread::current().id()));
        let _ = std::fs::remove_file(&path);
        let conn = crate::db::open(&path, None).unwrap();

        app.manage(Db::new(Some(conn), path.clone()));
        app.manage(knowledge);
        app.manage(Portal::default());
        // The phone asks for these preferences on every load (discreet mode);
        // without them each load panicked a worker until the portal stopped
        // answering, which cut `dev_portal` short.
        let _ = std::fs::remove_file(path.with_extension("server.json"));
        app.manage(crate::prefs::Prefs::load(path.with_extension("server.json")));
        // Asked for by the phone's update card, the same way.
        app.manage(crate::server_update::ServerUpdate::default());
        let _ = std::fs::remove_file(path.with_extension("devices.json"));
        let devices = Devices::load(path.with_extension("devices.json"));
        let (_, token) = devices.pair("Test phone").unwrap();
        app.manage(devices);
        let _ = std::fs::remove_file(path.with_extension("pin.json"));
        app.manage(crate::owner_auth::OwnerAuth::new(path.with_extension("pin.json")));

        let handle = app.handle().clone();
        let status = start(&handle).expect("portal starts");
        let port = status.port.unwrap();
        (handle, port, token)
    }

    #[test]
    fn a_phone_can_save_how_long_something_lasts() {
        let (_h, port, token) = serving();
        let timings = json!({ "route": "Oral", "onset": " 30–60 minutes ", "come_up": null, "peak": "1–2 hours",
                              "offset": "", "after_effects": null, "total": "6–8 hours" });
        assert_eq!(post(port, "my_ref_set", Some(&token), json!({ "name": "Nurtec", "timings": timings })).0, 200);
        let (code, body) = post(port, "pw_lookup", Some(&token), json!({ "name": "nurtec" }));
        assert_eq!(code, 200);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["mine"], true, "{body}");
        assert_eq!(v["roas"][0]["name"], "oral");
        assert_eq!(v["roas"][0]["onset"], "30–60 minutes", "trimmed");
        assert!(v["roas"][0]["offset"].is_null(), "an empty stage is left out");
        assert_eq!(post(port, "my_ref_delete", Some(&token), json!({ "name": "Nurtec" })).0, 200);
        assert_eq!(post(port, "pw_lookup", Some(&token), json!({ "name": "Nurtec" })).1, "null");
    }

    #[test]
    fn stopping_frees_the_port() {
        // Turning device access off has to let go of the port, or every off/on
        // leaks one until the range is used up ("no free port in 8787–8806").
        let (handle, port, _) = serving();
        handle.state::<Portal>().stop();
        let freed = (0..40).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::net::TcpListener::bind((BIND_ADDR, port)).is_ok()
        });
        assert!(freed, "port {port} still held after stop");
    }

    fn post(port: u16, cmd: &str, token: Option<&str>, body: Value) -> (u16, String) {
        let mut req = ureq::post(&format!("http://127.0.0.1:{port}/api/{cmd}"));
        if let Some(t) = token {
            req = req.set("Authorization", &format!("Bearer {t}"));
        }
        match req.send_json(body) {
            Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
            Err(ureq::Error::Status(code, r)) => (code, r.into_string().unwrap_or_default()),
            Err(e) => panic!("transport error: {e}"),
        }
    }

    // ---- Two people on one server (people.rs) ----

    /// A running portal with the owner's journal and a second person, Sam, whose
    /// journal doesn't exist yet. Returns the owner's token and Sam's.
    fn serving_two() -> (tauri::AppHandle<tauri::test::MockRuntime>, u16, String, String) {
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("mock app");
        let dir = std::env::temp_dir().join(format!("fn-people-portal-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");
        let conn = crate::db::open(&path, None).unwrap();
        app.manage(Db::new(Some(conn), path.clone()));
        app.manage(Knowledge(None));
        app.manage(Portal::default());
        app.manage(crate::prefs::Prefs::load(dir.join("server.json")));
        app.manage(crate::server_update::ServerUpdate::default());
        app.manage(crate::owner_auth::OwnerAuth::new(dir.join("phone_pin.json")));
        let people = People::load(&dir);
        let sam = people.add("Sam").unwrap();
        app.manage(people);
        app.manage(crate::tagging::Tagging::load(dir.join("tagging.json")));
        app.manage(crate::sharing::Sharing::load(dir.join("sharing.json")));
        let devices = Devices::load(dir.join("devices.json"));
        let (_, owner_token) = devices.pair("Owner phone").unwrap();
        let (_, sam_token) = devices.pair_for("Sam phone", sam.id).unwrap();
        app.manage(devices);
        let handle = app.handle().clone();
        let port = start(&handle).expect("portal starts").port.unwrap();
        (handle, port, owner_token, sam_token)
    }

    /// Someone closes their own journal from their phone; the owner can't do it
    /// for them, and locking needs no password, so a phone that's about to be
    /// handed over can always do it.
    #[test]
    fn a_person_locks_their_own_journal_from_their_phone() {
        let (app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "list_experiences", Some(&sam), json!({})).0, 200);

        assert_eq!(post(port, "person_lock", Some(&owner), json!({})).0, 403, "not the owner's to lock");
        let (status, body) = post(port, "person_lock", Some(&sam), json!({}));
        assert_eq!(status, 200, "{body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["unlocked"], false);
        let (status, body) = post(port, "list_experiences", Some(&sam), json!({}));
        assert_eq!(status, 503, "{body}");
        assert!(body.contains("\"locked\":true"), "{body}");
        assert_eq!(post(port, "person_lock", Some(&sam), json!({})).0, 200, "locking a locked journal is fine");
        assert_eq!(post(port, "emergency_resources", Some(&sam), json!({})).0, 200, "Help never waits");

        // How soon it locks by itself: their choice, from the list.
        assert_eq!(post(port, "person_lock_after", Some(&sam), json!({ "minutes": 60 })).0, 503, "needs the journal open");
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "person_lock_after", Some(&sam), json!({ "minutes": 7 })).0, 400);
        let (status, body) = post(port, "person_lock_after", Some(&sam), json!({ "minutes": 60 }));
        assert_eq!(status, 200, "{body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["lock_after"], 60);
        assert_eq!(post(port, "person_lock_after", Some(&owner), json!({ "minutes": 60 })).0, 403);
        drop(app);
    }

    fn new_session(title: &str) -> Value {
        json!({ "input": { "kind": "session", "title": title, "intention": "", "setting": "", "started_at": "2026-09-01T20:00:00Z" } })
    }

    #[test]
    fn another_persons_journal_is_locked_until_they_choose_a_password_but_help_still_answers() {
        let (_app, port, _owner, sam) = serving_two();
        let (status, body) = post(port, "db_status", Some(&sam), json!({}));
        assert_eq!(status, 200, "{body}");
        let st: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(st["new_journal"], true);
        assert_eq!(st["unlocked"], false);
        assert_eq!(st["person_name"], "Sam");

        // Journal commands wait for the password...
        let (status, body) = post(port, "list_experiences", Some(&sam), json!({}));
        assert_eq!(status, 503, "{body}");
        assert!(body.contains("locked"));
        // ...but Help and the combination checker never do.
        assert_eq!(post(port, "emergency_resources", Some(&sam), json!({})).0, 200);
        assert_eq!(post(port, "check_combo", Some(&sam), json!({ "names": ["MDMA", "tramadol"] })).0, 200);

        // Too short a password is refused; a real one creates the journal.
        let (status, body) = post(port, "person_unlock", Some(&sam), json!({ "password": "short" }));
        assert_eq!(status, 400, "{body}");
        let (status, body) = post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" }));
        assert_eq!(status, 200, "{body}");
        assert_eq!(post(port, "list_experiences", Some(&sam), json!({})).0, 200);
    }

    /// A PIN, end to end: set with the password while open, then the only way in
    /// besides the password while locked, from that device. Not the owner's.
    #[test]
    fn a_pin_unlocks_a_locked_journal_from_the_device_that_set_it() {
        let (app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        let (status, body) = post(port, "person_set_pin", Some(&sam), json!({ "pin": "4821", "password": "correct horse battery" }));
        assert_eq!(status, 200, "{body}");
        let r: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(r["status"]["pin"], true);
        let sealed = r["sealed"].as_str().unwrap().to_string();
        assert_eq!(post(port, "person_set_pin", Some(&owner), json!({ "pin": "4821", "password": "x" })).0, 403);

        // A restart locks it; the PIN reopens it.
        *app.state::<People>().db(2).unwrap().conn.lock().unwrap() = None;
        assert_eq!(post(port, "list_experiences", Some(&sam), json!({})).0, 503);
        let (status, body) = post(port, "person_pin_unlock", Some(&sam), json!({ "pin": "0000", "sealed": sealed }));
        assert_eq!(status, 400, "{body}");
        let (status, body) = post(port, "person_pin_unlock", Some(&sam), json!({ "pin": "4821", "sealed": sealed }));
        assert_eq!(status, 200, "{body}");
        assert_eq!(post(port, "list_experiences", Some(&sam), json!({})).0, 200);

        // Turned off, it no longer works.
        let (_, body) = post(port, "person_set_pin", Some(&sam), json!({ "pin": null }));
        assert!(body.contains("\"pin\":false"), "{body}");
        *app.state::<People>().db(2).unwrap().conn.lock().unwrap() = None;
        assert_eq!(post(port, "person_pin_unlock", Some(&sam), json!({ "pin": "4821", "sealed": sealed })).0, 400);
    }

    /// A forgotten password, end to end: the code is made with the journal open,
    /// works while it's locked, and is nobody's but Sam's.
    #[test]
    fn a_recovery_code_opens_a_locked_journal_with_a_new_password() {
        let (app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_set_recovery", Some(&sam), json!({ "password": "x" })).0, 503, "no journal yet");
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "create_experience", Some(&sam), new_session("SAMSECRET night")).0, 200);
        let (status, body) = post(port, "person_set_recovery", Some(&sam), json!({ "password": "correct horse battery" }));
        assert_eq!(status, 200, "{body}");
        let r: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(r["status"]["recovery"], true);
        let use_it = json!({ "code": r["code"], "new": "a brand new password" });

        app.state::<People>().lock(2);
        assert_eq!(post(port, "person_recover", Some(&owner), use_it.clone()).0, 403);
        let (status, body) = post(port, "person_recover", Some(&sam), use_it);
        assert_eq!(status, 200, "{body}");
        let r2: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(r2["status"]["unlocked"], true);
        assert!(r2["code"].is_string() && r2["code"] != r["code"], "a used code is replaced");
        let (_, body) = post(port, "list_experiences", Some(&sam), json!({}));
        assert!(body.contains("SAMSECRET"), "{body}");
        // Starting over is the owner's, at the computer: no phone can ask for it.
        assert!(!EXPOSED.iter().any(|c| c.contains("start_over")));
    }

    /// The core promise, against the real request path: everything one person's
    /// device can call never returns a word of the other person's journal.
    #[test]
    fn one_persons_device_never_sees_the_other_persons_entries() {
        let (_app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);

        assert_eq!(post(port, "create_experience", Some(&owner), new_session("OWNERSECRET evening")).0, 200);
        assert_eq!(post(port, "create_experience", Some(&sam), new_session("SAMSECRET night")).0, 200);

        let (_, mine) = post(port, "list_experiences", Some(&owner), json!({}));
        assert!(mine.contains("OWNERSECRET") && !mine.contains("SAMSECRET"), "{mine}");
        let (_, theirs) = post(port, "list_experiences", Some(&sam), json!({}));
        assert!(theirs.contains("SAMSECRET") && !theirs.contains("OWNERSECRET"), "{theirs}");

        // Every exposed command, as each person, with a spread of plausible ids.
        for (token, other) in [(&sam, "OWNERSECRET"), (&owner, "SAMSECRET")] {
            for cmd in EXPOSED {
                if ["person_unlock", "person_remember", "server_update_status", "server_update_install"].contains(cmd) {
                    continue; // hold no journal data: they change state or reach for the updater
                }
                for id in 1..=3 {
                    let (_, body) = post(port, cmd, Some(token), json!({ "id": id, "since": null, "names": ["LSD"], "text": "hi", "query": "x", "name": "LSD", "experienceId": id }));
                    assert!(!body.contains(other), "`{cmd}` leaked the other person's journal: {body}");
                }
            }
        }
    }

    /// Tagging, end to end: a tag carries one dose and nothing else, needs both to
    /// agree, and the sender hears back only whether it was accepted.
    #[test]
    fn a_tag_carries_one_dose_and_never_opens_the_other_journal() {
        let (_app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        let (_, body) = post(port, "create_experience", Some(&owner), new_session("OWNERSECRET evening"));
        let exp: Value = serde_json::from_str(&body).unwrap();
        let (_, body) = post(port, "log_dose", Some(&owner), json!({ "input": {
            "experience_id": exp["id"], "substance_name": "kratom", "amount": 3.0, "unit": "g",
            "route": "oral", "taken_at": "2026-10-07T20:00:00Z", "note": "OWNERNOTE", "form": "leaf" } }));
        let dose: Value = serde_json::from_str(&body).unwrap();
        let dose_id = dose["dose"]["id"].clone();

        // Not until both say yes.
        let (status, body) = post(port, "tag_send", Some(&owner), json!({ "doseId": dose_id, "to": [2] }));
        assert_eq!(status, 400, "{body}");
        assert_eq!(post(port, "tag_allow", Some(&owner), json!({ "other": 2, "allow": true })).0, 200);
        assert_eq!(post(port, "tag_allow", Some(&sam), json!({ "other": 1, "allow": true })).0, 200);
        let (status, body) = post(port, "tag_send", Some(&owner), json!({ "doseId": dose_id, "to": [2] }));
        assert_eq!(status, 200, "{body}");

        // Sam sees the dose, and none of the rest of the owner's entry.
        let (_, inbox) = post(port, "tag_inbox", Some(&sam), json!({}));
        assert!(inbox.contains("kratom") && inbox.contains("leaf"), "{inbox}");
        assert!(!inbox.contains("OWNERSECRET") && !inbox.contains("OWNERNOTE"), "{inbox}");
        let tags: Value = serde_json::from_str(&inbox).unwrap();
        // The owner can't answer Sam's tag, or send one of Sam's doses.
        assert_eq!(post(port, "tag_answer", Some(&owner), json!({ "id": tags[0]["id"], "accept": true })).0, 400);
        assert_eq!(post(port, "tag_send", Some(&sam), json!({ "doseId": 999, "to": [1] })).0, 400);
        assert_eq!(post(port, "tag_answer", Some(&sam), json!({ "id": tags[0]["id"], "accept": true })).0, 200);

        let (_, sent) = post(port, "tag_sent", Some(&owner), json!({}));
        assert!(sent.contains("accepted") && sent.contains("Sam"), "{sent}");
        assert!(sent.contains(&format!("\"dose_id\":{dose_id}")), "a sent tag knows its dose: {sent}");
        // Sam's journal is untouched by any of this: the phone logs it itself.
        let (_, theirs) = post(port, "list_experiences", Some(&sam), json!({}));
        assert_eq!(theirs.trim(), "[]");
        // Only the owner names the owner.
        assert_eq!(post(port, "tag_set_owner_name", Some(&sam), json!({ "name": "x" })).0, 403);
    }

    /// A finished trip report in the owner's journal, over the portal: a dose,
    /// a moment and a write-up. `sitting` makes it a sit kept for someone else.
    fn finished_report(port: u16, token: &str, sitting: bool) -> Value {
        let (_, body) = post(port, "create_experience", Some(token), json!({ "input": {
            "title": "Cabin night", "intention": "OWNERINTENT", "started_at": "2026-12-01T20:00:00Z", "sitting": sitting } }));
        let exp: Value = serde_json::from_str(&body).unwrap();
        post(port, "log_dose", Some(token), json!({ "input": {
            "experience_id": exp["id"], "substance_name": "psilocybin mushrooms", "amount": 2.0, "unit": "g",
            "route": "oral", "taken_at": "2026-12-01T20:05:00Z", "note": "" } }));
        post(port, "add_timeline_event", Some(token), json!({ "input": {
            "experience_id": exp["id"], "at": "2026-12-01T21:00:00Z", "note": "MOMENTNOTE", "mood": "", "intensity": null } }));
        let (status, body) = post(port, "end_experience", Some(token), json!({
            "id": exp["id"], "endedAt": "2026-12-02T02:00:00Z", "rating": 8, "notes": "WRITEUPTEXT" }));
        assert_eq!(status, 200, "{body}");
        exp["id"].clone()
    }

    /// Sharing a trip report, end to end: Sam has to allow it, only what was
    /// ticked travels, the preview is what arrives, and accepting keeps it in
    /// Sam's journal apart from Sam's entries.
    #[test]
    fn a_shared_report_carries_only_what_was_ticked_and_is_never_an_entry() {
        let (_app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        let id = finished_report(port, &owner, false);
        let picks = json!({ "writeup": true, "moments": false, "intention": false, "rating": false, "doses": false });
        let send = json!({ "experienceId": id, "to": 2, "kind": "report", "picks": picks, "expiresDays": 7 });

        let (status, body) = post(port, "share_send", Some(&owner), send.clone());
        assert_eq!(status, 400, "Sam hasn't allowed it: {body}");
        assert_eq!(post(port, "share_allow", Some(&sam), json!({ "other": 1, "allow": true })).0, 200);
        let (status, preview) = post(port, "share_preview", Some(&owner), json!({ "experienceId": id, "kind": "report", "picks": picks }));
        assert_eq!(status, 200, "{preview}");
        let (status, body) = post(port, "share_send", Some(&owner), send.clone());
        assert_eq!(status, 200, "{body}");
        let share_id: u64 = body.trim().parse().unwrap();

        let (_, inbox) = post(port, "share_inbox", Some(&sam), json!({}));
        assert!(inbox.contains("WRITEUPTEXT") && inbox.contains("\"expires_days\":7"), "{inbox}");
        for secret in ["OWNERINTENT", "MOMENTNOTE", "psilocybin"] {
            assert!(!inbox.contains(secret), "{secret} wasn't ticked: {inbox}");
        }
        let offered: Value = serde_json::from_str(&inbox).unwrap();
        let previewed: Value = serde_json::from_str(&preview).unwrap();
        assert_eq!(offered[0]["report"], previewed, "the preview is what arrives");

        // Nobody else answers it, sends Sam's, or withdraws the owner's.
        assert_eq!(post(port, "share_answer", Some(&owner), json!({ "id": share_id, "accept": true })).0, 400);
        assert_eq!(post(port, "share_send", Some(&sam), json!({ "experienceId": 999, "to": 1, "kind": "report", "picks": {} })).0, 400);
        assert_eq!(post(port, "share_withdraw", Some(&sam), json!({ "id": share_id })).0, 400);

        let (status, body) = post(port, "share_answer", Some(&sam), json!({ "id": share_id, "accept": true }));
        assert_eq!(status, 200, "{body}");
        let (_, kept) = post(port, "shared_reports", Some(&sam), json!({}));
        let kept: Value = serde_json::from_str(&kept).unwrap();
        assert_eq!((kept[0]["from_name"].as_str(), kept[0]["expires_at"].is_string()), (Some("Server owner"), true));
        let (_, theirs) = post(port, "list_experiences", Some(&sam), json!({}));
        assert_eq!(theirs.trim(), "[]", "never an entry");
        let (_, sent) = post(port, "share_sent", Some(&owner), json!({ "experienceId": id }));
        assert!(sent.contains("accepted") && sent.contains("Sam"), "{sent}");
        assert!(!sent.contains("WRITEUPTEXT"), "the sender's list holds no content: {sent}");

        assert_eq!(post(port, "shared_report_delete", Some(&sam), json!({ "id": kept[0]["id"] })).0, 200);
        assert_eq!(post(port, "shared_reports", Some(&sam), json!({})).1.trim(), "[]");
    }

    /// A sitter hands over a sit: the doses go by default, and accepting makes
    /// a finished experience of Sam's own.
    #[test]
    fn a_handoff_becomes_an_entry_in_the_journal_of_the_person_sat_for() {
        let (_app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "share_allow", Some(&sam), json!({ "other": 1, "allow": true })).0, 200);
        let own = finished_report(port, &owner, false);
        let all = json!({ "writeup": true, "moments": true, "intention": true, "rating": true, "doses": true });
        let (status, _) = post(port, "share_send", Some(&owner), json!({ "experienceId": own, "to": 2, "kind": "handoff", "picks": all }));
        assert_eq!(status, 400, "only a sit is handed over");
        let sat = finished_report(port, &owner, true);
        let (status, _) = post(port, "share_send", Some(&owner), json!({ "experienceId": sat, "to": 2, "kind": "report", "picks": all }));
        assert_eq!(status, 400, "a sit isn't shared on as a report");
        let (status, body) = post(port, "share_send", Some(&owner), json!({ "experienceId": sat, "to": 2, "kind": "handoff", "picks": all }));
        assert_eq!(status, 200, "{body}");
        let share_id: u64 = body.trim().parse().unwrap();

        let (status, body) = post(port, "share_answer", Some(&sam), json!({ "id": share_id, "accept": true, "title": "Mine now" }));
        assert_eq!(status, 200, "{body}");
        let v: Value = serde_json::from_str(&body).unwrap();
        let (_, e) = post(port, "get_experience", Some(&sam), json!({ "id": v["experience_id"] }));
        let e: Value = serde_json::from_str(&e).unwrap();
        assert_eq!((e["title"].as_str(), e["sitting"].as_bool(), e["rating"].is_null()), (Some("Mine now"), Some(false), true));
        assert_eq!((e["doses"].as_array().unwrap().len(), e["timeline"].as_array().unwrap().len()), (1, 1));
        assert!(e["notes"].as_str().unwrap().contains("Server owner sat for you"), "{e}");
        let (_, stats) = post(port, "usage_by_substance", Some(&sam), json!({}));
        assert!(stats.contains("psilocybin"), "the doses count as Sam's own: {stats}");
        let (_, sent) = post(port, "share_sent", Some(&owner), json!({}));
        assert!(sent.contains("handoff") && sent.contains("accepted"), "{sent}");

        // Withdrawing works until it's answered, and deleting the entry takes it back.
        let (_, body) = post(port, "share_send", Some(&owner), json!({ "experienceId": sat, "to": 2, "kind": "handoff", "picks": all }));
        let again: u64 = body.trim().parse().unwrap();
        assert_eq!(post(port, "share_withdraw", Some(&owner), json!({ "id": again })).0, 200);
        assert_eq!(post(port, "share_inbox", Some(&sam), json!({})).1.trim(), "[]");
        post(port, "share_send", Some(&owner), json!({ "experienceId": sat, "to": 2, "kind": "handoff", "picks": all }));
        assert_eq!(post(port, "delete_experience", Some(&owner), json!({ "id": sat })).0, 200);
        assert_eq!(post(port, "share_inbox", Some(&sam), json!({})).1.trim(), "[]");
    }

    #[test]
    fn a_plan_tag_carries_the_whole_plan_and_nothing_else_of_the_journal() {
        let (_app, port, owner, sam) = serving_two();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "tag_allow", Some(&owner), json!({ "other": 2, "allow": true })).0, 200);
        assert_eq!(post(port, "tag_allow", Some(&sam), json!({ "other": 1, "allow": true })).0, 200);
        post(port, "create_experience", Some(&owner), new_session("OWNERSECRET evening"));
        let plan = |limits: &str, id: Value| json!({ "plan": {
            "id": id, "title": "Forest walk", "starts_at": "2026-12-19T20:00:00Z", "intention": "OWNERINTENT",
            "setting": "The pines", "company": "others", "limits": limits,
            "people": [{ "id": 2, "name": "SAMTAG" }],
            "doses": [{ "substance_name": "LSD", "amount": 100.0, "unit": "µg", "route": "oral", "offset_min": 0, "note": "OWNERNOTE" }] } });

        let (_, body) = post(port, "save_plan", Some(&owner), plan("OWNERLIMIT", Value::Null));
        let id = serde_json::from_str::<Value>(&body).unwrap()["id"].clone();
        let (status, body) = post(port, "tag_plan", Some(&owner), json!({ "planId": id, "to": [2] }));
        assert_eq!(status, 200, "{body}");
        // The whole plan, so Sam knows what they'd be agreeing to...
        let (_, inbox) = post(port, "tag_plan_inbox", Some(&sam), json!({}));
        for shown in ["Forest walk", "2026-12-19", "The pines", "LSD", "100", "OWNERINTENT", "OWNERLIMIT", "OWNERNOTE"] {
            assert!(inbox.contains(shown), "{shown}: {inbox}");
        }
        // ...and nothing else: not who else is tagged, not the rest of the journal.
        assert!(!inbox.contains("SAMTAG") && !inbox.contains("OWNERSECRET"), "{inbox}");

        // Saving again refreshes the waiting tag rather than sending a second.
        post(port, "save_plan", Some(&owner), plan("NEWLIMIT", id.clone()));
        post(port, "tag_plan", Some(&owner), json!({ "planId": id, "to": [2] }));
        let (_, inbox) = post(port, "tag_plan_inbox", Some(&sam), json!({}));
        let tags: Value = serde_json::from_str(&inbox).unwrap();
        assert_eq!(tags.as_array().unwrap().len(), 1, "{inbox}");
        assert!(inbox.contains("NEWLIMIT"), "{inbox}");

        // Only Sam answers, and Sam's journal is untouched: their device saves the copy.
        assert_eq!(post(port, "tag_plan_answer", Some(&owner), json!({ "id": tags[0]["id"], "accept": true })).0, 400);
        assert_eq!(post(port, "tag_plan", Some(&sam), json!({ "planId": id, "to": [1] })).0, 400, "not Sam's plan");
        assert_eq!(post(port, "tag_plan_answer", Some(&sam), json!({ "id": tags[0]["id"], "accept": true })).0, 200);
        let (_, sent) = post(port, "tag_plan_sent", Some(&owner), json!({}));
        assert!(sent.contains("accepted") && sent.contains(&format!("\"plan_id\":{id}")), "{sent}");
        let (_, theirs) = post(port, "list_plans", Some(&sam), json!({}));
        assert_eq!(theirs.trim(), "[]");

        // Discarding takes back a tag nobody has answered.
        let (_, body) = post(port, "save_plan", Some(&owner), plan("x", Value::Null));
        let other = serde_json::from_str::<Value>(&body).unwrap()["id"].clone();
        post(port, "tag_plan", Some(&owner), json!({ "planId": other, "to": [2] }));
        assert_eq!(post(port, "delete_plan", Some(&owner), json!({ "id": other })).0, 200);
        let (_, inbox) = post(port, "tag_plan_inbox", Some(&sam), json!({}));
        assert_eq!(inbox.trim(), "[]");
    }

    #[test]
    fn everyone_names_themselves_and_nobody_else() {
        let (app, port, owner, sam) = serving_two();
        let (status, body) = post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" }));
        assert_eq!(status, 200, "{body}");

        // Sam renames Sam, and that's what the owner sees Sam as.
        let (status, body) = post(port, "tag_set_my_name", Some(&sam), json!({ "name": "  Samira " }));
        assert_eq!((status, body.as_str()), (200, "\"Samira\""));
        let (_, people) = post(port, "tag_people", Some(&owner), json!({}));
        assert!(people.contains("Samira"), "{people}");
        assert_eq!(app.state::<People>().name(2).as_deref(), Some("Samira"));

        // The owner renames the owner, and Sam sees it; Sam's name is untouched.
        let (status, _) = post(port, "tag_set_my_name", Some(&owner), json!({ "name": "Ari" }));
        assert_eq!(status, 200);
        let (_, people) = post(port, "tag_people", Some(&sam), json!({}));
        assert!(people.contains("Ari"), "{people}");
        assert_eq!(app.state::<People>().name(2).as_deref(), Some("Samira"));

        // Nobody can take a name someone else here already goes by, or go blank.
        assert_eq!(post(port, "tag_set_my_name", Some(&sam), json!({ "name": "ari" })).0, 400);
        assert_eq!(post(port, "tag_set_my_name", Some(&owner), json!({ "name": "SAMIRA" })).0, 400);
        assert_eq!(post(port, "tag_set_my_name", Some(&sam), json!({ "name": "   " })).0, 400);
    }

    #[test]
    fn the_owner_pairs_and_unpairs_from_a_phone_only_with_the_pin() {
        let (app, port, owner, _sam) = serving_two();
        let (_, how) = post(port, "owner_device_auth", Some(&owner), json!({}));
        assert_eq!(how, "\"off\"");
        app.state::<crate::owner_auth::OwnerAuth>().set_pin(Some("482913")).unwrap();
        let (_, how) = post(port, "owner_device_auth", Some(&owner), json!({}));
        assert_eq!(how, "\"pin\"");

        let (code, _) = post(port, "pair_own_device", Some(&owner), json!({ "name": "Tablet", "password": "000000" }));
        assert_eq!(code, 400, "a wrong PIN pairs nothing");
        let (code, body) = post(port, "pair_own_device", Some(&owner), json!({ "name": "Tablet", "password": "482913" }));
        assert_eq!(code, 200, "{body}");
        let tablet = app.state::<Devices>().list().into_iter().find(|d| d.name == "Tablet").unwrap();
        assert_eq!(tablet.person, OWNER);

        // Listing needs no PIN, and shows only the owner's devices.
        let (_, list) = post(port, "my_devices", Some(&owner), json!({}));
        assert!(list.contains("Tablet") && !list.contains("Sam phone"), "{list}");

        assert_eq!(post(port, "unpair_my_device", Some(&owner), json!({ "id": tablet.id })).0, 400);
        assert_eq!(post(port, "unpair_my_device", Some(&owner), json!({ "id": tablet.id, "password": "482913" })).0, 200);
        assert!(app.state::<Devices>().list().iter().all(|d| d.name != "Tablet"));
    }

    #[test]
    fn people_reach_only_their_own_commands_and_their_own_devices() {
        let (app, port, owner, sam) = serving_two();
        // Only the owner may install an update until they let others; only others
        // unlock from a phone.
        assert_eq!(post(port, "server_update_install", Some(&sam), json!({})).0, 403);
        assert_eq!(post(port, "server_update_status", Some(&sam), json!({})).0, 403);
        // Letting others alone isn't enough: phones installing has to be on too.
        app.state::<crate::prefs::Prefs>().update(|p| p.others_can_update = true).unwrap();
        assert_eq!(post(port, "server_update_status", Some(&sam), json!({})).0, 403);
        app.state::<crate::prefs::Prefs>().update(|p| p.phone_can_update = true).unwrap();
        // Allowed, but a locked journal unlocks first: nobody proved who's holding it.
        assert_eq!(post(port, "server_update_status", Some(&sam), json!({})).0, 503);
        assert_eq!(post(port, "person_unlock", Some(&owner), json!({ "password": "correct horse battery" })).0, 403);
        // The owner may pair from a phone, but only with the journal's password or
        // the phone PIN (owner_auth.rs); none is set here, so it's refused.
        let (code, body) = post(port, "pair_own_device", Some(&owner), json!({ "name": "x" }));
        assert_eq!(code, 400, "{body}");
        assert!(app.state::<Devices>().list().iter().all(|d| d.name != "x"));
        assert_eq!(post(port, "owner_device_auth", Some(&sam), json!({})).0, 403);

        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        let (_, body) = post(port, "my_devices", Some(&sam), json!({}));
        assert!(body.contains("Sam phone") && !body.contains("Owner phone"), "{body}");
        // Unlocked and allowed, Sam can ask; with nothing waiting, install is refused
        // by the updater's own rules rather than hidden.
        assert_eq!(post(port, "server_update_status", Some(&sam), json!({})).0, 200);
        assert_eq!(post(port, "server_update_install", Some(&sam), json!({ "anyway": true })).0, 400);
        app.state::<crate::prefs::Prefs>().update(|p| p.others_can_update = false).unwrap();
        assert_eq!(post(port, "server_update_status", Some(&sam), json!({})).0, 403);
        let list: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(list[0]["this"], true, "the asking device is marked as itself");

        // Sam can't un-pair the owner's phone, however the id is guessed.
        let owner_id = app.state::<Devices>().list().iter().find(|d| d.person == OWNER).unwrap().id;
        let (status, _) = post(port, "unpair_my_device", Some(&sam), json!({ "id": owner_id }));
        assert_eq!(status, 400);
        assert_eq!(post(port, "list_experiences", Some(&owner), json!({})).0, 200);

        // A second device of Sam's opens Sam's journal.
        let (status, body) =
            post(port, "pair_own_device", Some(&sam), json!({ "name": "Sam laptop", "origin": "https://box.example.ts.net" }));
        assert_eq!(status, 200, "{body}");
        let paired: Value = serde_json::from_str(&body).unwrap();
        assert!(paired["qr"].as_str().is_some_and(|q| q.contains("<svg")), "{body}");
        let token2 = paired["token"].as_str().unwrap().to_string();
        let (_, body) = post(port, "my_devices", Some(&token2), json!({}));
        assert!(body.contains("Sam laptop") && body.contains("Sam phone") && !body.contains("Owner phone"), "{body}");
        assert_eq!(post(port, "list_experiences", Some(&token2), json!({})).0, 200);

        // Removing Sam un-pairs every device of theirs at once.
        let people = app.state::<People>();
        app.state::<Devices>().revoke_person(2).unwrap();
        people.remove(2).unwrap();
        assert_eq!(post(port, "list_experiences", Some(&sam), json!({})).0, 401);
        assert_eq!(post(port, "list_experiences", Some(&token2), json!({})).0, 401);
        assert_eq!(post(port, "list_experiences", Some(&owner), json!({})).0, 200);
    }

    #[test]
    fn a_person_changes_their_password_and_exports_their_journal_from_their_own_device() {
        use base64::Engine;
        let (_app, port, owner, sam) = serving_two();
        // Neither works for the owner's phone, nor before Sam's journal is open.
        assert_eq!(post(port, "export_my_journal", Some(&owner), json!({})).0, 403);
        assert_eq!(post(port, "person_change_password", Some(&owner), json!({ "current": "x", "new": "y" })).0, 403);
        assert_eq!(post(port, "export_my_journal", Some(&sam), json!({})).0, 503);

        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "create_experience", Some(&sam), new_session("SAMSECRET night")).0, 200);
        let (status, body) = post(port, "export_my_journal", Some(&sam), json!({}));
        assert_eq!(status, 200, "{body}");
        let data = serde_json::from_str::<Value>(&body).unwrap()["data"].as_str().unwrap().to_string();
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
        assert!(!bytes.windows(9).any(|w| w == b"SAMSECRET"), "the backup is encrypted");

        let (status, body) =
            post(port, "person_change_password", Some(&sam), json!({ "current": "wrong one", "new": "a brand new password" }));
        assert_eq!(status, 400, "{body}");
        let (status, body) = post(
            port,
            "person_change_password",
            Some(&sam),
            json!({ "current": "correct horse battery", "new": "a brand new password" }),
        );
        assert_eq!(status, 200, "{body}");
        let (_, body) = post(port, "list_experiences", Some(&sam), json!({}));
        assert!(body.contains("SAMSECRET"), "still open after the change: {body}");
    }

    #[test]
    fn no_exposed_command_lets_a_phone_name_a_person() {
        // The person comes from the device. If a command ever grows a `person`
        // argument, this source check fails before it ships.
        let src = include_str!("portal.rs");
        let start = src.find("pub fn dispatch_as").unwrap();
        let dispatch = &src[start..start + src[start..].find("\n}\n").unwrap()];
        assert!(dispatch.contains("person_unlock"), "the slice must cover dispatch_as");
        assert!(!dispatch.contains("\"person\""), "dispatch_as must never read a person from the request");
    }

    #[test]
    fn an_unpaired_phone_gets_nothing() {
        let (_app, port, token) = serving();

        // No token at all.
        let (status, _) = post(port, "list_experiences", None, json!({}));
        assert_eq!(status, 401, "a request with no token must be refused");

        // A wrong token.
        let (status, _) = post(port, "list_experiences", Some(&"0".repeat(64)), json!({}));
        assert_eq!(status, 401, "a request with the wrong token must be refused");

        // The real one works, so the 401s above are the token doing its job and not
        // the endpoint being broken.
        let (status, body) = post(port, "list_experiences", Some(&token), json!({}));
        assert_eq!(status, 200, "the paired phone can read: {body}");
    }

    /// The desktop's "Paired successfully" light: it turns on when — and only when —
    /// a request arrives with the right token. A refused request must not light it,
    /// or someone probing the port would tell the user their phone is paired.
    #[test]
    fn the_paired_light_tracks_a_real_pairing() {
        let (app, port, token) = serving();
        let portal = app.state::<Portal>();

        assert!(!portal.status().paired, "nothing has paired yet");

        let (status, _) = post(port, "list_experiences", Some(&"0".repeat(64)), json!({}));
        assert_eq!(status, 401);
        assert!(!portal.status().paired, "a rejected token must not light the pairing indicator");

        let (status, _) = post(port, "list_experiences", Some(&token), json!({}));
        assert_eq!(status, 200);
        assert!(portal.status().paired, "a phone with the right token has paired");

        // Turning the portal off resets the light; the pairing itself persists.
        portal.stop();
        assert!(!portal.status().paired);
    }

    /// Not a test: a real portal on a throwaway journal, for driving the phone UI by
    /// hand or with a headless browser. Serves until killed. Prints the port and a
    /// device token. `cargo test --lib portal::tests::dev_portal -- --ignored --nocapture`
    /// Like `dev_portal`, with a second person: the owner and Sam, each letting
    /// the other tag them, Sam already unlocked. For trying tagging on two
    /// phones. Prints both tokens.
    #[test]
    #[ignore]
    fn dev_portal_two() {
        let (app, port, owner, sam) = serving_two();
        let subs = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        app.state::<Db>().with_mut(|c| crate::db::pw_replace_all(c, &subs)).unwrap();
        assert_eq!(post(port, "person_unlock", Some(&sam), json!({ "password": "correct horse battery" })).0, 200);
        assert_eq!(post(port, "tag_allow", Some(&owner), json!({ "other": 2, "allow": true })).0, 200);
        assert_eq!(post(port, "tag_allow", Some(&sam), json!({ "other": 1, "allow": true })).0, 200);
        let secs = std::env::var("FN_DEV_PORTAL_SECS").ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(3600);
        println!("DEV_PORTAL_TWO port={port} owner={owner} sam={sam} secs={secs}");
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }

    #[test]
    #[ignore]
    fn dev_portal() {
        // The real reference passages too, so Check → Search the reference works.
        let corpus = crate::knowledge::load_str(include_str!("../resources/dosewiki-corpus.json")).unwrap();
        let (app, port, token) = serving_with(Knowledge(Some(corpus)));
        let db = app.state::<Db>();
        // The real bundled dose reference, so interactions and street names behave as shipped.
        let subs = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        db.with_mut(|c| crate::db::pw_replace_all(c, &subs)).unwrap();
        db.with(|c| {
            let day = |d: i64, h: i64| {
                let t = std::time::SystemTime::now() - std::time::Duration::from_secs((d * 86400) as u64);
                let secs = t.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
                let midnight = secs - secs % 86400;
                let ts = midnight + h * 3600;
                c.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, 'unixepoch')", [ts], |r| r.get::<_, String>(0))
                    .unwrap()
            };
            let mk = |kind: &str, title: &str, start: String, end: Option<String>, notes: &str, rating: Option<i64>| {
                let e = crate::db::create_experience(c, &serde_json::from_value(json!({ "kind": kind, "title": title, "started_at": start })).unwrap()).unwrap();
                crate::db::update_experience(c, e.id, &serde_json::from_value(json!({ "title": title, "notes": notes, "rating": rating, "started_at": start, "ended_at": end, "intention": if kind == "session" { "Dance, stay with friends." } else { "" }, "setting": "" })).unwrap()).unwrap();
                e.id
            };
            let dose = |id: i64, s: &str, amt: f64, unit: &str, at: String| {
                crate::db::log_dose(c, &serde_json::from_value(json!({ "experience_id": id, "substance_name": s, "amount": amt, "unit": unit, "route": "oral", "taken_at": at })).unwrap()).unwrap();
            };
            let a = mk("session", "Festival day 2", day(40, 20), Some(day(39, 3)), "Long, warm night. Came up anxious, settled after an hour.\n\nWater every hour worked.", Some(7));
            dose(a, "MDMA", 120.0, "mg", day(40, 20));
            dose(a, "MDMA", 80.0, "mg", day(40, 22));
            crate::db::add_timeline_event(c, &serde_json::from_value(json!({ "experience_id": a, "at": day(40, 21), "note": "Coming up, a bit anxious", "intensity": 5 })).unwrap()).unwrap();
            let b = mk("session", "", day(6, 21), Some(day(6, 21)), "", None);
            dose(b, "Ketamine", 40.0, "mg", day(6, 21));
            mk("note", "Couldn't sleep", day(3, 2), None, "Thinking about the weekend. Want to plan it more carefully this time.", None);
            let d = mk("session", "", day(1, 22), Some(day(1, 22)), "", None);
            dose(d, "Cannabis", 0.3, "g", day(1, 22));
            Ok(())
        })
        .unwrap();
        // An hour unless FN_DEV_PORTAL_SECS says otherwise (a longer-lived demo).
        let secs = std::env::var("FN_DEV_PORTAL_SECS").ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(3600);
        println!("DEV_PORTAL port={port} token={token} secs={secs}");
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }

    /// Revoking a device shuts it out on its very next request, while the portal
    /// keeps running for everyone else.
    #[test]
    fn a_revoked_device_is_shut_out_immediately() {
        let (app, port, token) = serving();
        let (other, other_token) = app.state::<Devices>().pair("Laptop").unwrap();

        let (status, _) = post(port, "list_experiences", Some(&other_token), json!({}));
        assert_eq!(status, 200);
        app.state::<Devices>().revoke(other.id).unwrap();
        let (status, _) = post(port, "list_experiences", Some(&other_token), json!({}));
        assert_eq!(status, 401, "a revoked device must be refused");

        let (status, _) = post(port, "list_experiences", Some(&token), json!({}));
        assert_eq!(status, 200, "revoking one device must not affect another");
    }

    /// The single-entry export, end to end at the dispatch seam: the pure Markdown
    /// renderer is reachable and carries the whole story (title, doses, timeline),
    /// while its file-writing sibling stays desktop-only.
    #[test]
    fn a_single_entry_exports_as_markdown_but_never_as_a_file() {
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("mock app");

        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        conn.execute_batch(crate::db::schema_for_tests()).unwrap();
        let exp = crate::db::create_experience(
            &conn,
            &crate::db::ExperienceInput {
                kind: "session".into(),
                title: "River evening".into(),
                intention: "unwind".into(),
                setting: "home".into(),
                started_at: "2026-07-10T20:00:00Z".into(),
                sitting: false,
            },
        )
        .unwrap();
        crate::db::log_dose(
            &conn,
            &crate::db::DoseInput {
                experience_id: exp.id,
                substance_name: "Caffeine".into(),
                amount: Some(80.0),
                unit: "mg".into(),
                route: "oral".into(),
                taken_at: "2026-07-10T20:05:00Z".into(),
                note: "tea".into(),
                ..Default::default()
            },
        )
        .unwrap();
        crate::db::add_timeline_event(
            &conn,
            &crate::db::TimelineInput {
                experience_id: exp.id,
                at: "2026-07-10T21:00:00Z".into(),
                note: "calm and settled".into(),
                mood: "easy".into(),
                intensity: Some(3),
            },
        )
        .unwrap();
        app.manage(Db::new(Some(conn), std::env::temp_dir().join("fn-export-test-unused.db")));

        let handle = app.handle().clone();
        let v = dispatch(&handle, "export_experience_markdown", json!({ "id": exp.id }))
            .unwrap_or_else(|_| panic!("`export_experience_markdown` must be reachable"));
        let md = v["markdown"].as_str().expect("markdown text");
        assert!(md.contains("River evening"), "the title must be in the note");
        assert!(md.contains("Caffeine") && md.contains("80"), "the logged dose must be in the note");
        assert!(md.contains("calm and settled"), "the timeline note must be in the note");
        let name = v["filename"].as_str().expect("filename");
        assert_eq!(name, format!("2026-07-10-river-evening-{}.md", exp.id));

        // The file writer is a different animal — it touches the desktop's disk.
        assert!(
            matches!(
                dispatch(&handle, "export_experience_file", json!({ "id": exp.id, "dest": "/tmp/nope.md" })),
                Err(DispatchError::NotExposed)
            ),
            "`export_experience_file` must not be reachable through dispatch"
        );
    }

    #[test]
    fn the_phone_cannot_reach_a_desktop_only_command() {
        let (_app, port, token) = serving();
        for cmd in ["wipe_all_data", "unlock_db", "export_backup", "export_experience_file", "portal_disable"] {
            let (status, body) = post(port, cmd, Some(&token), json!({ "passphrase": "x" }));
            assert_eq!(status, 403, "`{cmd}` must not be reachable from a phone, got: {body}");
        }
    }

    #[test]
    fn a_dose_logged_from_the_phone_lands_in_the_journal_with_its_warnings() {
        let (app, port, token) = serving();

        let (status, body) = post(
            port,
            "create_experience",
            Some(&token),
            json!({ "input": { "title": "From the phone", "started_at": "2026-07-13T20:00:00Z" } }),
        );
        assert_eq!(status, 200, "{body}");
        let exp: Value = serde_json::from_str(&body).unwrap();
        let id = exp["id"].as_i64().unwrap();

        let (status, body) = post(
            port,
            "log_dose",
            Some(&token),
            json!({ "input": {
                "experience_id": id,
                "substance_name": "MDMA",
                "amount": 100.0,
                "unit": "mg",
                "route": "oral",
                "taken_at": "2026-07-13T20:05:00Z"
            }}),
        );
        assert_eq!(status, 200, "{body}");

        // It's really in the journal, not just echoed back.
        let n: i64 = app
            .state::<Db>()
            .with(|c| c.query_row("SELECT COUNT(*) FROM doses WHERE experience_id = ?1", [id], |r| r.get(0)))
            .unwrap();
        assert_eq!(n, 1, "the dose the phone logged should be in the journal");
    }

    /// Rule 3. The deterministic safety layers must answer the phone exactly as they
    /// answer the desktop — a combo check that goes quiet on a phone is worse than none.
    #[test]
    fn the_interaction_checker_answers_the_phone_too() {
        let (_app, port, token) = serving();
        // Opioid + benzodiazepine — respiratory depression, the combination that
        // actually kills people. If the portal ever fails to pass this one through,
        // the phone is a liability rather than a tool.
        let (status, body) = post(
            port,
            "check_combo",
            Some(&token),
            json!({ "names": ["heroin", "xanax"] }),
        );
        assert_eq!(status, 200, "{body}");
        let warnings: Value = serde_json::from_str(&body).unwrap();
        assert!(
            warnings.as_array().unwrap().iter().any(|w| w["severity"] == "danger"),
            "opioid + benzo must still be flagged `danger` over the portal, got: {body}"
        );
    }

    /// Rule 3, the other half: locking the journal on the desktop must close the door,
    /// even for an already-paired phone holding a valid token.
    #[test]
    fn locking_the_desktop_shuts_the_phone_out() {
        let (app, port, token) = serving();
        let (status, _) = post(port, "list_experiences", Some(&token), json!({}));
        assert_eq!(status, 200);

        // What unlock/lock does under the hood: drop the connection.
        *app.state::<Db>().conn.lock().unwrap() = None;

        let (status, body) = post(port, "list_experiences", Some(&token), json!({}));
        assert_eq!(status, 503, "a locked journal must not be served: {body}");
    }

    /// There is no Companion. The phone may still ask whether it's on, so an older
    /// cached page hides its chat, and the answer is always no; nothing can turn it on.
    #[test]
    fn the_companion_is_always_off() {
        let (_app, port, token) = serving();
        let (status, body) = post(port, "companion_enabled", Some(&token), json!({}));
        assert_eq!(status, 200, "{body}");
        assert_eq!(body.trim(), "false");
        assert!(!EXPOSED.contains(&"set_companion_enabled"));
        for gone in ["companion_chat", "companion_chat_start", "companion_chat_poll", "crisis_scan", "ai_start", "ai_status"] {
            assert!(!EXPOSED.contains(&gone), "{gone}");
        }
        assert!(EXPOSED.contains(&"discreet_available"));
        assert!(!EXPOSED.contains(&"set_discreet_available"));
    }

    /// Settings on every phone says which version the server runs, so anyone
    /// paired may ask, even with their journal locked. Installing stays guarded.
    #[test]
    fn every_phone_can_read_the_server_version() {
        assert!(EXPOSED.contains(&"server_version"));
        assert!(LOCKED_OK.contains(&"server_version"));
        assert!(!OWNER_UNLESS_ALLOWED.contains(&"server_version"));
        assert!(OWNER_UNLESS_ALLOWED.contains(&"server_update_install"));
    }

    /// Usage stats is read-only, so it belongs on the phone: allowlisted on
    /// purpose, and routed for a desktop whose journal is on a server.
    #[test]
    fn usage_stats_is_reachable_from_a_phone_and_a_client() {
        assert!(EXPOSED.contains(&"usage_stats"));
        assert!(crate::remote::ROUTED.contains(&"usage_stats"));
    }

    /// A phone may install a server update, but may never turn that permission on.
    #[test]
    fn a_phone_can_install_updates_but_not_grant_itself_the_right() {
        assert!(EXPOSED.contains(&"server_update_status"));
        assert!(EXPOSED.contains(&"server_update_install"));
        assert!(!EXPOSED.contains(&"set_phone_can_update"));
        assert!(!EXPOSED.contains(&"set_others_can_update"));
        assert!(!EXPOSED.contains(&"set_server_prefs"));
        assert!(!EXPOSED.contains(&"set_menu_bar"));
    }
}
