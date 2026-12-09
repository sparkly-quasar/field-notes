// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Coming back after an update.
//!
//! Tauri's own restart starts the new binary as a child of the old process and
//! then exits. On macOS that can leave nothing running: the freshly installed
//! build isn't notarized, so Gatekeeper holds its first launch for a security
//! scan, and while it waits the old app quits and launchd ends everything in the
//! old app's process group, the new copy included. The phone said "Restarting…"
//! and the server never came back (v0.39.0, installed from a phone).
//!
//! So on macOS a small helper in its own process group waits for this process to
//! be gone and then opens the app the way Finder does (`open -a`), through
//! LaunchServices. Waiting first also means the new copy gets the old one's port
//! (the phone's Tailscale address points at it) and the journal to itself.
//! Elsewhere, and if the helper can't be started, Tauri's restart is used.

use tauri::{AppHandle, Runtime};

/// Quit and start again, picking up a just-installed update.
pub fn relaunch<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        match macos::spawn_relauncher() {
            Ok(()) => {
                app.exit(0);
                return;
            }
            Err(e) => eprintln!("relaunch helper didn't start ({e}); using Tauri's restart"),
        }
    }
    app.restart();
}

/// For the window's own "Install update": same relaunch as an update from a phone.
#[tauri::command]
pub fn relaunch_after_update<R: Runtime>(app: AppHandle<R>) {
    relaunch(&app);
}

#[cfg(target_os = "macos")]
mod macos {
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// Waits (at most a minute) for `$1` to exit, then opens the app at `$2`,
    /// passing on the rest as its arguments.
    pub(super) const SCRIPT: &str = r#"pid=$1; app=$2; shift 2
i=0
while /bin/kill -0 "$pid" 2>/dev/null && [ "$i" -lt 300 ]; do /bin/sleep 0.2; i=$((i+1)); done
exec /usr/bin/open -a "$app" --args "$@""#;

    /// `…/Field Notes.app` from `…/Field Notes.app/Contents/MacOS/field_notes`.
    pub(super) fn bundle_of(exe: &Path) -> Option<PathBuf> {
        let macos = exe.parent()?;
        let contents = macos.parent()?;
        let bundle = contents.parent()?;
        (macos.file_name()? == "MacOS"
            && contents.file_name()? == "Contents"
            && bundle.extension()? == "app")
            .then(|| bundle.to_path_buf())
    }

    pub(super) fn spawn_relauncher() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bundle = bundle_of(&exe).ok_or("not running from an app bundle")?;
        Command::new("/bin/sh")
            .arg("-c")
            .arg(SCRIPT)
            .arg("field-notes-relaunch")
            .arg(std::process::id().to_string())
            .arg(&bundle)
            .args(std::env::args_os().skip(1))
            // Its own process group, so it outlives this app's.
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_the_bundle_only_inside_one() {
            assert_eq!(
                bundle_of(Path::new("/Applications/Field Notes.app/Contents/MacOS/field_notes")),
                Some(PathBuf::from("/Applications/Field Notes.app"))
            );
            assert_eq!(bundle_of(Path::new("/x/target/debug/field_notes")), None);
        }

        #[test]
        fn the_helper_waits_for_the_app_then_opens_it() {
            // A stand-in for the old app, and `open` swapped for echo.
            // Reaped as soon as it ends, as launchd reaps the real one.
            let mut old = Command::new("/bin/sleep").arg("1").spawn().unwrap();
            let pid = old.id().to_string();
            let reaper = std::thread::spawn(move || old.wait());
            let script = SCRIPT.replace("exec /usr/bin/open -a", "echo");
            let started = std::time::Instant::now();
            let out = Command::new("/bin/sh")
                .args(["-c", &script, "t", &pid, "/A.app", "--hidden"])
                .process_group(0)
                .output()
                .unwrap();
            reaper.join().unwrap().unwrap();
            assert!(started.elapsed() >= std::time::Duration::from_millis(800));
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "/A.app --args --hidden");
        }
    }
}
