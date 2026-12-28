// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: the Insights card's counts (insights.ts), on the viewer's clock.
import { test } from "node:test";
import assert from "node:assert/strict";
import { activeDays, classDays, dayOf, dosesOf, experienceDays, overlapRows, upAndDownDays } from "./insights.ts";

const NOW = new Date(2026, 11, 20, 12, 0).getTime();
/** `days` days before NOW, at `h`:00 local. */
const at = (days, h) => {
  const d = new Date(NOW);
  d.setDate(d.getDate() - days);
  d.setHours(h, 0, 0, 0);
  return d.getTime();
};
const dose = (t, families, kind = "", key = families[0]) => ({ t, key, families, kind });

test("a day runs from 4am, so 1am belongs to the evening before", () => {
  assert.equal(dayOf(new Date(2026, 11, 20, 1, 0).getTime()), "2026-12-19");
  assert.equal(dayOf(new Date(2026, 11, 20, 4, 0).getTime()), "2026-12-20");
});

test("classes are counted in days, and only a clear change is a change", () => {
  const doses = [];
  // A sedative on 20 of the last 28 days, three times a night: still 20 days.
  for (let d = 1; d <= 20; d++) for (const h of [21, 22, 23]) doses.push(dose(at(d, h), ["depressants"]));
  // 8 of the 28 days before.
  for (let d = 29; d <= 36; d++) doses.push(dose(at(d, 22), ["depressants"]));
  // A stimulant 4 days then 5 days: no change worth naming.
  for (let d = 1; d <= 4; d++) doses.push(dose(at(d, 9), ["stimulants"]));
  for (let d = 30; d <= 34; d++) doses.push(dose(at(d, 9), ["stimulants"]));
  // Opioids 10 days before, none lately: gone, and still listed.
  for (let d = 30; d <= 39; d++) doses.push(dose(at(d, 15), ["opioids"]));
  const rows = classDays(doses, NOW);
  assert.deepEqual(rows.map((r) => [r.family, r.lately, r.before, r.trend]), [
    ["depressants", 20, 8, "up"],
    ["stimulants", 4, 5, "same"],
    ["opioids", 0, 10, "down"],
  ]);
  assert.equal(activeDays(doses, NOW), 20);
});

test("a stimulant by day and a sedative, drink or opioid by night", () => {
  const doses = [
    // Day 1: both.
    dose(at(1, 9), ["stimulants"]), dose(at(1, 22), ["depressants"]),
    // Day 2: both, the downer after midnight (still day 2's evening).
    dose(at(2, 10), ["stimulants"]), dose(at(1, 2), ["alcohol"]),
    // Day 3: the stimulant in the evening doesn't count as daytime.
    dose(at(3, 19), ["stimulants"]), dose(at(3, 23), ["opioids"]),
    // Day 4: a stimulant only.
    dose(at(4, 9), ["stimulants"]),
    // Day 5: coffee and a drink is not the rhythm this is about.
    dose(at(5, 8), ["stimulants"], "routine", "caffeine"), dose(at(5, 21), ["alcohol"]),
  ];
  assert.equal(upAndDownDays(doses, NOW), 2);
});

test("experience days are psychedelics and the like, not routine doses", () => {
  const doses = [
    dose(at(1, 15), ["psychedelics"]),
    dose(at(1, 23), ["depressants"], "as_needed"),
    dose(at(2, 9), ["stimulants"], "routine"),
    // A psychedelic marked routine (a microdosing schedule) isn't an experience.
    dose(at(3, 9), ["psychedelics"], "routine"),
    dose(at(40, 15), ["psychedelics"]),
  ];
  assert.deepEqual(experienceDays(doses, NOW), { experience: 1, other: 2 });
});

test("overlaps group by pair, count days, and keep the most severe", () => {
  const iso = (t) => new Date(t).toISOString();
  const rows = overlapRows([
    { a: "1,4-Butanediol", b: "Alcohol", severity: "caution", message: "c", at: iso(at(5, 22)), experience_ids: [1, 2] },
    { a: "1,4-butanediol", b: "alcohol", severity: "danger", message: "d", at: iso(at(3, 22)), experience_ids: [3, 4] },
    { a: "1,4-Butanediol", b: "Alcohol", severity: "caution", message: "c", at: iso(at(3, 23)), experience_ids: [3, 5] },
    { a: "Kratom", b: "Zolpidem", severity: "caution", message: "k", at: iso(at(2, 23)), experience_ids: [6, 7] },
    { a: "Kratom", b: "Zolpidem", severity: "caution", message: "k", at: iso(at(40, 23)), experience_ids: [8, 9] },
  ], NOW);
  assert.deepEqual(rows.map((r) => [r.a, r.days, r.severity, r.message, r.experienceIds]), [
    ["1,4-Butanediol", 2, "danger", "d", [3, 5]],
    ["Kratom", 1, "caution", "k", [6, 7]],
  ]);
});

test("doses come out of the stats payload with their classes", () => {
  const data = {
    substances: [{
      key: "zolpidem", name: "Zolpidem", families: ["depressants"], kind: "as_needed",
      series: [{ unit: "mg", points: [{ taken_at: "2026-12-18T04:12:00Z" }, { taken_at: "not a time" }] }],
    }],
  };
  assert.deepEqual(dosesOf(data), [{ t: Date.parse("2026-12-18T04:12:00Z"), key: "zolpidem", families: ["depressants"], kind: "as_needed" }]);
});
