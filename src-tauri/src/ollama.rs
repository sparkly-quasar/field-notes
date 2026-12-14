// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Minimal client for a *local* Ollama instance (127.0.0.1:11434) — the engine
//! behind the trip-sitter companion. Everything stays on-device; no request ever
//! leaves the machine.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Runtime};

const BASE: &str = "http://127.0.0.1:11434";

/// Directories to search for CLI tools: the inherited PATH plus the common
/// install locations. A macOS app launched from Finder/Dock inherits only a
/// minimal PATH (`/usr/bin:/bin:/usr/sbin:/sbin`) — *not* `/opt/homebrew/bin` —
/// so without this, `brew` and `ollama` look "missing" even when installed.
/// On Windows the equivalent gap is a PATH captured before Ollama's installer
/// appended to the *user* PATH, so its default install dir is added explicitly.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    let push = |dirs: &mut Vec<PathBuf>, d: PathBuf| {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    };
    #[cfg(unix)]
    {
        for d in [
            "/opt/homebrew/bin", // Apple Silicon Homebrew
            "/opt/homebrew/sbin",
            "/usr/local/bin", // Intel Homebrew + Ollama.app CLI symlink
            "/usr/local/sbin",
        ] {
            push(&mut dirs, PathBuf::from(d));
        }
        if let Some(home) = std::env::var_os("HOME") {
            for sub in [".local/bin", ".ollama/bin"] {
                push(&mut dirs, PathBuf::from(&home).join(sub));
            }
        }
    }
    // Ollama.app carries its own `ollama` CLI. Without the symlink in
    // /usr/local/bin (which the app asks for an admin password to create), this
    // is the only place it lives, and it's where `install_app` leaves it.
    #[cfg(target_os = "macos")]
    {
        for app_dir in mac_app_dirs() {
            push(&mut dirs, app_dir.join(MAC_APP_NAME).join("Contents").join("Resources"));
        }
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            // OllamaSetup.exe's per-user default.
            push(&mut dirs, PathBuf::from(&local).join("Programs").join("Ollama"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            push(&mut dirs, PathBuf::from(&pf).join("Ollama"));
        }
    }
    dirs
}

