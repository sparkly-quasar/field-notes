// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: the web demo's in-memory journal (demo-journal.js), with the real
// checker (static/offline/field-notes.wasm, built by scripts/build-wasm.mjs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import "./demo-journal.js";

const at = (p) => new URL(`../../${p}`, import.meta.url);
const ex = (await WebAssembly.instantiate(readFileSync(at("static/offline/field-notes.wasm")), {})).instance.exports;
const give = (bytes, f) => {
  const p = ex.alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, p, bytes.length).set(bytes);
  try { return f(p, bytes.length); } finally { ex.dealloc(p, bytes.length); }
};
assert.ok(give(readFileSync(at("src-tauri/resources/dosewiki.json")), ex.load_reference) > 500);
const engine = (cmd, args) => {
  const p = give(new TextEncoder().encode(JSON.stringify({ cmd, args })), ex.call);
  const n = ex.result_len();
  const out = JSON.parse(new TextDecoder().decode(new Uint8Array(ex.memory.buffer, p, n)));
  ex.dealloc(p, n);
  if ("err" in out) throw new Error(out.err);
  return out.ok;
};

const T = "2026-12-14T20:00:00.000Z";
const later = (h) => new Date(Date.parse(T) + h * 3_600_000).toISOString();
const empty = () => ({ fixed: { list_experiences: [], list_plans: [] }, experiences: {}, pw: {} });
const start = (e = engine) => globalThis.FNDemoJournal(empty(), e, () => Date.parse(T));
const entry = (j, more = {}) => j.call("create_experience", { input: { title: "", started_at: T, ...more } }).id;
const log = (j, id, name, amount, unit = "mg", h = 0, more = {}) =>
  j.call("log_dose", { input: { experience_id: id, substance_name: name, amount, unit, route: "oral", taken_at: later(h), ...more } });

test("a dose is kept, names its entry, and is checked against the others in it", () => {
  const j = start();
  const id = entry(j);
  assert.deepEqual(log(j, id, "MDMA", 100).warnings, []);
  const { warnings } = log(j, id, "Tramadol", 50, "mg", 1);
  assert.ok(warnings.some((w) => w.severity === "danger"));
  const e = j.call("get_experience", { id });
  assert.equal(e.title, "MDMA");
  assert.equal(e.doses.length, 2);
  assert.deepEqual(j.call("list_experiences")[0].substances, ["MDMA", "Tramadol"]);
});

test("a day's acetaminophen adds up across entries and names, but not a sat-for person's", () => {
  const j = start();
  log(j, entry(j), "Tylenol", 2, "tablets", 0, { per_unit: 750, per_unit_unit: "mg" });
  const sat = entry(j, { sitting: true });
  assert.deepEqual(log(j, sat, "Paracetamol", 2000, "mg", 1).warnings, []);
  const w = log(j, entry(j), "Acetaminophen", 1500, "mg", 5).warnings;
  assert.equal(w.length, 1);
  assert.equal(w[0].severity, "caution");
  assert.match(w[0].message, /3 g of acetaminophen/);
});

test("a dose's amount adds its own caution, and edits are read again", () => {
  const j = start();
  const id = entry(j);
  const { dose, warnings } = log(j, id, "Diphenhydramine", 700);
  assert.equal(dose.profile.key, "deliriant");
  assert.ok(warnings.some((w) => w.severity === "caution"));
  const u = j.call("update_dose", { id: dose.id, update: { ...dose, amount: 25 } });
  assert.notEqual(u.profile?.key, "deliriant");
});

test("with no checker, nothing reads as safe", () => {
  const j = start(null);
  const { warnings } = log(j, entry(j), "MDMA", 100);
  assert.match(warnings[0].message, /wasn't checked/);
  assert.throws(() => j.call("check_combo", { names: ["MDMA", "Tramadol"] }), (e) => /nothing was checked/.test(e));
});

test("plans are saved, linked to a trip report, and discarded", () => {
  const j = start();
  const id = entry(j);
  const plan = { title: " Lake ", starts_at: T, company: "", doses: [{ substance_name: "LSD", amount: 100, offset_min: 60 }, { substance_name: " " }, { substance_name: "Cannabis", offset_min: 0 }], prep: { done: [], own: [] } };
  const p = j.call("save_plan", { plan });
  assert.equal(p.title, "Lake");
  assert.deepEqual(p.doses.map((d) => d.substance_name), ["Cannabis", "LSD"]);
  assert.equal(j.call("save_plan", { plan: { ...p, title: "Sea" } }).id, p.id);
  assert.equal(j.call("link_plan", { id: p.id, outcome: { kind: "was", experience_id: id } }).experience_id, id);
  j.call("delete_experience", { id });
  assert.equal(j.call("list_plans")[0].experience_id, null);
  j.call("delete_plan", { id: p.id });
  assert.deepEqual(j.call("list_plans"), []);
});

test("notes hold no doses, and the page never holds the journal's own objects", () => {
  const j = start();
  const note = entry(j, { kind: "note", title: "n" });
  assert.throws(() => log(j, note, "LSD", 100), (e) => /plain note/.test(e));
  j.call("get_experience", { id: note }).title = "changed";
  assert.equal(j.call("get_experience", { id: note }).title, "n");
});

test("strains logged under any name for a substance are suggested, newest first", () => {
  const j = start();
  const id = entry(j);
  log(j, id, "Shrooms", 1, "g", 0, { strain: "B+" });
  log(j, id, "Psilocybin Mushrooms", 1, "g", 1, { strain: "Penis Envy" });
  assert.deepEqual(j.call("list_strains", { substance: "Psilocybin mushrooms" }), ["Penis Envy", "B+"]);
});
