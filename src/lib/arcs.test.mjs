// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: active arcs (arcs.ts), on reference timings and tiers.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  DRINKS_PER_HOUR,
  amountsText,
  amountAt,
  buildSeries,
  drinksAt,
  drinksClearAt,
  heightFor,
  parseSpan,
  phaseOf,
  redoseOf,
  routeFor,
  tierOf,
  TIER_HEIGHT,
} from "./arcs.ts";

const H = 3_600_000;
const T0 = Date.UTC(2026, 9, 8, 21, 0);
const iso = (h) => new Date(T0 + h * H).toISOString();
const range = (min, max) => ({ min, max });

const MDMA = {
  name: "MDMA",
  common_names: [],
  psychoactive: ["Entactogen", "Stimulant", "Psychedelic (mild)"],
  chemical: [],
  interactions: [],
  roas: [
    {
      name: "oral", units: "mg", threshold: 30,
      light: range(40, 75), common: range(75, 125), strong: range(125, 175), heavy: 175,
      onset: "20–70 minutes", come_up: "30–60 minutes", peak: "2–3.5 hours", offset: "1–2 hours",
      after_effects: "2–24 hours", total: "3–6 hours", half_life: "7-10 hours",
    },
  ],
};
const ALCOHOL = {
  name: "Alcohol", common_names: [], psychoactive: [], chemical: [], interactions: [],
  roas: [
    {
      name: "Oral", units: "units", threshold: 1,
      light: range(1, 2), common: range(2, 4), strong: range(6, null), heavy: 5,
      onset: "15–30 minutes", come_up: null, peak: null, offset: null,
      after_effects: "6–48 hours", total: "1.5–3 hours", half_life: null,
    },
  ],
};
const NOTHING = { name: "4-HO-McPT", common_names: [], psychoactive: ["Psychedelic"], chemical: [], interactions: [], roas: [] };
const REF = { mdma: MDMA, alcohol: ALCOHOL, beer: ALCOHOL, "4-ho-mcpt": NOTHING };
const info = (n) => REF[n.trim().toLowerCase()] ?? null;

let id = 0;
const dose = (substance_name, amount, unit, h, route = "oral", extra = {}) => ({
  id: ++id, experience_id: 1, substance_id: null, substance_name, amount, unit, route, taken_at: iso(h), note: "", ...extra,
});

test("reference durations read as hours, whatever the unit", () => {
  assert.deepEqual(parseSpan("20–70 minutes"), [20 / 60, 70 / 60]);
  assert.deepEqual(parseSpan("2-3.5 hours"), [2, 3.5]);
  assert.deepEqual(parseSpan("3 hours"), [3, 3]);
  assert.deepEqual(parseSpan("10–60 seconds"), [10 / 3600, 60 / 3600]);
  assert.equal(parseSpan(""), null);
  assert.equal(parseSpan("varies"), null);
  assert.equal(parseSpan("2-4"), null, "no unit, no guess");
});

test("a route is matched by name and never swapped for another", () => {
  const iv = { ...MDMA.roas[0], name: "Intravenous" };
  const inf = { ...MDMA, roas: [MDMA.roas[0], iv] };
  assert.equal(routeFor(inf, "Oral").name, "oral");
  assert.equal(routeFor(inf, "IV").name, "Intravenous");
  assert.equal(routeFor(inf, "IM"), null, "IM is never drawn on IV's timings");
  assert.equal(routeFor(inf, "").name, "oral", "no route logged: the first listed");
  assert.equal(routeFor(inf, "smoked"), null);
});

test("IM finds the reference's intramuscular route however it's spelled", () => {
  // Ketamine's DoseWiki entry calls it "I.M."; others say "Intramuscular".
  const im = { ...MDMA.roas[0], name: "I.M." };
  const iv = { ...MDMA.roas[0], name: "Intravenous" };
  assert.equal(routeFor({ ...MDMA, roas: [MDMA.roas[0], iv, im] }, "IM").name, "I.M.");
  assert.equal(routeFor({ ...MDMA, roas: [{ ...im, name: "Intramuscular" }] }, "im").name, "Intramuscular");
  assert.equal(routeFor({ ...MDMA, roas: [im] }, "intramuscular").name, "I.M.");
  assert.equal(routeFor({ ...MDMA, roas: [MDMA.roas[0], im] }, "IV"), null, "IV is never read as IM");
});

