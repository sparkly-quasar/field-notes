<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
# README screenshots

How the images in `docs/screenshots/` are made: the real app, a fictional demo
journal, headless Chromium. Nothing here ships.

- **`seed.mjs`** writes the demo journal through the portal API: a few months of
  past entries, and a live trip report started 2h20m ago with two doses and
  moments, so the charts are mid-session whenever you run it.
- **`serve.mjs`** serves the built frontend and forwards `/api` to the dev
  portal, which serves no frontend of its own under test.
- **`phone.mjs`** drives `/m` at a phone viewport, as a paired phone.
- **`desktop.mjs`** drives the desktop page, with a stand-in for Tauri's IPC that
  sends each command to the portal. A few desktop-only commands are answered in
  the script instead (the data folder shows `/Users/demo/…`). The Companion chat
  needs Ollama, so `companion-chat.png` isn't made here.

## Run

```bash
npm run build                                  # the frontend to serve
cd src-tauri && cargo test --lib portal::tests::dev_portal -- --ignored --nocapture
# prints DEV_PORTAL port=<port> token=<token>; it serves for an hour (FN_DEV_PORTAL_SECS)

# in another terminal, from scripts/screenshots/ (Playwright on the path)
node seed.mjs <port> <token>                   # once per dev_portal run
node serve.mjs ../../build <port> 5173 &
node phone.mjs <token> ../../docs/screenshots
node desktop.mjs <token> ../../docs/screenshots
```

`FN_DEV_PORTAL_SECS` sets how long dev_portal serves (default 3600).

## A demo to show someone

- **`seed-demo.mjs`** runs `seed.mjs`, then adds about a year of fictional
  entries shaped so every Stats and Trends view has something to say (families
  rising and falling, redoses, caffeine as a routine with later cups, lorazepam
  as needed, sitter sessions, notes, sleep ratings, mushroom strains), and two
  plans: one coming up, one past and set beside its trip report. Seeded random, times
  relative to now. The README screenshots still use `seed.mjs` alone.
- **`demo.sh`** does it all: starts dev_portal (temp journal, never your data
  folder), seeds it, serves on `127.0.0.1:5173` with `DEMO_TOKEN` set so
  `serve.mjs` injects **`demo-ipc.js`** (desktop.mjs's IPC stand-in) into the
  desktop page, and opens it as a standalone Chrome window with a throwaway
  profile. It prints the phone link (`/m#t=<token>`) and when it stops.

```bash
npm run build
scripts/screenshots/demo.sh 8      # hours to keep serving; Ctrl-C stops it
```

The Tauri build checks that the Tailscale sidecar exists. If you haven't built
it (`scripts/build-tailnet.sh`, needs Go), any file at
`src-tauri/binaries/fieldnotes-tailnet-<target>` will do for dev_portal.

Set `CHROMIUM_PATH` if Playwright's own browser isn't installed. Times show in
America/New_York; the phone is in light mode, and the desktop as it ships.

## The web demo (GitHub Pages)

The same demo journal, with no backend, so people can try Field Notes in a
browser before installing it. `.github/workflows/web-demo.yml` builds and
deploys it on each `v*` tag (or by hand from the Actions tab).

- **`record-demo.mjs`** asks a seeded dev_portal every read the Journal, Stats
  and Plan tabs, Get help and Check make (every entry, the dose reference for
  each substance in the journal, Stats for 30/90/365/730 days and All, plans,
  help lines, named combinations) and saves the answers to one JSON file.
- **`demo-journal.js`** is the journal a visitor can change: it starts from that
  file and keeps what they add, edit and delete in the page's memory, answering
  as `db.rs` does. Nothing is stored or sent; reloading starts over. It never
  judges a dose itself: warnings, dose profiles and names come from the app's
  own checker in WebAssembly (`src-tauri/wasm`, the one phones use), and if that
  can't load, a dose says it wasn't checked. `npm test` covers it
  (`demo-journal.test.mjs`).
- **`static-ipc.js`** is the IPC stand-in for Pages: it loads the checker and the
  recorded file, moving every time in it forward by however long ago it was
  recorded, so the live trip is still mid-session, and passes journal commands
  to `demo-journal.js`. Anything that needs the installed app is refused, and the
  demo banner says so.
  It also draws what a visitor sees on top of the app, in the app's own colours:
  - **The banner** at the bottom ("Web demo · a fictional journal…"), with an
    **About** button that reopens the intro.
  - **The intro**, a dialog on the first visit: what Field Notes is, who it's
    for, what to try, that what you add stays in the tab, and the interaction
    checker's limits. Closing it (its button, Escape or the backdrop) sets
    `fieldnotes.demoIntroSeen`, so it stays closed on reload. To see it again,
    use About, or remove that key from localStorage.
  - The app's own start-up screen, Companion choice and first steps are marked
    seen instead. That screen says the data stays on this computer, which isn't
    what a hosted page is.
  - **Local storage is replaced** with an in-memory one. The app remembers
    substance names there (the unit last used for each), and nothing typed in the
    demo should outlive the tab. Only `demoIntroSeen` goes in the real one. This
    also covers browsers that block storage.
  - **What doesn't work here.** Stats stays on the recorded sample year, without
    what a visitor adds (the banner says so). Export this entry, Save as PDF,
    Import, Settings and the reference search need the installed app. Keep the
    intro's "Try it" pointing at things that work.
  - **Times move by whole minutes**, so a plan made for 11:00 still opens at
    11:00 and doesn't read as edited.
- **`build-web-demo.mjs`** copies the built frontend, the snapshot, the dose
  reference and the two scripts into a folder for Pages, loading the scripts first
  on the desktop page, under a new version each build. The phone view is left out.

To find what another tab asks for, run `demo.sh`, use the tab, then read
`window.__FN_REC` in the window's console: `demo-ipc.js` logs every command
there. Add what it needs to `record-demo.mjs` and `static-ipc.js`.

To try it locally (the base path must match where it's served). For a seeded
dev_portal, run `DEMO_NO_WINDOW=1 scripts/screenshots/demo.sh`; its port and
token are on the `DEV_PORTAL` line of `portal.log` in its temp folder
(`$TMPDIR/fieldnotes-demo.*`).

```bash
FN_BASE_PATH=/field-notes npm run build
node scripts/screenshots/record-demo.mjs <port> <token> /tmp/snap.json   # a seeded dev_portal, as above
node scripts/screenshots/build-web-demo.mjs build /tmp/snap.json /tmp/site/field-notes
python3 -m http.server -d /tmp/site 8765   # then open http://127.0.0.1:8765/field-notes/
npm run build                              # put build/ back for the app and demo.sh
```
