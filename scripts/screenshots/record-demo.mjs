// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Record the seeded demo journal for the web demo (build-web-demo.mjs): ask the
// dev portal every read the Journal, Stats and Plan tabs, Get help and Check
// make, and save the answers.
// The web demo has no backend; static-ipc.js answers from this file instead.
// usage: node record-demo.mjs <portalPort> <token> <out.json>
// Run after seed-demo.mjs, against the same dev_portal.
import fs from "node:fs";

const [port, token, out] = process.argv.slice(2);
if (!out) {
  console.error("usage: node record-demo.mjs <portalPort> <token> <out.json>");
  process.exit(1);
}
const call = async (cmd, args = {}) => {
  const r = await fetch(`http://127.0.0.1:${port}/api/${cmd}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
    body: JSON.stringify(args),
  });
  const t = await r.text();
  if (!r.ok) throw new Error(`${cmd} ${JSON.stringify(args)}: ${r.status} ${t}`);
  return t ? JSON.parse(t) : null;
};

const now = new Date();
const DAY = 86400000;
const today = now.toLocaleDateString("en-CA");

// Answers that don't depend on their arguments.
const fixed = {};
for (const cmd of [
  "discreet_available", "db_status", "list_substances", "list_experiences", "usage_by_substance", "pw_names",
  // Plan, Get help and Check.
  "list_plans", "emergency_resources", "list_combos", "interaction_classes",
]) {
  fixed[cmd] = await call(cmd);
}
fixed.ref_suggestions = await call("ref_suggestions", { today });

// Every entry, so any one can be opened.
const experiences = {};
for (const e of fixed.list_experiences) experiences[e.id] = await call("get_experience", { id: e.id });

// The dose reference for every substance the journal mentions.
const names = new Set(fixed.list_substances.map((s) => s.name));
for (const e of Object.values(experiences)) for (const d of e.doses ?? []) names.add(d.substance_name);
// And every part of a named combination ("the Borax combo"), which Check plots.
for (const c of fixed.list_combos) for (const s of c.slots) for (const o of s.options) names.add(o.name);
const pw = {};
for (const name of names) pw[name.toLowerCase()] = await call("pw_lookup", { name });

// Stats for each range the page offers (and the year before, for Trends),
// keyed by how far back `since` is. null is "All".
const ranges = [30, 90, 365, 730];
const usage = { all: await call("usage_stats", { since: null }) };
for (const days of ranges) usage[days] = await call("usage_stats", { since: new Date(now - days * DAY).toISOString() });

const snapshot = { recorded_at: now.toISOString(), fixed, experiences, pw, usage };
fs.writeFileSync(out, JSON.stringify(snapshot));
console.log(`recorded ${Object.keys(experiences).length} entries, ${names.size} substances, ${fixed.list_plans.length} plans → ${out} (${(fs.statSync(out).size / 1e6).toFixed(1)} MB)`);