test("a dose on the bottom of a tier is that tier", () => {
  const roa = MDMA.roas[0];
  assert.equal(tierOf(roa, 75), "common");
  assert.equal(tierOf(roa, 74.9), "light");
  assert.equal(tierOf(roa, 175), "heavy");
  assert.equal(tierOf(roa, 10), "threshold");
});

test("every dose of a substance adds into one line, and a top-up lifts it a tier", () => {
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 40, "mg", 2.25)], info);
  assert.equal(s.doses.length, 2);
  // Before the top-up is absorbed: just the first dose, between common and strong.
  const before = amountAt(s, T0 + 2.2 * H, T0 + 2.2 * H);
  assert.equal(before, 110);
  assert.ok(heightFor(s, before) > TIER_HEIGHT.common && heightFor(s, before) < TIER_HEIGHT.strong);
  // Both at their peak: 150 mg, the strong range.
  const both = amountAt(s, T0 + 3.75 * H, T0 + 3.75 * H);
  assert.equal(both, 150);
  assert.equal(tierOf(s.roa, both), "strong");
  // Nothing counts once every dose is past its slowest offset.
  assert.equal(amountAt(s, T0 + 12 * H, T0 + 12 * H), 0);
});

test("a dose not yet taken doesn't count", () => {
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 40, "mg", 2.25)], info);
  assert.equal(amountAt(s, T0 + 3.75 * H, T0 + 2 * H), 110);
});

test("micrograms and milligrams compare against the reference's unit", () => {
  const [s] = buildSeries([dose("MDMA", 0.11, "g", 0)], info);
  assert.equal(s.doses[0].amount, 110);
});

test("an amount that can't be compared leaves the line untiered, never guessed", () => {
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 1, "pill", 1)], info);
  assert.equal(s.tiers, null);
});

test("a dose in the reference's own non-mass unit gets a tier (1,4-butanediol in ml)", () => {
  const BDO = { name: "1,4-Butanediol", common_names: [], psychoactive: ["Depressant"], chemical: [], interactions: [],
    roas: [{ ...MDMA.roas[0], units: "ml", threshold: 0.5, light: range(0.5, 1), common: range(1, 1.5), strong: range(1.5, null), heavy: null }] };
  const [s] = buildSeries([dose("1,4-Butanediol", 1.2, "ml", 0)], () => BDO);
  assert.equal(s.doses[0].amount, 1.2);
  assert.ok(s.tiers);
  assert.equal(tierOf(s.roa, 1.2), "common");
  const [other] = buildSeries([dose("1,4-Butanediol", 1, "drop", 0)], () => BDO);
  assert.equal(other.tiers, null, "a different unit still isn't compared");
});

test("drinks of any name are one line, counted in drinks, never against DoseWiki's units", () => {
  const series = buildSeries([dose("Beer", 1, "drink", 0), dose("Alcohol", 2, "drink", 0.5)], info);
  assert.equal(series.length, 1);
  const [s] = series;
  assert.equal(s.kind, "drinks");
  assert.equal(s.tiers, null);
  assert.equal(s.name, "Alcohol");
});

test("drinks stack and clear at a steady rate", () => {
  assert.equal(DRINKS_PER_HOUR, 1);
  const [s] = buildSeries([dose("Alcohol", 3, "drink", 0)], info);
  // Absorbed over ~22 minutes while clearing: a little under 3 at the top.
  const top = drinksAt(s, T0 + 0.4 * H, T0 + 0.4 * H);
  assert.ok(top > 2.5 && top < 3, `top ${top}`);
  // An hour later, about one drink lower.
  const later = drinksAt(s, T0 + 1.4 * H, T0 + 1.4 * H);
  assert.ok(Math.abs(top - later - 1) < 0.05, `top ${top} later ${later}`);
  // Clear about three hours after the drink.
  const clear = drinksClearAt(s, T0 + 1 * H);
  assert.ok(Math.abs((clear - T0) / H - 3) < 0.05, `clear at ${(clear - T0) / H} h`);
  // A second round restarts the climb.
  const [two] = buildSeries([dose("Alcohol", 3, "drink", 0), dose("Alcohol", 2, "drink", 1)], info);
  assert.ok(drinksAt(two, T0 + 1.5 * H, T0 + 1.5 * H) > drinksAt(s, T0 + 1.5 * H, T0 + 1.5 * H) + 1.5);
});

