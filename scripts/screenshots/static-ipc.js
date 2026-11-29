// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// The stand-in for Tauri's IPC in the web demo (build-web-demo.mjs): there is no
// backend, so reads are answered from demo-snapshot.json, which record-demo.mjs
// made by asking a seeded dev_portal. Every time in it is moved forward by however
// long ago it was recorded, so the live trip is still mid-session and "6 days
// since" is still 6 days. Anything else, edits included, is refused politely.
(() => {
  for (const k of ["hideDisclaimer", "companionChoiceMade", "firstStepsDismissed"]) localStorage.setItem(`fieldnotes.${k}`, "1");
  if (localStorage.getItem("fieldnotes.arcsChart") == null) localStorage.setItem("fieldnotes.arcsChart", "1");

  const DAY = 86400000;
  const NOT_HERE = "Not in the web demo. Install Field Notes to keep your own journal.";
  const CHANGES = /^(add|create|update|delete|log|save|set|end|import|answer|remove|change|enable|disable|wipe|export|obsidian|person_|tag_send|tag_answer|sleep_checkin)/;
  const url = new URL("demo-snapshot.json", document.currentScript.src);

  // "2026-11-29 19:43:42" (SQLite) and "2026-10-20T20:00:00.000Z" (ISO), both UTC.
  const TS = /^(\d{4}-\d{2}-\d{2})([T ])(\d{2}:\d{2}:\d{2})(\.\d+)?(Z?)$/;
  const shiftTs = (s, by) => {
    const m = TS.exec(s);
    if (!m) return s;
    const iso = new Date(Date.parse(`${m[1]}T${m[3]}${m[4] ?? ""}Z`) + by).toISOString();
    return `${iso.slice(0, 10)}${m[2]}${iso.slice(11, 19)}${m[4] ? iso.slice(19, 19 + m[4].length) : ""}${m[5]}`;
  };
  const shift = (v, by) => {
    if (typeof v === "string") return shiftTs(v, by);
    if (Array.isArray(v)) return v.map((x) => shift(x, by));
    if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shift(x, by)]));
    return v;
  };
  const snapshot = fetch(url)
    .then((r) => r.json())
    .then((s) => shift(s, Date.now() - Date.parse(s.recorded_at)));

  // The recorded range nearest to the `since` asked for.
  const usageFor = (s, since) => {
    if (!since) return s.usage.all;
    const days = (Date.now() - Date.parse(since)) / DAY;
    const keys = Object.keys(s.usage).filter((k) => k !== "all").map(Number);
    return s.usage[keys.reduce((a, b) => (Math.abs(b - days) < Math.abs(a - days) ? b : a))];
  };

  const answer = (s, cmd, args) => {
    if (cmd in s.fixed) return s.fixed[cmd];
    switch (cmd) {
      case "get_experience":
        if (args.id in s.experiences) return s.experiences[args.id];
        throw "That entry isn't in the demo journal.";
      case "usage_stats":
        return usageFor(s, args.since);
      case "pw_lookup":
        return s.pw[String(args.name ?? "").toLowerCase()] ?? null;
      case "data_dir":
        return "/Users/demo/Library/Application Support/Field Notes";
      case "set_companion_enabled":
        return null;
    }
    // Only say so for something the visitor did; the page's own background
    // checks (remote_status, tag_people…) just fail quietly, as on a phone.
    if (CHANGES.test(cmd)) say(NOT_HERE);
    throw NOT_HERE;
  };

  let cb = 0;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    transformCallback: (f) => {
      const id = ++cb;
      window[`_${id}`] = f;
      return id;
    },
    convertFileSrc: (p) => p,
    invoke: async (cmd, args = {}) => {
      if (cmd.startsWith("plugin:")) return null;
      return structuredClone(answer(await snapshot, cmd, args));
    },
  };

  // Say what this is, where it can't be missed; and, briefly, why an edit didn't
  // happen (the app doesn't expect its own journal to refuse one).
  const NOTE = "Web demo · a fictional journal · nothing you change here is saved";
  const bar = document.createElement("div");
  bar.setAttribute("role", "status");
  bar.textContent = NOTE;
  bar.style.cssText =
    "position:fixed;left:50%;bottom:12px;transform:translateX(-50%);z-index:9999;padding:6px 14px;border-radius:999px;" +
    "font:13px/1.4 system-ui,sans-serif;background:#2b2440;color:#f3effa;box-shadow:0 2px 10px rgba(0,0,0,.25);" +
    "pointer-events:none;transition:background .2s";
  addEventListener("DOMContentLoaded", () => document.body.append(bar));
  let back;
  function say(text) {
    bar.textContent = text;
    bar.style.background = "#7a3e1d";
    clearTimeout(back);
    back = setTimeout(() => {
      bar.textContent = NOTE;
      bar.style.background = "#2b2440";
    }, 4000);
  }
})();