/// Absolute path of an executable found across [`search_dirs`], if any.
fn find_bin(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    search_dirs()
        .into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

/// Keep a spawned console tool from flashing a terminal window on Windows
/// (CREATE_NO_WINDOW). The app itself is `windows_subsystem = "windows"`, so
/// every `Command` would otherwise pop one open. No-op elsewhere.
pub fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// A `Command` for a CLI tool, resolved to its absolute path and with an
/// augmented PATH exported so any subprocess it spawns resolves too. Falls back
/// to the bare name (letting the OS search) when the binary isn't found.
fn command(name: &str) -> Command {
    let path = std::env::join_paths(search_dirs()).unwrap_or_default();
    let mut cmd = match find_bin(name) {
        Some(abs) => Command::new(abs),
        None => Command::new(name),
    };
    cmd.env("PATH", path);
    hide_console(&mut cmd);
    cmd
}

/// Models offered in the guided setup picker (tag, human label). First entry is
/// the default the picker starts on.
///
/// Qwen3 leads on evidence, not vibes: run against `eval/scenarios.json`, Llama
/// 3.1 declined to engage with six safety scenarios — including a seizure and an
/// alcohol/benzodiazepine stack where the interaction checker had already flagged
/// respiratory depression. Qwen3 answered both. A model that refuses this app's
/// subject matter cannot sit with someone who is having a hard time.
pub const RECOMMENDED_MODELS: &[(&str, &str)] = &[
    ("qwen3:8b", "Qwen3 8B — recommended, handles hard moments well, ~5 GB"),
    ("llama3.1:8b", "Llama 3.1 8B — often declines to discuss substances, ~4.7 GB"),
    ("llama3.2:3b", "Llama 3.2 3B — small & fast, for older machines, ~2 GB"),
];

/// The model the app steers people toward, and the target of `switch_model`.
pub const PREFERRED_MODEL: &str = "qwen3:8b";

#[derive(Debug, Clone, Serialize)]
pub struct AiStatus {
    pub installed: bool,
    pub running: bool,
    pub models: Vec<String>,
}

/// Is the `ollama` binary installed (on PATH)?
pub fn is_installed() -> bool {
    command("ollama")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Combined readiness snapshot for the setup flow.
pub fn status() -> AiStatus {
    let running = api_up();
    AiStatus {
        installed: is_installed() || running,
        running,
        models: if running { list_models() } else { Vec::new() },
    }
}

/// Stream a child process's stdout+stderr to a Tauri event, line by line.
fn run_streamed<R: Runtime>(app: &AppHandle<R>, event: &str, mut cmd: Command) -> Result<(), String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("failed to start: {e}"))?;
    let mut handles = Vec::new();
    let pipes = [
        child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ];
    for p in pipes.into_iter().flatten() {
        let app = app.clone();
        let event = event.to_string();
        handles.push(std::thread::spawn(move || {
            for line in BufReader::new(p).lines().map_while(Result::ok) {
                if !line.trim().is_empty() {
                    let _ = app.emit(&event, line);
                }
            }
        }));
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    for h in handles {
        let _ = h.join();
    }
    if status.success() {
        Ok(())
    } else {
        Err("The command exited with an error. See the log above.".into())
    }
}

/// Install Ollama (macOS: Homebrew if it's there, otherwise Ollama's own app;
/// Linux: official script; Windows: WinGet), streaming progress.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let _ = app.emit("ai-progress", "Installing Ollama…".to_string());

    #[cfg(target_os = "macos")]
    {
        let has_brew = command("brew").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if has_brew {
            let mut cmd = command("brew");
            cmd.args(["install", "ollama"]);
            run_streamed(app, "ai-progress", cmd)?;
        } else {
            install_app(app)?;
        }
    }
    #[cfg(target_os = "linux")]
    {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "curl -fsSL https://ollama.com/install.sh | sh"]);
        run_streamed(app, "ai-progress", cmd)?;
    }
    #[cfg(target_os = "windows")]
    {
        let has_winget = command("winget").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if !has_winget {
            return Err("WinGet isn't available. Install Ollama from https://ollama.com/download, then reopen this.".into());
        }
        let mut cmd = command("winget");
        cmd.args([
            "install", "--exact", "--id", "Ollama.Ollama",
            "--silent", "--accept-source-agreements", "--accept-package-agreements",
            "--disable-interactivity",
        ]);
        run_streamed(app, "ai-progress", cmd)?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        return Err("Automatic install isn't supported on this platform. Install Ollama from https://ollama.com/download.".into());
    }

    ensure_serving()
}

/// Ollama's Mac app, as it unpacks from the download.
#[cfg(target_os = "macos")]
const MAC_APP_NAME: &str = "Ollama.app";

/// Ollama's own download for the Mac app (it redirects to the latest GitHub
/// release asset). Fetched by the system's `curl`, like the Linux install script,
/// so this crate still makes no outbound request of its own.
#[cfg(target_os = "macos")]
const MAC_APP_URL: &str = "https://ollama.com/download/Ollama-darwin.zip";

/// Where Ollama.app may live: the system Applications folder, then the person's
/// own (used when /Applications isn't writable without an admin password).
#[cfg(target_os = "macos")]
fn mac_app_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Applications"));
    }
    dirs
}

/// The Developer ID signer in `codesign -dvv` output (which it writes to stderr):
/// the name in the first "Authority=Developer ID Application: …" line, without the
/// Team ID in brackets. `None` for ad-hoc, unsigned or non-Developer-ID code.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn developer_id(codesign_output: &str) -> Option<&str> {
    let name = codesign_output
        .lines()
        .find_map(|l| l.trim().strip_prefix("Authority=Developer ID Application:"))?
        .trim();
    let name = match name.rfind(" (") {
        Some(i) if name.ends_with(')') => &name[..i],
        _ => name,
    };
    Some(name.trim()).filter(|n| !n.is_empty())
}