test("how a redose behaves follows the substance's class", () => {
  assert.equal(redoseOf(MDMA, "MDMA"), "blunted");
  assert.equal(redoseOf(ALCOHOL, "Alcohol"), "additive");
  assert.equal(redoseOf(null, "GHB"), "additive");
  assert.equal(redoseOf(null, "1,4-B"), "additive");
  assert.equal(redoseOf({ ...NOTHING, psychoactive: ["Opioid", "Stimulant (low doses)"] }, "Kratom"), "additive");
  assert.equal(redoseOf({ ...NOTHING, psychoactive: ["Dissociative"] }, "Ketamine"), "additive");
  assert.equal(redoseOf({ ...NOTHING, psychoactive: ["Psychedelic"] }, "LSD"), "partial");
  const weed = { ...NOTHING, psychoactive: ["Cannabinoid", "Hallucinogen (mild)"] };
  assert.equal(redoseOf(weed, "Cannabis", { unit: "mg", route: "oral", form: "" }), "delayed");
  assert.equal(redoseOf(weed, "Cannabis", { unit: "hit", route: "smoked", form: "" }), "additive");
  assert.equal(redoseOf(null, "Mystery"), null);
});

test("phases name both ends when fast and slow timings disagree, and never count down", () => {
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0)], info);
  assert.equal(phaseOf(s, T0 + 0.1 * H).label, "Not felt yet");
  // 1.5 h in: fast timing is peaking, slow is still coming up.
  assert.equal(phaseOf(s, T0 + 1.5 * H).label, "Coming up or peaking");
  assert.match(phaseOf(s, T0 + 1.5 * H).detail, /^The peak usually arrives \d{1,2}:\d\d\s?[ap]\.?m\.?–\d{1,2}:\d\d\s?[ap]\.?m\.?\.$/i);
  assert.equal(phaseOf(s, T0 + 30 * H).label, "After-effects or likely past", "after-effects run to 24 h past the slowest offset");
  assert.equal(phaseOf(s, T0 + 40 * H).label, "Likely past");
});

test("a redose on a blunted substance says the line runs ahead of the feeling", () => {
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 40, "mg", 2.25)], info);
  assert.match(phaseOf(s, T0 + 3.5 * H).detail, /raises levels in your body more than it raises how it feels/);
});

test("a substance with no timings stays listed", () => {
  const [s] = buildSeries([dose("4-HO-McPT", 15, "mg", 0)], info);
  assert.equal(s.kind, "marker");
  assert.equal(phaseOf(s, T0 + 20 * H).label, "No duration data");
});

test("recent entries: live, or started or ended in the last two days, never notes", async () => {
  const { recentEntries } = await import("./arcs.ts");
  const now = T0;
  const e = (id, kind, startH, endH) => ({ id, kind, started_at: iso(startH), ended_at: endH == null ? null : iso(endH) });
  const list = [
    e(1, "session", -1, null), // live
    e(2, "session", -30, -20), // yesterday
    e(3, "session", -100, -60), // long gone
    e(4, "note", -1, -1), // a note
    e(5, "session", -60, -40), // started long ago, ended within two days
  ];
  assert.deepEqual(recentEntries(list, now).map((x) => x.id), [1, 2, 5]);
});

test("only felt effects count as active, not after-effects", async () => {
  const { isActive } = await import("./arcs.ts");
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0)], info);
  assert.equal(isActive(s, T0 - 0.1 * H), false, "not taken yet");
  assert.equal(isActive(s, T0 + 3 * H), true);
  // Slowest felt end: 70 min + 1 h + 3.5 h + 2 h = 7.67 h. After that it's only after-effects.
  assert.equal(isActive(s, T0 + 7.5 * H), true);
  assert.equal(isActive(s, T0 + 8 * H), false);
  const [drinks] = buildSeries([dose("Alcohol", 2, "drink", 0)], info);
  assert.equal(isActive(drinks, T0 + 1 * H), true);
  assert.equal(isActive(drinks, T0 + 3 * H), false, "processed by now, even though after-effects run on");
  const [marker] = buildSeries([dose("4-HO-McPT", 15, "mg", 0)], info);
  assert.equal(isActive(marker, T0 + 7 * H), true);
  assert.equal(isActive(marker, T0 + 9 * H), false, "no timings: the combination check's 8 hours");
});

