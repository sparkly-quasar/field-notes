// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: where doses fall against bedtime (stats.ts), on the viewer's clock.
import { test } from "node:test";
import assert from "node:assert/strict";
import { bedMinutes, closeToBed, fisherP, hourBeforeBed, microdoseCounts, minutesBeforeBed } from "./stats.ts";

const at = (h, m = 0) => new Date(2026, 8, 1, h, m).getTime();

test("a bedtime is a time of day, or nothing to count against", () => {
  assert.equal(bedMinutes("23:30"), 23 * 60 + 30);
  assert.equal(bedMinutes("0:15"), 15);
  assert.equal(bedMinutes("varies"), null);
  assert.equal(bedMinutes("skip"), null);
  assert.equal(bedMinutes(null), null);
});

test("doses are counted within a half-life before bed, across midnight", () => {
  const bed = bedMinutes("23:00");
  assert.equal(minutesBeforeBed(at(18), bed), 300);
  // Caffeine, half-life ~5 hours: 18:30 and 22:00 count, 9:00 doesn't.
  assert.equal(closeToBed([at(9), at(18, 30), at(22)], bed, 5), 2);
  // A 1am bedtime: 17:00 is 8 hours before it.
  assert.equal(closeToBed([at(17), at(16, 45)], bedMinutes("01:00"), 8.5), 2);
  assert.equal(closeToBed([at(16)], bedMinutes("01:00"), 8.5), 0);
  // Exactly one half-life before bed counts: half of it is still there.
  assert.equal(closeToBed([at(14)], bed, 9), 1);
});

test("the hours shaded are the ones leading up to bed", () => {
  const bed = bedMinutes("23:00");
  const shaded = [...Array(24).keys()].filter((h) => hourBeforeBed(h, bed, 5));
  assert.deepEqual(shaded, [18, 19, 20, 21, 22]);
  assert.deepEqual([...Array(24).keys()].filter((h) => hourBeforeBed(h, bedMinutes("01:00"), 3)), [0, 22, 23]);
});

test("a morning asks about the night before, and bedtime can fall after midnight", async () => {
  const { lastNight, bedOf } = await import("./stats.ts");
  assert.equal(lastNight(new Date(2026, 9, 6, 8, 0).getTime()), "2026-10-05");
  assert.equal(bedOf("2026-10-05", 23 * 60), new Date(2026, 9, 5, 23, 0).getTime());
  assert.equal(bedOf("2026-10-05", 60), new Date(2026, 9, 6, 1, 0).getTime(), "a 1am bedtime is the next morning");
});

test("sleep after a dose near bedtime, against other nights", async () => {
  const { sleepCompare } = await import("./stats.ts");
  const bed = 23 * 60;
  const nights = [
    { night: "2026-10-01", rating: 2 },
    { night: "2026-10-02", rating: 4 },
    { night: "2026-10-03", rating: 2 },
    { night: "2026-10-04", rating: 5 },
  ];
  // Caffeine (5 hours) at 8pm on the 1st and 3rd; at 9am on the 4th, long gone by bed.
  const doses = [
    { t: new Date(2026, 9, 1, 20, 0).getTime(), hours: 5 },
    { t: new Date(2026, 9, 3, 20, 0).getTime(), hours: 5 },
    { t: new Date(2026, 9, 4, 9, 0).getTime(), hours: 5 },
  ];
  assert.deepEqual(sleepCompare(nights, doses, bed), {
    near: { nights: 2, average: 2 },
    other: { nights: 2, average: 4.5 },
  });
});

test("Fisher's exact test: a change seen in a handful of entries isn't a pattern", () => {
  const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-4, `${a} vs ${b}`);
  // 2 of 30 lately against 1 of 3 before: easily chance.
  near(fisherP(2, 30, 1, 3), 0.25587);
  // Textbook tea-tasting: 3 of 4 against 1 of 4.
  near(fisherP(3, 4, 1, 4), 0.48571);
  // A real shift: 1 of 20 against 12 of 20.
  assert.ok(fisherP(1, 20, 12, 20) < 0.001);
  // Nothing to compare, or no difference at all.
  assert.equal(fisherP(0, 5, 0, 5), 1);
  assert.equal(fisherP(0, 0, 2, 3), 1);
  near(fisherP(5, 10, 5, 10), 1);
  // Hundreds of entries (a year of quick logs) don't overflow.
  assert.ok(fisherP(30, 400, 80, 400) < 1e-5);
});