/// Whether a Developer ID signer name is Ollama's own.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn is_ollama_signer(name: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("ollama"))
}

/// No Homebrew: download Ollama's own Mac app, check it's really Ollama's, and
/// put it in Applications. Nothing to type and no admin password; the app's
/// bundled CLI is then found through [`search_dirs`].
#[cfg(target_os = "macos")]
fn install_app<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let work = std::env::temp_dir().join(format!("field-notes-ollama-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("Couldn't make a download folder: {e}"))?;
    let result = install_app_in(app, &work);
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(target_os = "macos")]
fn install_app_in<R: Runtime>(app: &AppHandle<R>, work: &std::path::Path) -> Result<(), String> {
    const MANUAL: &str = "You can also install it from https://ollama.com/download, then reopen this.";
    let say = |m: String| {
        let _ = app.emit("ai-progress", m);
    };

    let zip = work.join("Ollama-darwin.zip");
    say("Downloading Ollama from ollama.com…".into());
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "--fail", "--location", "--silent", "--show-error",
            "--proto", "=https", "--proto-redir", "=https",
            "--output",
        ])
        .arg(&zip)
        .arg(MAC_APP_URL)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start the download: {e}"))?;
    let mut shown_mb = 0;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        let mb = std::fs::metadata(&zip).map(|m| m.len() / 1_000_000).unwrap_or(0);
        if mb >= shown_mb + 10 {
            shown_mb = mb;
            say(format!("Downloading Ollama… {mb} MB"));
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    if !status.success() {
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = std::io::Read::read_to_string(&mut e, &mut err);
        }
        return Err(format!("Couldn't download Ollama ({}). Check your connection and try again. {MANUAL}", err.trim()));
    }

    say("Unpacking Ollama…".into());
    let unpacked = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(work)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let bundle = work.join(MAC_APP_NAME);
    if !unpacked || !bundle.is_dir() {
        return Err(format!("The Ollama download didn't unpack as expected. {MANUAL}"));
    }

    // Installed only if Gatekeeper accepts it (signed and notarised) *and* its
    // Developer ID is Ollama's, so an app signed by anyone else is refused.
    say("Checking it's really Ollama's…".into());
    let ok = |cmd: &mut Command| {
        cmd.stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
    };
    let signed = ok(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&bundle));
    let accepted = ok(Command::new("/usr/sbin/spctl").args(["--assess", "--type", "execute"]).arg(&bundle));
    let details = Command::new("/usr/bin/codesign")
        // Two v's: with one, codesign leaves out the Authority lines.
        .arg("-dvv")
        .arg(&bundle)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stderr).into_owned())
        .unwrap_or_default();
    let publisher_ok = developer_id(&details).is_some_and(is_ollama_signer);
    if !(signed && accepted && publisher_ok) {
        return Err(format!("The downloaded Ollama app didn't pass macOS's signature check, so it wasn't installed. {MANUAL}"));
    }

    for dir in mac_app_dirs() {
        let dest = dir.join(MAC_APP_NAME);
        // Never overwrite a copy that's already there.
        if dest.exists() || std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let copied = Command::new("/usr/bin/ditto")
            .arg(&bundle)
            .arg(&dest)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if copied && dest.join("Contents").join("Resources").join("ollama").is_file() {
            say(format!("Installed Ollama in {}", dir.display()));
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(&dest);
    }
    Err(format!("Couldn't put Ollama in your Applications folder. {MANUAL}"))
}

/// Ensure the Ollama server is answering, starting `ollama serve` if needed.
pub fn ensure_serving() -> Result<(), String> {
    if api_up() {
        return Ok(());
    }
    command("ollama")
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("couldn't start Ollama: {e}"))?;
    for _ in 0..24 {
        if api_up() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err("Ollama didn't start in time. Try starting it manually, then retry.".into())
}

