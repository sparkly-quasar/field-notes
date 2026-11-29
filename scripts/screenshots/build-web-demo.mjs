// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Put together the web demo for GitHub Pages: the built frontend, the snapshot
// from record-demo.mjs, and static-ipc.js loaded before the app on the desktop
// page. The phone view (/m) is left out: it needs a computer to pair with.
// Build the frontend with FN_BASE_PATH set to where the demo will live (for a
// project page, "/<repo>") so its asset links point there.
// usage: node build-web-demo.mjs <buildDir> <snapshot.json> <outDir>
import fs from "node:fs";
import path from "node:path";

const [build, snapshot, out] = process.argv.slice(2);
if (!out) {
  console.error("usage: node build-web-demo.mjs <buildDir> <snapshot.json> <outDir>");
  process.exit(1);
}
fs.rmSync(out, { recursive: true, force: true });
fs.cpSync(build, out, { recursive: true });
fs.rmSync(path.join(out, "m"), { recursive: true, force: true });
fs.rmSync(path.join(out, "m.html"), { force: true });
fs.copyFileSync(snapshot, path.join(out, "demo-snapshot.json"));
fs.copyFileSync(new URL("./static-ipc.js", import.meta.url), path.join(out, "static-ipc.js"));

// Before anything else in <head>, so the app finds its "IPC" when it starts.
const index = path.join(out, "index.html");
const html = fs.readFileSync(index, "utf8");
const base = html.match(/href="([^"]*)\/favicon\.png"/)?.[1] ?? "";
fs.writeFileSync(index, html.replace("<head>", `<head><script src="${base}/static-ipc.js"></script>`));
// Pages serves 404.html for any other path; the app is one page, so send it home.
fs.copyFileSync(index, path.join(out, "404.html"));
// Keep Pages from running Jekyll, which would hide _app/.
fs.writeFileSync(path.join(out, ".nojekyll"), "");
console.log(`web demo → ${out}${base ? ` (served under ${base}/)` : ""}`);