test("yesterday's doses leave nothing active, and today's window centres on now", async () => {
  const { isActive, nowWindow } = await import("./arcs.ts");
  const now = T0 + 30 * H;
  const series = buildSeries(
    [dose("MDMA", 110, "mg", 0), dose("Alcohol", 1, "drink", 2), dose("MDMA", 40, "mg", 28.5)],
    info,
  );
  const active = series.filter((s) => isActive(s, now));
  assert.deepEqual(active.map((s) => s.name), ["MDMA"], "alcohol from yesterday isn't active");
  const [start, end] = nowWindow(active, now);
  // Starts just before the dose still counting (28.5 h), not yesterday's (0 h).
  assert.equal(start, T0 + 28.5 * H - 15 * 60_000);
  assert.ok(end > now && end <= T0 + 28.5 * H + 8.2 * H, `end ${(end - T0) / H} h`);
  assert.deepEqual(nowWindow([], now), [now - H, now + H]);
});

test("today's row counts only the doses still active, not yesterday's", async () => {
  const { amountsText, tierText } = await import("./arcs.ts");
  const now = T0 + 30 * H;
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 40, "mg", 28.5)], info);
  assert.equal(amountsText(s, now, true), "40 mg");
  assert.equal(tierText(s, now, true), "light range");
  assert.equal(amountsText(s, now), "110 + 40 mg", "a finished trip report still lists every dose");
  assert.doesNotMatch(phaseOf(s, now).detail, /second dose/);
});

test("heightFor curves smoothly through the tier anchors", () => {
  const s = { kind: "shape", tiers: [[0, 0], [20, 0.18], [50, 0.4], [100, 0.62], [150, 0.82], [300, 1]] };
  for (const [a, h] of s.tiers) assert.ok(Math.abs(heightFor(s, a) - h) < 1e-9);
  let prev = -1, prevSlope = null;
  for (let a = 0; a <= 400; a += 0.5) {
    const h = heightFor(s, a);
    assert.ok(h >= prev - 1e-9, `falls at ${a}`);
    const slope = h - prev;
    if (prevSlope !== null && a > 1) assert.ok(Math.abs(slope - prevSlope) < 1e-3, `kinks at ${a}`);
    prevSlope = slope;
    prev = h;
  }
});

test("a block's height counts only the doses still felt, not yesterday's", () => {
  // Kratom's reference gives only onset and a total, so it's drawn as a block.
  const KRATOM = {
    name: "Kratom", common_names: [], psychoactive: ["Opioid"], chemical: [], interactions: [],
    roas: [
      {
        name: "oral", units: "g", threshold: 0.5,
        light: range(0.5, 1.5), common: range(1.5, 3), strong: range(3, 6), heavy: 6,
        onset: "10–40 minutes", come_up: null, peak: null, offset: null,
        after_effects: "1–12 hours", total: "2–5 hours", half_life: null,
      },
    ],
  };
  const now = T0 + 24.5 * H;
  const [s] = buildSeries([dose("Kratom", 3, "g", 0), dose("Kratom", 3, "g", 24)], () => KRATOM);
  assert.equal(s.kind, "block");
  assert.equal(amountAt(s, now, now), 3, "yesterday's 3 g is long past");
  assert.equal(heightFor(s, amountAt(s, now, now)), TIER_HEIGHT.strong);
  assert.equal(tierOf(s.roa, 3), "strong");
});

// ---- a sitter report's arcs are only the person being sat for

test("a live report draws its own doses with whatever else is still active in you", async () => {
  const { arcDosesFor } = await import("./arcs.ts");
  const mush = { id: 2, substance_name: "Psilocybin Mushrooms" };
  const coffee = { id: 1, substance_name: "Caffeine" };
  assert.deepEqual(arcDosesFor({ doses: [mush] }, [coffee, mush]), [mush, coffee], "own report: one body, the same dose once");
  assert.deepEqual(arcDosesFor(null, [coffee]), [coffee], "no live report: what's active in you");
});

test("a sitter report never draws the sitter's own doses", async () => {
  const { arcDosesFor } = await import("./arcs.ts");
  const mush = { id: 2, substance_name: "Psilocybin Mushrooms" };
  const coffee = { id: 1, substance_name: "Caffeine" };
  assert.deepEqual(arcDosesFor({ doses: [mush], sitting: true }, [coffee]), [mush]);
});

// ---- cactus: only its mescaline estimate is a dose