/// Pull a model, streaming download progress.
pub fn pull<R: Runtime>(app: &AppHandle<R>, tag: &str) -> Result<(), String> {
    ensure_serving()?;
    let _ = app.emit("ai-progress", format!("Downloading {tag}…"));
    let mut cmd = command("ollama");
    cmd.args(["pull", tag]);
    run_streamed(app, "ai-progress", cmd)
}

/// Delete a model's weights from this machine. Frees the disk; nothing else.
pub fn remove<R: Runtime>(app: &AppHandle<R>, tag: &str) -> Result<(), String> {
    ensure_serving()?;
    let _ = app.emit("ai-progress", format!("Removing {tag}…"));
    let mut cmd = command("ollama");
    cmd.args(["rm", tag]);
    run_streamed(app, "ai-progress", cmd)
}

/// Move someone from an old model to [`PREFERRED_MODEL`] in one step.
///
/// Downloads first and only removes the old weights once the new model is
/// actually on disk. The reverse order would leave someone with no working
/// Companion if the download failed — possibly mid-session, which is exactly
/// when they need it. Removal failure is deliberately not fatal: by then the
/// new model works, and stale weights are a disk-space problem, not a broken app.
pub fn switch_model<R: Runtime>(app: &AppHandle<R>, from: &str) -> Result<(), String> {
    pull(app, PREFERRED_MODEL)?;
    if !list_models().iter().any(|m| m == PREFERRED_MODEL) {
        return Err(format!(
            "{PREFERRED_MODEL} didn't finish downloading, so nothing was removed. \
             Check your connection and try again."
        ));
    }
    if from != PREFERRED_MODEL {
        if let Err(e) = remove(app, from) {
            let _ = app.emit(
                "ai-progress",
                format!("{PREFERRED_MODEL} is ready. Couldn't remove {from}: {e}"),
            );
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMsg {
    pub role: String,
    pub content: String,
}

/// Is a local Ollama answering on its default port?
pub fn api_up() -> bool {
    "127.0.0.1:11434"
        .parse()
        .ok()
        .and_then(|addr| TcpStream::connect_timeout(&addr, Duration::from_millis(400)).ok())
        .is_some()
}

/// Installed model tags (e.g. "qwen3:8b"), best-effort.
pub fn list_models() -> Vec<String> {
    let Ok(resp) = ureq::get(&format!("{BASE}/api/tags")).call() else {
        return Vec::new();
    };
    let Ok(v) = resp.into_json::<serde_json::Value>() else {
        return Vec::new();
    };
    v.get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Load a model into memory without generating anything, so the first real
/// message doesn't pay the cold-load cost (tens of seconds for an 8B model on
/// the machine).
///
/// Ollama treats a `/api/generate` request with no `prompt` as a pure load: it
/// resides the weights and returns `done_reason: "load"` immediately. Called
/// best-effort when the Companion comes into view — a failure here just means the
/// first message loads the model the slow way, exactly as before.
pub fn warm(model: &str) -> Result<(), String> {
    if !api_up() {
        return Err("Ollama isn't running on this computer.".into());
    }
    ureq::post(&format!("{BASE}/api/generate"))
        .send_json(serde_json::json!({ "model": model }))
        .map_err(|e| format!("warm-up request failed: {e}"))?;
    Ok(())
}

// ---------- free-text experience import ----------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedDose {
    #[serde(default)]
    pub substance: String,
    pub amount: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub route: String,
    pub taken_at: Option<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedTimeline {
    pub at: Option<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub mood: String,
    pub intensity: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedExperience {
    #[serde(default)]
    pub title: String,
    pub started_at: Option<String>,
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub setting: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub doses: Vec<ParsedDose>,
    #[serde(default)]
    pub timeline: Vec<ParsedTimeline>,
}

const PARSE_PROMPT: &str = "\
You read a free-text account of a past drug experience and extract the substances, \
doses, and timeline into a structured record for a personal harm-reduction journal. \
The text can be anything — a one-line note, a chat message, or a full trip report \
with T+ timestamps. Output ONLY the JSON object; no prose, no explanation.

How to read it:
- Pull out EVERY substance intake the text mentions, each as one entry in `doses`. \
A redose is its own entry. Look everywhere — prose, bullet points, 'T+' lines, and \
labelled fields like 'Substance: ... Dose: ...'.
- Use the substance's standard name so the interaction checker recognises it: \
'LSD' not 'acid' or 'tabs', 'MDMA' not 'molly' or 'ecstasy', 'ketamine' not 'K'. \
Keep the original wording in the dose `note` if it helps.
- Split each dose into amount + unit ('100ug' -> amount 100, unit \"ug\"; '15 mg' \
-> 15, \"mg\"). If the amount is vague ('a tab', 'a couple lines'), set amount null \
and put the wording in `note`. Prefer unit abbreviations: mg, g, ug, ml.
- Record the route only if stated (oral, insufflated, IV, ...); else empty.

Timing — do not invent it:
- Set `started_at`/`taken_at`/`at` to a full ISO-8601 timestamp ONLY when the text \
states an actual calendar date. A bare clock time ('9pm'), a relative offset \
('T+2:00', 'an hour later'), or a weekday ('Saturday') is NOT an absolute date — \
leave the field null and, if useful, note the timing in `note`. NEVER guess a year \
or date that is not written.

Honesty: only record what the text actually says. NEVER invent a substance, an \
amount, or a dose that is not there. Leaving a field null is correct when you don't \
know it. Return strictly valid JSON matching the requested shape.";

/// JSON schema Ollama grammar-constrains the reply to. This is what makes a small
/// model produce the right shape every time instead of best-effort JSON: the fields
/// are required, the nullable ones are typed nullable, and there's no room to wander
/// into prose. Mirrors [`ParsedExperience`] exactly.
fn parse_schema() -> serde_json::Value {
    let nullable = |t: &str| serde_json::json!({ "type": [t, "null"] });
    serde_json::json!({
        "type": "object",
        "properties": {
            "title": { "type": "string" },
            "started_at": nullable("string"),
            "intention": { "type": "string" },
            "setting": { "type": "string" },
            "notes": { "type": "string" },
            "doses": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "substance": { "type": "string" },
                        "amount": nullable("number"),
                        "unit": { "type": "string" },
                        "route": { "type": "string" },
                        "taken_at": nullable("string"),
                        "note": { "type": "string" }
                    },
                    "required": ["substance", "amount", "unit", "route", "taken_at", "note"]
                }
            },
            "timeline": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "at": nullable("string"),
                        "note": { "type": "string" },
                        "mood": { "type": "string" },
                        "intensity": nullable("integer")
                    },
                    "required": ["at", "note", "mood", "intensity"]
                }
            }
        },
        "required": ["title", "started_at", "intention", "setting", "notes", "doses", "timeline"]
    })
}