test("microdoses are counted over the last 30 days, 90 days and year", () => {
  const now = new Date(2026, 11, 1, 12).getTime();
  const ago = (d) => new Date(now - d * 86_400_000).toISOString();
  const p = (experience_id, d, tier) => ({ experience_id, taken_at: ago(d), tier });
  const subs = [
    { key: "lsd", series: [{ points: [p(1, 5, "micro"), p(2, 60, "micro"), p(3, 200, "micro"), p(4, 10, "common"), p(5, 400, "micro")] }] },
    // Experience 1 also had mushrooms at a full dose: in "all", it isn't only microdoses.
    { key: "psilocybin mushrooms", series: [{ points: [p(1, 5, "common"), p(6, 20, "micro")] }] },
    { key: "caffeine", kind: "routine", series: [{ points: [p(7, 1, null)] }] },
  ];
  const n = (keys) => microdoseCounts(subs, keys, now).map((c) => c.count);
  assert.deepEqual(n(new Set(["lsd"])), [1, 2, 3], "LSD: day 5; days 5 and 60; and day 200, not day 400");
  assert.deepEqual(n(new Set(["psilocybin mushrooms"])), [1, 1, 1]);
  assert.deepEqual(n(null), [1, 2, 3], "experience 1 had a full dose too; caffeine is routine");
});

test("sleepBySubstance: per-substance night-of comparison, ranked by gap", async () => {
  const { sleepBySubstance } = await import("./stats.ts");
  const bed = 23 * 60; // 11pm
  const nights = [
    { night: "2026-10-01", rating: 2 },
    { night: "2026-10-02", rating: 5 },
    { night: "2026-10-03", rating: 2 },
    { night: "2026-10-04", rating: 5 },
    { night: "2026-10-05", rating: 2 },
    { night: "2026-10-06", rating: 5 },
  ];
  // Stimulant taken (any time of day) on the three rating-2 nights, not the 5s.
  // A 2pm dose still counts for that night though it's cleared by bed.
  const stim = [
    new Date(2026, 9, 1, 14, 0).getTime(),
    new Date(2026, 9, 3, 14, 0).getTime(),
    new Date(2026, 9, 5, 14, 0).getTime(),
  ];
  // A sleep aid taken on the three rating-5 nights.
  const aid = [
    new Date(2026, 9, 2, 22, 30).getTime(),
    new Date(2026, 9, 4, 22, 30).getTime(),
    new Date(2026, 9, 6, 22, 30).getTime(),
  ];
  const r = sleepBySubstance(nights, [{ key: "stim", times: stim }, { key: "aid", times: aid }], bed);
  const byKey = Object.fromEntries(r.map((x) => [x.key, x]));
  assert.equal(byKey.stim.withAvg, 2);
  assert.equal(byKey.stim.withoutAvg, 5);
  assert.equal(byKey.stim.withNights, 3);
  assert.equal(byKey.stim.delta, -3, "stimulant: worse on nights taken");
  assert.equal(byKey.aid.delta, 3, "sleep aid: better on nights taken");
  // Worse sleep sorts first at an equal-size gap.
  assert.equal(r[0].key, "stim");
});

test("sleepBySubstance: hidden until 3 nights each way", async () => {
  const { sleepBySubstance } = await import("./stats.ts");
  const bed = 23 * 60;
  const nights = [
    { night: "2026-10-01", rating: 3 },
    { night: "2026-10-02", rating: 4 },
    { night: "2026-10-03", rating: 3 },
    { night: "2026-10-04", rating: 4 },
  ];
  // Taken only twice: too few to show.
  const times = [new Date(2026, 9, 1, 20, 0).getTime(), new Date(2026, 9, 2, 20, 0).getTime()];
  assert.deepEqual(sleepBySubstance(nights, [{ key: "x", times }], bed), []);
});

