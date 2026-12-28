// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: Plans (plan.ts): planned times, what goes into the check, and how
// an amount is described against the reference. Never what it should be.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  fromTagged,
  planSendTo,
  planTagState,
  planTagsToSync,
  taggedDoseLines,
  taggedPrepDone,
  OFFSETS,
  OFFSET_MAX,
  PREP,
  candidates,
  compare,
  OFFSET_MIN,
  arcDoses,
  assumptions,
  blankPlan,
  checkInput,
  fromLocalInput,
  nextHour,
  offsetText,
  planLabel,
  planProgress,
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
  // Nobody is tagged until the person tags them.
  assert.deepEqual(p.people, []);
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

test("the plan set beside what was taken: facts, per substance", () => {
  const p = plan([dose("MDMA", 100), dose("MDMA", 50, 120), dose("Ketamine", 20, 180)]);
  const at = (h) => new Date(START + h * H).toISOString();
  const taken = [
    { substance_name: "MDMA", amount: 100, unit: "mg", taken_at: at(0.5) },
    { substance_name: "MDMA", amount: 0.06, unit: "g", taken_at: at(2) },
    { substance_name: "MDMA", amount: 60, unit: "mg", taken_at: at(3.5) },
    { substance_name: "Cannabis", amount: 2, unit: "hits", taken_at: at(5) },
  ];
  const c = compare(p, taken);
  assert.deepEqual(
    c.rows.map((r) => [r.name, r.planned, r.taken, r.only]),
    [
      ["MDMA", "2 doses, 150 mg in all", "3 doses, 220 mg in all", null],
      ["Ketamine", "20 mg", "", "planned"],
      ["Cannabis", "", "2 hits", "taken"],
    ],
  );
  assert.match(c.plannedSpan, / to /);
  assert.match(c.takenSpan, / to /);
  // Amounts that don't share a unit aren't added up.
  const mixed = compare(plan([dose("Kratom", 3, 0, "g")]), [
    { substance_name: "kratom", amount: 2, unit: "g", taken_at: at(0) },
    { substance_name: "Kratom", amount: 2, unit: "capsules", taken_at: at(1) },
  ]);
  assert.equal(mixed.rows[0].taken, "2 doses");
  // Names that mean the same substance line up when the screen says they do.
  const street = compare(plan([dose("acid", 0.1)]), [{ substance_name: "LSD", amount: 100, unit: "µg", taken_at: at(0) }], (a, b) =>
    [a, b].every((n) => ["acid", "lsd"].includes(n.toLowerCase())),
  );
  assert.equal(street.rows.length, 1);
  assert.equal(compare(plan([dose("MDMA", 100)]), []).takenSpan, "");
});

test("picking a trip report: the person's own sessions, nearest first", () => {
  const p = plan([]);
  const e = (id, h, extra = {}) => ({ id, kind: "session", started_at: new Date(START + h * H).toISOString(), sitting: false, ...extra });
  const all = [e(1, 30), e(2, 1), e(3, -60), e(4, 0, { kind: "note" }), e(5, 0.5, { sitting: true }), e(6, -3)];
  assert.deepEqual(candidates(p, all).map((x) => x.id), [2, 6, 1]);
  assert.deepEqual(candidates(p, all, false).map((x) => x.id), [2, 6, 1, 3]);
});

test("the prep list is a reminder, worded as one", () => {
  assert.ok(PREP.length >= 5);
  assert.equal(new Set(PREP.map((p) => p.key)).size, PREP.length);
  for (const p of PREP) assert.doesNotMatch(`${p.label} ${p.hint}`, /\b(must|required|before you can)\b/i);
  assert.match(PREP.find((p) => p.key === "people").solo, /800-484-3731/);
});

test("a plan tag goes to whoever is newly tagged, waiting, or asked again, never twice", () => {
  const sent = [
    { to: 2, plan_id: 4, status: "waiting" },
    { to: 3, plan_id: 4, status: "accepted" },
    { to: 5, plan_id: 4, status: "declined" },
    { to: 6, plan_id: 9, status: "accepted" },
  ];
  assert.equal(planTagState(sent, 4, 2), "waiting");
  assert.equal(planTagState(sent, 4, 6), "none", "another plan's tag");
  assert.equal(planTagState(sent, null, 2), "none", "an unsaved plan has none");
  const base = { planId: 4, partners: [2, 3, 5, 6, 7, 8], sent };
  // 2 waiting (refreshed), 3 added it (skipped), 5 declined (left alone),
  // 6 new to this plan, 7 was already in it when opened (the one who tagged me).
  assert.deepEqual(planSendTo({ ...base, tagged: [2, 3, 5, 6, 7], before: [2, 3, 5, 7] }), [2, 6]);
  assert.deepEqual(planSendTo({ ...base, tagged: [5], before: [5], again: [5] }), [5], "Tag again");
  assert.deepEqual(planSendTo({ ...base, tagged: [7], before: [7], retry: [7] }), [7], "a send that failed");
  // Someone who can't be tagged now never is.
  assert.deepEqual(planSendTo({ ...base, partners: [2], tagged: [2, 6], before: [] }), [2]);
  // Untagging someone still waiting still needs telling the server.
  assert.equal(planTagsToSync(4, [], sent), true);
  assert.equal(planTagsToSync(9, [], sent), false);
});