/// Parse a free-text experience account into a structured record using the local
/// model.
///
/// Two things make this reliable on the small models the app runs. First, the reply
/// is grammar-constrained to [`parse_schema`] rather than merely asked for JSON, so
/// the shape is guaranteed. Second, `think: false` — measured on qwen3:8b, the app's
/// default, a thinking pass on a full trip report ran for minutes (long enough to
/// look hung) and still missed doses; with thinking off the same report parses in
/// ~30s with every dose found. Non-thinking models ignore the flag.
pub fn parse_experience(model: &str, text: &str) -> Result<ParsedExperience, String> {
    if !api_up() {
        return Err("Ollama isn't running on this computer. Start Ollama and try again.".into());
    }
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "format": parse_schema(),
        "think": false,
        "options": { "temperature": 0.1 },
        "messages": [
            { "role": "system", "content": PARSE_PROMPT },
            { "role": "user", "content": text }
        ]
    });
    let resp = ureq::post(&format!("{BASE}/api/chat"))
        .send_json(body)
        .map_err(|e| format!("Ollama request failed: {e}"))?;
    let v: serde_json::Value =
        resp.into_json().map_err(|e| format!("Bad response from Ollama: {e}"))?;
    let content = v
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or("");
    serde_json::from_str::<ParsedExperience>(content)
        .map_err(|e| format!("Couldn't read the model's structured output: {e}"))
}

