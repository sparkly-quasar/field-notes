// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// The stand-in for Tauri's IPC from desktop.mjs, as a plain script: serve.mjs
// injects it into the desktop page when DEMO_TOKEN is set, so the demo journal
// opens in an ordinary browser window. Each command goes to the dev portal; the
// few desktop-only ones are answered here (the data folder shows /Users/demo/…).
(() => {
  const token = __DEMO_TOKEN__;
  for (const k of ["hideDisclaimer", "companionChoiceMade", "firstStepsDismissed"]) localStorage.setItem(`fieldnotes.${k}`, "1");
  if (localStorage.getItem("fieldnotes.arcsChart") == null) localStorage.setItem("fieldnotes.arcsChart", "1");
  const stubs = { set_companion_enabled: null, data_dir: "/Users/demo/Library/Application Support/Field Notes" };
  let cb = 0;
  // Every command and its answer, for record-demo.mjs to learn what a page asks for.
  const rec = (window.__FN_REC = []);
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    transformCallback: (f) => {
      const id = ++cb;
      window[`_${id}`] = f;
      return id;
    },
    convertFileSrc: (p) => p,
    invoke: async (cmd, args = {}) => {
      if (cmd in stubs) return structuredClone(stubs[cmd]);
      if (cmd.startsWith("plugin:")) return null;
      const r = await fetch(`/api/${cmd}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
        body: JSON.stringify(args),
      });
      const t = await r.text();
      rec.push({ cmd, args, ok: r.ok, status: r.status });
      if (!r.ok) throw t || `${cmd} failed`;
      return t ? JSON.parse(t) : null;
    },
  };
})();