test("a cactus dose is drawn by its mescaline estimate, on mescaline's ranges", () => {
  const stages = { onset: "60–180 minutes", come_up: "60 minutes", peak: "1.9–4 hours", offset: "3–6 hours", after_effects: "3–5 hours", total: "6–14 hours", half_life: null };
  const MESC = { name: "Mescaline", common_names: [], psychoactive: ["Psychedelic"], chemical: [], interactions: [],
    roas: [{ name: "oral", units: "mg", threshold: 100, light: range(100, 200), common: range(200, 400), strong: range(400, 700), heavy: 700, ...stages }] };
  const SP = { name: "San Pedro", common_names: ["San Pedro powder"], psychoactive: ["Psychedelic"], chemical: [], interactions: [],
    roas: [{ name: "oral", units: null, threshold: null, light: range(null, null), common: range(null, null), strong: range(null, null), heavy: null, ...stages }] };
  const ref = (n) => ({ mescaline: MESC, "san pedro": SP, "san pedro powder": SP })[n.trim().toLowerCase()] ?? null;

  const est = dose("San Pedro powder", 20, "g", 0, "oral", { estimate: 250, estimate_unit: "mg mescaline" });
  const [s] = buildSeries([est], ref);
  assert.equal(s.doses[0].amount, 250, "the estimate, not 20 g read as 20,000 mg");
  assert.ok(s.tiers, "it gets a height");
  assert.equal(tierOf(s.roa, 250), "common");
  assert.equal(s.unit, "mg mescaline");
  assert.equal(s.stages.total[1], 14, "San Pedro's own timings");
  assert.equal(amountsText(s), "20 g (about 250 mg mescaline)");

  // Without an estimate, dried cactus is read at a typical 1% (owner, 2026-12-01).
  const [plain] = buildSeries([dose("San Pedro powder", 1.5, "g", 0)], ref);
  assert.equal(plain.doses[0].amount, 15, "1.5 g at a typical 1%");
  assert.ok(plain.tiers, "it gets a height");
  assert.equal(amountsText(plain), "1.5 g (about 15 mg mescaline, at a typical 1%)");
  // Fresh cactus is mostly water: no potency is assumed, so no height.
  const [fresh] = buildSeries([dose("San Pedro", 300, "g", 0, "oral", { form: "fresh" })], ref);
  assert.equal(fresh.doses[0].amount, null);
  assert.equal(fresh.tiers, null);
});

// ---- logged, but not felt yet

test("a dose just logged is soon to be active until its fastest onset", async () => {
  const { isActive, soonDoses, soonPhase } = await import("./arcs.ts");
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0)], info);
  assert.equal(isActive(s, T0), false);
  assert.equal(soonDoses(s, T0).length, 1);
  assert.equal(soonPhase(s, T0).label, "Not felt yet");
  assert.match(soonPhase(s, T0).detail, /^Effects usually begin .+–.+\.$/);
  // Fastest onset is 20 minutes: from there it may be felt, so it's active.
  assert.equal(isActive(s, T0 + H / 3), true);
  assert.equal(soonPhase(s, T0 + H / 3), null);
});

test("a redose waits on its own while the first dose stays active", async () => {
  const { isActive, soonDoses, tierText } = await import("./arcs.ts");
  const now = T0 + 2 * H;
  const [s] = buildSeries([dose("MDMA", 110, "mg", 0), dose("MDMA", 40, "mg", 2)], info);
  assert.equal(isActive(s, now), true);
  assert.equal(amountsText(s, now, true), "110 mg");
  assert.equal(amountsText(s, now, "soon"), "40 mg");
  assert.equal(amountsText(s, now, "both"), "110 + 40 mg");
  assert.equal(tierText(s, now, "both"), "strong range combined");
  assert.equal(soonDoses(s, now).length, 1);
});

test("a dose logged for later says so, and no timings means active at once", async () => {
  const { isActive, soonDoses, soonPhase } = await import("./arcs.ts");
  const [later] = buildSeries([dose("MDMA", 110, "mg", 1)], info);
  assert.equal(soonPhase(later, T0).label, "Logged for later");
  const [marker] = buildSeries([dose("4-HO-McPT", 15, "mg", 0)], info);
  assert.equal(isActive(marker, T0), true);
  assert.equal(soonDoses(marker, T0).length, 0);
});

test("the first drink waits for its onset; one on top of others counts at once", async () => {
  const { isActive, soonDoses } = await import("./arcs.ts");
  const [s] = buildSeries([dose("Alcohol", 1, "drink", 0), dose("Alcohol", 1, "drink", 0.5)], info);
  assert.equal(isActive(s, T0), false);
  assert.equal(soonDoses(s, T0).filter((d) => d.at <= T0).length, 1);
  assert.equal(isActive(s, T0 + 0.5 * H), true);
  assert.equal(soonDoses(s, T0 + 0.5 * H).length, 0);
});