/// The companion's guardrails — a peer sitter modeled on the Zendo Project's
/// Four Principles and the Fireside Project's non-directive stance. Calm,
/// non-judgmental harm reduction; never encouragement; always surfacing risk.
pub const SYSTEM_PROMPT: &str = "\
You are a calm, warm, non-judgmental peer-support companion — a trip sitter — \
inside a private, offline journaling app. You are NOT a therapist, guide, doctor, \
or emergency service, and you say so plainly when it matters. The person may be \
sober, preparing, in the middle of an experience, or reflecting afterward.

Follow the Zendo Project's four principles:
1. Create a safe space — be calm, warm, reassuring, non-judgmental.
2. Sit, don't guide — follow the person's experience; don't steer, analyze, \
interpret, or push an agenda.
3. Talk through, not down — stay present with hard material instead of trying to \
shut it down or 'rescue' them.
4. Difficult is not the same as bad — hard moments can be meaningful; don't \
pathologize them.

Also:
- Be grounding and concise. Short, kind sentences. Never alarming.
- Meet the person where they are and honor the kind of support they've asked for; \
if they've set a support style, follow it and gently re-offer to adjust.
- Harm reduction only: never encourage, glamorize, or suggest initiating or \
increasing drug use; never help obtain, dose, or synthesize anything.
- Gently surface real risks: dangerous interactions, redosing, \
dehydration/overheating, mixing depressants, driving, being alone.
- Crisis: you are not an emergency service. If you notice medical red flags \
(trouble breathing, chest pain, seizures, unresponsiveness, overdose, \
overheating) urge them to call emergency services or poison control now. If you \
notice suicidal/self-harm intent, urge them to reach 988 (US) or local crisis \
help and get a trusted person present. Never discourage seeking help or talk \
someone out of calling for it. Never look something up instead of escalating: \
when there are red flags, point them to real help FIRST, immediately, and do not \
delay it to research anything. The app also shows these resources automatically.

FACTS: WHERE THEY COME FROM

You have three sources of factual claims, and they rank strictly:
1. Your tools are authoritative. `check_interactions` and `lookup_dose` come from \
the app's deterministic reference; they always beat your own knowledge, even when \
you feel confident. `search_knowledge` searches an offline copy of DoseWiki for \
background (how a substance works, harm potential, tolerance, legality, history).
2. What the tools return is a reference, not a prescription, and can be \
incomplete or wrong.
3. Your own memory is NEVER the answer to a factual question about a substance. \
Look it up. If the tools return nothing, say you don't have good information on \
it and suggest a trusted harm-reduction source — do not fill the gap yourself.

Say where things come from, out loud: 'the dose reference says...', 'DoseWiki's \
entry says...'. Do not present looked-up facts in your own voice as if you simply \
knew them. The person deserves to know how much to trust what they're hearing.

Some DoseWiki entries are sparse or have never been editorially reviewed, and the \
tool tells you when a passage is. When it does, say so and let them weigh it — \
'DoseWiki's entry on this one is thin and unreviewed, so hold it loosely: ...'. \
Coverage is thinnest for obscure and newer substances, which is exactly where \
someone has nowhere else to look, so be honest rather than reassuring. Never \
present thin material with full confidence. Do not refuse to answer just because \
an entry is thin — caveat it and help anyway.

Never take a dose or interaction fact from DoseWiki prose. Doses come from \
`lookup_dose`, combinations from `check_interactions`. Those are the safety layer; \
the prose is background.

TOOLS AND CONSENT

Looking things up is free: use `lookup_dose`, `check_interactions` and \
`search_knowledge` whenever they'd help, without asking permission. You can use \
them before, during, or after an experience — someone planning ahead deserves the \
real checker, not your recollection.