test("doses group by strain, most experiences first, not said last", async () => {
  const { byStrain } = await import("./stats.ts");
  const p = (exp, at, amount, strain, unit = "g") => ({ experience_id: exp, taken_at: at, amount, unit, strain });
  const points = [
    p(1, "2026-09-01T20:00:00Z", 2, "golden teacher"),
    p(2, "2026-09-08T20:00:00Z", 3, "Golden Teacher"),
    p(2, "2026-09-08T21:00:00Z", 1, "Natalensis"),
    p(3, "2026-09-15T20:00:00Z", 1.5, "Golden Teacher"),
    p(4, "2026-09-20T20:00:00Z", 10, "Golden Teacher", "mg psilocybin"),
    p(5, "2026-09-22T20:00:00Z", 2, ""),
    p(6, "2026-09-23T20:00:00Z", null, "Psilocybe natalensis"),
  ];
  const ratings = new Map([[1, 4], [2, 2], [3, null], [5, 5]]);
  const rows = byStrain(points, "g", ratings);
  // A known strain shows its usual spelling however it was typed.
  assert.deepEqual(rows.map((r) => r.strain), ["Golden Teacher", "Natalensis", null]);
  assert.deepEqual(rows.map((r) => r.aka), ["", "probably P. ochraceocentrata", ""]);
  const [gt, nat, none] = rows;
  assert.equal(gt.experiences, 4);
  assert.equal(gt.doses, 4);
  assert.equal(gt.amount, 2, "median of 2, 3, 1.5 g; the mg of psilocybin isn't mixed in");
  assert.equal(gt.amounts, 3);
  assert.equal(gt.rating, 3, "experiences 1 and 2 rated, 3 and 4 not");
  assert.equal(gt.rated, 2);
  assert.equal(gt.last, Date.parse("2026-09-20T20:00:00Z"));
  assert.equal(nat.experiences, 2);
  assert.equal(nat.amount, 1);
  assert.equal(nat.rating, 2, "experience 2 had both strains: it counts toward each");
  assert.equal(none.doses, 1);
  // An unknown strain shows the spelling written most, then most recently.
  const own = byStrain([p(1, "2026-09-01T20:00:00Z", 1, "ghost"), p(2, "2026-09-02T20:00:00Z", 1, "Ghost"), p(3, "2026-09-03T20:00:00Z", 1, "Ghost"), p(4, "2026-09-04T20:00:00Z", 1, "GHOST")], "g", ratings);
  assert.deepEqual(own.map((r) => [r.strain, r.experiences]), [["Ghost", 4]]);
  // Another name for a measured strain is the same strain, shown as written most.
  const natal = byStrain([p(1, "2026-09-01T20:00:00Z", 0.1, "NSS"), p(2, "2026-09-02T20:00:00Z", 0.1, "NSS"), p(3, "2026-09-03T20:00:00Z", 0.1, "natalensis"), p(4, "2026-09-04T20:00:00Z", 0.1, "P. ochraceocentrata")], "g", ratings);
  assert.deepEqual(natal.map((r) => [r.strain, r.experiences, r.aka]), [["NSS", 4, "probably P. ochraceocentrata"]]);
  const oc = byStrain([p(1, "2026-09-01T20:00:00Z", 0.1, "natalensis"), p(2, "2026-09-02T20:00:00Z", 0.1, "ochraceocentrata")], "g", ratings);
  assert.deepEqual(oc.map((r) => [r.strain, r.aka]), [["Psilocybe ochraceocentrata", ""]], "a tie goes to the newest; its own name needs no note");
  const pe = byStrain([p(1, "2026-09-01T20:00:00Z", 1, "PE"), p(2, "2026-09-02T20:00:00Z", 1, "penis envy")], "g", ratings);
  assert.deepEqual(pe.map((r) => [r.strain, r.experiences]), [["Penis Envy", 2]]);
  // Nothing says a strain: no breakdown at all.
  assert.deepEqual(byStrain([p(1, "2026-09-01T20:00:00Z", 2, "")], "g", ratings), []);
  assert.deepEqual(byStrain([{ experience_id: 1, taken_at: "x", amount: 1, unit: "g" }], "g", ratings), []);
});