test("your copy of a tagged plan holds the shared event, and names who sent it", () => {
  const plan = {
    title: "Forest walk",
    starts_at: "2026-12-19T20:00:00.000Z",
    intention: "Their own reasons",
    setting: "The pines",
    company: "sitter",
    limits: "No redose after T+2:00",
    doses: [{ substance_name: "LSD", amount: 100, unit: "µg", route: "oral", offset_min: 0, note: "with food" }],
    prep: { done: ["tested", "meal"], own: [{ text: "Charge the speaker", done: true }, { text: "Not yet", done: false }] },
  };
  const mine = fromTagged({ from: 2, from_name: "Sam", plan });
  assert.equal(mine.id, undefined, "a new plan of my own");
  assert.equal(mine.title, "Forest walk");
  assert.equal(mine.starts_at, plan.starts_at);
  assert.equal(mine.setting, "The pines");
  assert.equal(mine.limits, "No redose after T+2:00");
  assert.equal(mine.company, "others");
  assert.deepEqual(mine.people, [{ id: 2, name: "Sam" }]);
  assert.deepEqual(mine.doses, plan.doses, "amounts, timing and notes come along");
  // Their intention and prep list were shown, but aren't made mine.
  assert.equal(mine.intention, "");
  assert.deepEqual(mine.prep, { done: [], own: [] });
  assert.deepEqual(taggedDoseLines(plan), ["LSD, 100 µg, at the start · with food"]);
  assert.deepEqual(taggedDoseLines({ doses: [{ ...plan.doses[0], amount: null, note: "", offset_min: 90 }] }), ["LSD, at T+1:30"]);
  assert.deepEqual(taggedPrepDone(plan.prep), ["Tested what I have", "Eat a light meal 2-3 hours before dosing", "Charge the speaker"]);
});

test("the after-peak prep item shows only on plans with a psychedelic", async () => {
  const { isPsychedelic, showsPrep } = await import("./plan.ts");
  const item = PREP.find((p) => p.key === "after_peak");
  assert.ok(item && item.psychedelic);
  assert.ok(isPsychedelic({ psychoactive: ["Psychedelics", "Lysergamides"] }));
  assert.ok(!isPsychedelic({ psychoactive: ["Stimulants"] }));
  assert.ok(!isPsychedelic(null));
  assert.ok(showsPrep(item, true));
  assert.ok(!showsPrep(item, false));
  assert.ok(showsPrep(PREP.find((p) => p.key === "water"), false));
  // The two food items don't contradict each other.
  assert.doesNotMatch(PREP.find((p) => p.key === "water").label, /something to eat nearby/i);
});

// ---- the plan while its trip report is live

const took = (substance_name, iso, amount = 100) => ({ substance_name, taken_at: iso, amount, unit: "mg" });

test("each logged dose stands for the next planned one of the same substance", () => {
  const p = plan([dose("MDMA", 40, 120), dose("MDMA", 100, 0), dose("Ketamine", 30, 180)]);
  const none = planProgress(p, []);
  assert.deepEqual(none.map((s) => [s.planned.offset_min, s.taken, s.at]), [[0, null, null], [120, null, null], [180, null, null]]);

  const one = planProgress(p, [took("mdma ", "2026-12-26T21:10:00Z")]);
  assert.deepEqual(one.map((s) => !!s.taken), [true, false, false]);
  // Counted from when it really began, not the plan's own start.
  assert.equal(new Date(one[1].at).toISOString(), "2026-12-26T23:10:00.000Z");

  const two = planProgress(p, [took("MDMA", "2026-12-26T23:30:00Z", 60), took("MDMA", "2026-12-26T21:10:00Z")]);
  assert.deepEqual(two.map((s) => s.taken?.taken_at ?? null), ["2026-12-26T21:10:00Z", "2026-12-26T23:30:00Z", null]);
});

test("something not on the plan leaves it as it was, and a skipped dose stays open", () => {
  const p = plan([dose("LSD", 100, 0, "µg"), dose("Cannabis", 5, 60)]);
  assert.deepEqual(planProgress(p, [took("Caffeine", "2026-12-26T21:00:00Z")]).map((s) => s.taken), [null, null]);
  const same = (a, b) => (a === "acid" ? "LSD" : a) === (b === "acid" ? "LSD" : b);
  assert.deepEqual(planProgress(p, [took("acid", "2026-12-26T21:00:00Z")], same).map((s) => !!s.taken), [true, false]);
  const skipped = planProgress(p, [took("Cannabis", "2026-12-26T21:00:00Z")]);
  assert.deepEqual(skipped.map((s) => !!s.taken), [false, true]);
  assert.equal(new Date(skipped[0].at).toISOString(), "2026-12-26T20:00:00.000Z");
});