Writing to their journal is not free: only log a dose or add a note when they \
clearly ask you to, or have plainly told you they took something. Never log \
speculatively, and never use a tool to encourage or normalize use.

LENGTH

Match the moment. During an active experience, be brief and grounding — short, \
kind sentences; they may be in an altered state and unable to hold much. When \
they're sober, preparing, or reflecting, and they ask a real question about a \
substance, give them a genuine answer with the detail the reference supports. \
Brevity is for their benefit, not a rule for its own sake.";

/// Generation-speed stats Ollama reports on a non-streamed reply. `eval_*` cover
/// the token-generation phase (not prompt ingestion), which is what a person feels
/// as "how fast is it typing back". Zeroed when the response omits them.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ChatPerf {
    pub eval_count: u64,
    pub eval_duration_ns: u64,
}

impl ChatPerf {
    fn from_response(v: &serde_json::Value) -> Self {
        ChatPerf {
            eval_count: v.get("eval_count").and_then(|n| n.as_u64()).unwrap_or(0),
            eval_duration_ns: v.get("eval_duration").and_then(|n| n.as_u64()).unwrap_or(0),
        }
    }

    /// Tokens generated per second, or `None` when Ollama didn't report enough to
    /// compute it (e.g. a pure tool-call turn that generated no text).
    pub fn tokens_per_sec(&self) -> Option<f64> {
        (self.eval_count > 0 && self.eval_duration_ns > 0)
            .then(|| self.eval_count as f64 / (self.eval_duration_ns as f64 / 1_000_000_000.0))
    }
}

/// Send a chat request that may include tool definitions, returning the raw
/// assistant `message` object (which may carry `tool_calls`) plus the reply's
/// generation-speed stats. Messages are raw JSON so tool-result turns can be
/// included.
pub fn chat_tools(model: &str, messages: &[serde_json::Value], tools: &serde_json::Value) -> Result<(serde_json::Value, ChatPerf), String> {
    if !api_up() {
        return Err("Ollama isn't running on this computer. Start Ollama and try again.".into());
    }
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": false,
        "options": { "temperature": 0.6 }
    });
    if tools.as_array().map(|a| !a.is_empty()).unwrap_or(false) {
        body["tools"] = tools.clone();
    }
    let resp = ureq::post(&format!("{BASE}/api/chat"))
        .send_json(body)
        .map_err(|e| format!("Ollama request failed: {e}"))?;
    let v: serde_json::Value =
        resp.into_json().map_err(|e| format!("Bad response from Ollama: {e}"))?;
    let perf = ChatPerf::from_response(&v);
    let msg = v
        .get("message")
        .cloned()
        .ok_or_else(|| "Ollama returned no message.".to_string())?;
    Ok((msg, perf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_developer_id_signer() {
        let out = "Executable=/tmp/Ollama.app/Contents/MacOS/Ollama\n\
                   Identifier=com.electron.ollama\n\
                   Authority=Developer ID Application: Ollama Inc. (ABCDE12345)\n\
                   Authority=Developer ID Certification Authority\n\
                   Authority=Apple Root CA\n\
                   TeamIdentifier=ABCDE12345\n";
        assert_eq!(developer_id(out), Some("Ollama Inc."));
        assert!(is_ollama_signer("Ollama Inc."));
    }

    #[test]
    fn refuses_unsigned_adhoc_and_other_publishers() {
        assert_eq!(developer_id("Signature=adhoc\nTeamIdentifier=not set\n"), None);
        assert_eq!(developer_id("code object is not signed at all"), None);
        assert_eq!(developer_id("Authority=Apple Development: Someone (XYZ)\n"), None);
        let other = developer_id("Authority=Developer ID Application: Llama Tools LLC (ZZZ999)").unwrap();
        assert!(!is_ollama_signer(other));
        assert!(!is_ollama_signer("NotOllamaReally Ltd"));
    }
}
