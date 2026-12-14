// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// The stand-in for Tauri's IPC in the web demo (build-web-demo.mjs): there is no
// backend, so reads are answered from demo-snapshot.json, which record-demo.mjs
// made by asking a seeded dev_portal. Every time in it is moved forward by however
// long ago it was recorded, so the live trip is still mid-session and "6 days
// since" is still 6 days. Anything else, edits included, is refused politely.
(() => {
  // Storage can be blocked (some privacy settings throw on any access), and the
  // app reads it unguarded as it starts, which the desktop app can rely on. Here,
  // give the page an in-memory stand-in instead: the demo runs, and only forgets
  // what was dismissed when it's reloaded.
  try {
    localStorage.getItem("fieldnotes.probe");
  } catch {
    const m = new Map();
    const mem = {
      getItem: (k) => (m.has(String(k)) ? m.get(String(k)) : null),
      setItem: (k, v) => void m.set(String(k), String(v)),
      removeItem: (k) => void m.delete(String(k)),
      clear: () => m.clear(),
      key: (i) => [...m.keys()][i] ?? null,
      get length() { return m.size; },
    };
    try { Object.defineProperty(window, "localStorage", { value: mem, configurable: true }); } catch {}
  }
  const store = {
    get: (k) => { try { return localStorage.getItem(k); } catch { return null; } },
    set: (k, v) => { try { localStorage.setItem(k, v); } catch {} },
  };
  // The app's start-up gate, Companion choice and first steps are skipped: the
  // gate speaks of data kept on this computer, which isn't what this page is.
  // The intro below says what Field Notes is instead.
  for (const k of ["hideDisclaimer", "companionChoiceMade", "firstStepsDismissed"]) store.set(`fieldnotes.${k}`, "1");
  if (store.get("fieldnotes.arcsChart") == null) store.set("fieldnotes.arcsChart", "1");

  const DAY = 86400000;
  const NOT_HERE = "Not in the web demo. Install Field Notes to keep your own journal.";
  const CHANGES = /^(add|create|update|delete|log|save|set|end|import|answer|remove|change|enable|disable|wipe|export|obsidian|person_|tag_send|tag_answer|sleep_checkin|link_plan)/;
  const NO_CHECK = "The web demo has this check only for common pairs. Install Field Notes to check any combination.";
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
    // By whole minutes, so a plan made for 11:00 still starts at 11:00 sharp:
    // its time field holds minutes, and a few stray seconds would read as an
    // unsaved change ("Not saved yet") the moment the plan is opened.
    .then((s) => shift(s, Math.round((Date.now() - Date.parse(s.recorded_at)) / 60_000) * 60_000));

  // The recorded range nearest to the `since` asked for.
  const usageFor = (s, since) => {
    if (!since) return s.usage.all;
    const days = (Date.now() - Date.parse(since)) / DAY;
    const keys = Object.keys(s.usage).filter((k) => k !== "all").map(Number);
    return s.usage[keys.reduce((a, b) => (Math.abs(b - days) < Math.abs(a - days) ? b : a))];
  };

  // A recorded combination check for these names (and, for a plan, these doses).
  // Times are compared as minutes from the first dose: the snapshot's times and
  // "now" both moved forward, so a plan's own timing still lines up. Amounts,
  // units, routes and timing must all match, so a plan edited here isn't given
  // the answer for a different plan.
  const nameKey = (ns) => JSON.stringify([...new Set(ns.map((n) => String(n).trim().toLowerCase()).filter(Boolean))].sort());
  const doseRows = (ds) => {
    const first = Math.min(...ds.map((d) => d.at_min));
    return ds
      .map((d) => ({ k: JSON.stringify([d.substance_name.trim().toLowerCase(), d.amount ?? null, d.unit ?? "", d.route ?? ""]), t: d.at_min - first }))
      .sort((a, b) => a.k.localeCompare(b.k) || a.t - b.t);
  };
  const sameDoses = (a, b) => {
    if (!a || !b || a.length !== b.length) return !a?.length && !b?.length;
    const x = doseRows(a), y = doseRows(b);
    return x.every((r, i) => r.k === y[i].k && Math.abs(r.t - y[i].t) <= 2);
  };
  const checkFor = (s, args) => {
    const k = nameKey(args.names ?? []);
    const hit = s.checks.find((c) => nameKey(c.names) === k && sameDoses(c.doses, args.doses));
    if (hit) return hit.warnings;
    // Only the Check tab's own button says so; the Plan screen re-checks as
    // it's edited and shows the reason in place.
    if (!args.doses) say(NO_CHECK);
    throw NO_CHECK;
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
      case "list_strains":
        return s.strains?.[String(args.substance ?? "").toLowerCase()] ?? [];
      case "check_combo":
        return checkFor(s, args);
      // The reference search needs the bundled corpus, which isn't here: say
      // it's unavailable, so Check hides it rather than failing.
      case "knowledge_status":
        return { available: false, chunks: 0 };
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
      // A save dialog ("Save as PDF…") would otherwise just do nothing.
      if (cmd === "plugin:dialog|save") say(NOT_HERE);
      if (cmd.startsWith("plugin:")) return null;
      return structuredClone(answer(await snapshot, cmd, args));
    },
  };

  // ---- What a visitor sees on top of the app: the demo banner and the intro ----
  // In the app's own colours and type (its :root variables and fonts.css), so
  // they read as part of it. Nothing here exists in the installed app.
  const css = document.createElement("style");
  css.textContent = `
    .fn-demo-bar { position: fixed; left: 0; right: 0; bottom: 12px; margin: 0 auto; z-index: 50;
      width: max-content; max-width: calc(100vw - 24px); box-sizing: border-box;
      display: flex; align-items: center; gap: 0.7rem;
      padding: 0.35rem 0.45rem 0.35rem 0.95rem; border-radius: 999px; border: 1px solid var(--edge);
      background: var(--card); color: var(--ink); box-shadow: 0 2px 12px rgba(0, 0, 0, 0.35);
      font: 0.85rem/1.35 var(--font-data, system-ui, sans-serif); transition: border-color 0.2s; }
    .fn-demo-bar.refused { border-color: var(--caution); }
    .fn-demo-bar button { flex: none; font: inherit; font-weight: 600; cursor: pointer; color: var(--accent);
      background: none; border: 1.5px solid var(--accent); border-radius: 999px; padding: 0.25rem 0.75rem; }
    .fn-demo-bar button:focus-visible, .fn-intro button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
    .fn-intro { box-sizing: border-box; width: min(520px, calc(100vw - 24px)); max-height: calc(100dvh - 24px);
      overflow: auto; margin: auto; padding: 1.5rem 1.5rem 1.3rem; border-radius: 16px;
      border: 1px solid var(--line); background: var(--card); color: var(--ink);
      font: 0.95rem/1.5 var(--font-data, system-ui, sans-serif); }
    .fn-intro::backdrop { background: rgba(0, 0, 0, 0.6); }
    .fn-intro .eyebrow { margin: 0 0 0.3rem; color: var(--muted); font-size: 0.8rem; font-weight: 600;
      letter-spacing: 0.06em; text-transform: uppercase; }
    .fn-intro h2 { margin: 0 0 0.6rem; font-size: 1.3rem; line-height: 1.25; }
    .fn-intro p { margin: 0 0 0.75rem; }
    .fn-intro .safety { border: 1px solid var(--caution); border-radius: 10px; padding: 0.6rem 0.85rem;
      background: color-mix(in srgb, var(--caution) 12%, transparent); font-size: 0.9rem; }
    .fn-intro .go { font: inherit; font-weight: 600; cursor: pointer; margin-top: 0.3rem; border: 0;
      border-radius: 999px; padding: 0.55rem 1.15rem; background: var(--accent); color: var(--accent-ink); }
    .fn-intro .go:hover { filter: brightness(1.08); }
    @media (max-width: 480px) {
      .fn-intro { padding: 1.15rem 1.1rem 1rem; font-size: 0.9rem; }
      .fn-intro h2 { font-size: 1.15rem; }
      .fn-demo-bar { bottom: 8px; font-size: 0.8rem; border-radius: 14px; }
    }
  `;

  // The banner: always there, says what this page is, and reopens the intro.
  const NOTE = "Web demo · a fictional journal · nothing you change here is saved";
  const bar = document.createElement("div");
  bar.className = "fn-demo-bar";
  const said = document.createElement("span");
  said.setAttribute("role", "status");
  said.textContent = NOTE;
  const about = document.createElement("button");
  about.type = "button";
  about.textContent = "About";
  about.setAttribute("aria-label", "About this demo");
  about.setAttribute("aria-haspopup", "dialog");
  bar.append(said, about);
  // Briefly, why an edit didn't happen (the app doesn't expect its own journal
  // to refuse one).
  let back;
  function say(text) {
    said.textContent = text;
    bar.classList.add("refused");
    clearTimeout(back);
    back = setTimeout(() => {
      said.textContent = NOTE;
      bar.classList.remove("refused");
    }, 4000);
  }

  // The intro: what Field Notes is, who it's for and what to try. Shown on a
  // first visit; once dismissed it stays closed (where storage allows) and the
  // banner's About brings it back.
  const SEEN = "fieldnotes.demoIntroSeen";
  const intro = document.createElement("dialog");
  intro.className = "fn-intro";
  intro.setAttribute("aria-labelledby", "fn-intro-title");
  intro.setAttribute("aria-describedby", "fn-intro-body");
  intro.innerHTML = `
    <p class="eyebrow">Field Notes · web demo</p>
    <h2 id="fn-intro-title">Keep track of your substance use and trips</h2>
    <div id="fn-intro-body">
      <p>For people who want to reflect on their use or keep trip reports. Log doses and experiences, look back at patterns over time, and export your reports.</p>
      <p><strong>Try it:</strong> Open an experience, then check out Stats and Plan. Everything here is made up, and nothing you change is saved.</p>
      <p class="safety"><strong>Safety note:</strong> The interaction checker flags only some risky combinations. No warning does not mean a combination is safe.</p>
    </div>
    <button type="button" class="go">Start exploring</button>`;
  const dismiss = () => intro.open && intro.close();
  intro.querySelector(".go").addEventListener("click", dismiss);
  // A click on the dim backdrop (the dialog itself, outside its content) closes it too.
  intro.addEventListener("click", (e) => {
    if (e.target !== intro) return;
    const r = intro.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dismiss();
  });
  // However it closes (the button, Escape, the backdrop), it stays closed, and
  // focus goes back to About when that's what opened it.
  let reopened = false;
  intro.addEventListener("close", () => {
    store.set(SEEN, "1");
    if (reopened) about.focus();
    reopened = false;
  });
  about.addEventListener("click", () => {
    reopened = true;
    intro.showModal();
  });

  addEventListener("DOMContentLoaded", () => {
    document.head.append(css);
    document.body.append(bar, intro);
    if (store.get(SEEN) !== "1") intro.showModal();
  });
})();
