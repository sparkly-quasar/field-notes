// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: Plans (plan.ts): planned times, what goes into the check, and how
// an amount is described against the reference. Never what it should be.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  OFFSETS,
  OFFSET_MAX,
  OFFSET_MIN,
  arcDoses,
  assumptions,
  blankPlan,
  checkInput,
  fromLocalInput,
  nextHour,
  offsetText,
  planLabel,
  rangeText,
  readAmount,
  roaFor,
  substancesOf,
  toLocalInput,
} from "./plan.ts";

const H = 3_600_000;
const START = Date.UTC(2026, 11, 19, 20, 0);
const range = (min, max) => ({ min, max });
const ROA = {
  name: "oral",
  units: "mg",
  threshold: 30,
  light: range(40, 75),
  common: range(75, 140),
  strong: range(140, 180),
  heavy: 180,
  onset: null,
  come_up: null,
  peak: null,
  offset: null,
  after_effects: null,
  total: "3-5 hours",
  half_life: null,
};
const INFO = { name: "MDMA", common_names: [], psychoactive: [], chemical: [], roas: [ROA], interactions: [] };
const dose = (substance_name, amount, offset_min = 0, unit = "mg") => ({
  substance_name,
  amount,
  unit,
  route: "oral",
  offset_min,
  note: "",
});
const plan = (doses) => ({ ...blankPlan(START), doses });

test("a new plan starts empty, at the next whole hour", () => {
  const p = blankPlan(nextHour(START + 17 * 60_000));
  assert.equal(Date.parse(p.starts_at), START + H);
  assert.deepEqual(p.doses, []);
  assert.equal(p.intention, "");
});

test("planned times read from the start", () => {
  assert.equal(offsetText(0), "At the start");
  assert.equal(offsetText(90), "T+1:30");
  assert.equal(offsetText(-30), "T−0:30");
  assert.equal(OFFSETS[0], OFFSET_MIN);
  assert.equal(OFFSETS.at(-1), OFFSET_MAX);
  assert.ok(OFFSETS.includes(0) && OFFSETS.includes(135));
  const [a, b] = arcDoses(plan([dose("MDMA", 100), dose("MDMA", 50, 120)]));
  assert.equal(Date.parse(a.taken_at), START);
  assert.equal(Date.parse(b.taken_at), START + 2 * H);
  assert.ok(a.id < 0 && b.id < 0, "planned doses never carry a real dose id");
});

test("recent doses count in the check only if they could still overlap", () => {
  const recent = [
    { substance_name: "Alcohol", taken_at: new Date(START - 3 * H).toISOString(), route: "oral", amount: 3, unit: "drinks" },
    { substance_name: "Caffeine", taken_at: new Date(START - 72 * H).toISOString(), route: "oral", amount: 100, unit: "mg" },
    { substance_name: "Cannabis", taken_at: new Date(START + 30 * H).toISOString(), route: "smoked", amount: 1, unit: "hit" },
  ];
  const { names, doses, counted } = checkInput(plan([dose("MDMA", 100), dose("Ketamine", 20, 180)]), recent);
  assert.deepEqual(counted, ["Alcohol"]);
  assert.deepEqual(names, ["MDMA", "Ketamine", "Alcohol"]);
  assert.equal(doses.find((d) => d.substance_name === "Ketamine").at_min, (START + 3 * H) / 60_000);
  // With nothing planned, the journal's doses aren't checked here at all.
  assert.deepEqual(checkInput(plan([]), recent).names, []);
});

test("an amount is described against the reference, never suggested", () => {
  assert.equal(readAmount(dose("MDMA", null), ROA), null, "no amount, nothing said");
  assert.equal(readAmount(dose("MDMA", 20), ROA).tier, "below");
  assert.equal(readAmount(dose("MDMA", 100), ROA).text, "A common dose by the reference.");
  const strong = readAmount(dose("MDMA", 150), ROA);
  assert.equal(strong.tier, "strong");
  assert.equal(strong.level, "care");
  assert.equal(readAmount(dose("MDMA", 0.1, 0, "g"), ROA).text, "A common dose by the reference.", "units convert");
  assert.equal(readAmount(dose("MDMA", 2, 0, "pills"), ROA).kind, "none", "a count with no weight isn't compared");
  assert.equal(readAmount(dose("MDMA", 100), null).kind, "none");
  for (const a of [20, 50, 100, 150, 400]) {
    const r = readAmount(dose("MDMA", a), ROA);
    assert.doesNotMatch(r.text, /\b(should|try|recommend|aim|take)\b/i, r.text);
  }
});

test("plant material says what it's read as", () => {
  const cactus = readAmount(dose("San Pedro", 20, 0, "g"), { ...ROA, units: "mg", light: range(100, 200), common: range(200, 300), strong: range(300, 500), heavy: 500, threshold: 50 });
  assert.match(cactus.text, /About 200 mg mescaline at a typical 1%: a common dose/);
  assert.match(readAmount(dose("Truffles", 15, 0, "g"), null).text, /mg psilocybin.*psilocybin scale/);
  assert.equal(assumptions("LSD").length, 1);
  assert.match(assumptions("Psilocybin mushrooms").join(" "), /batch to batch/);
  assert.match(assumptions("San Pedro").join(" "), /Mescaline's ranges/);
});

test("ranges and routes", () => {
  assert.equal(rangeText(range(75, 140)), "75–140");
  assert.equal(rangeText(range(0.5, null)), "0.5+");
  assert.equal(rangeText(range(null, null)), "—");
  assert.equal(roaFor(INFO, "")?.name, "oral");
  assert.equal(roaFor(INFO, "Oral")?.name, "oral");
  assert.equal(roaFor(INFO, "insufflated"), null, "another route's ranges are never borrowed");
});

test("labels and the start field", () => {
  const p = plan([dose("MDMA", 100), dose("mdma", 50, 120), dose("Ketamine", 20)]);
  assert.deepEqual(substancesOf(p), ["MDMA", "Ketamine"]);
  assert.equal(planLabel(p), "MDMA + Ketamine");
  assert.equal(planLabel({ ...p, title: " Cabin " }), "Cabin");
  assert.equal(planLabel(plan([])), "Untitled plan");
  const local = toLocalInput(new Date(START).toISOString());
  assert.equal(fromLocalInput(local), new Date(START).toISOString());
  assert.equal(fromLocalInput("2026-12-19T"), null);
});
