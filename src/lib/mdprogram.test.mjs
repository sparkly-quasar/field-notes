// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: microdose programs on the calendar (mdprogram.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  addDays, adherence, checkinDue, compare, currentProgram, daysOf, DAILY_ITEMS, isoWeekday, itemsOf, phaseOf,
  plannedDays, plannedDose, spanOf, statusOf, who5Due, who5Score, who5Series,
} from "./mdprogram.ts";

const plan = (over = {}) => ({
  id: 1, substance: "Psilocybin Mushrooms", amount: 0.15, unit: "g", schedule: "fadiman", weekdays: [],
  start_date: "2026-12-07", weeks: 4, baseline_days: 7, break_weeks: 2, intention: "", own_items: [],
  reflection: "", ended_on: null, created_at: "", ...over,
});
// Noon local time, so the day doesn't move with the test machine's time zone.
const dose = (day) => ({ dose_id: 1, experience_id: 1, taken_at: new Date(`${day}T12:00:00`).toISOString(), amount: 0.15, unit: "g", detail: {} });
const check = (day, ratings, who5 = null) => ({ day, ratings, who5, note: "" });

test("dates move by whole days across month ends", () => {
  assert.equal(addDays("2026-12-30", 3), "2027-01-02");
  assert.equal(isoWeekday("2026-12-07"), 1, "a Monday");
  assert.equal(isoWeekday("2026-12-13"), 7, "a Sunday");
});

test("a program's span: baseline, program, break", () => {
  const s = spanOf(plan());
  assert.deepEqual(s, { from: "2026-11-30", start: "2026-12-07", last: "2027-01-03", breakEnd: "2027-01-17" });
  assert.equal(phaseOf(plan(), "2026-11-29"), "before");
  assert.equal(phaseOf(plan(), "2026-12-01"), "baseline");
  assert.equal(phaseOf(plan(), "2027-01-03"), "program");
  assert.equal(phaseOf(plan(), "2027-01-10"), "break");
  assert.equal(phaseOf(plan(), "2027-01-18"), "after");
  // Stopped early: the break starts the day after.
  assert.equal(phaseOf(plan({ ended_on: "2026-12-20" }), "2026-12-21"), "break");
  assert.equal(phaseOf(plan({ break_weeks: 0 }), "2027-01-04"), "after");
});

test("each schedule plans its own days", () => {
  const first = (over) => plannedDays(plan(over)).slice(0, 6);
  assert.deepEqual(first({}), ["2026-12-07", "2026-12-10", "2026-12-13", "2026-12-16", "2026-12-19", "2026-12-22"], "Fadiman: every third day");
  assert.deepEqual(first({ schedule: "stamets" }), ["2026-12-07", "2026-12-08", "2026-12-09", "2026-12-10", "2026-12-14", "2026-12-15"], "Stamets: four on, three off");
  assert.deepEqual(first({ schedule: "alternate" }).slice(0, 3), ["2026-12-07", "2026-12-09", "2026-12-11"]);
  assert.deepEqual(first({ schedule: "weekdays", weekdays: [1, 4] }).slice(0, 3), ["2026-12-07", "2026-12-10", "2026-12-14"], "Mondays and Thursdays");
  assert.deepEqual(plannedDays(plan({ schedule: "open" })), [], "as I go plans nothing");
  assert.equal(plannedDays(plan()).length, 10, "28 days of Fadiman");
  assert.equal(plannedDose(plan(), "2026-12-01"), false, "never in the baseline");
});

test("what was kept to, by what was logged", () => {
  const v = {
    program: plan(),
    doses: [dose("2026-12-07"), dose("2026-12-11"), dose("2026-12-13"), dose("2027-01-08")],
    checkins: [check("2026-12-01", { mood: 3 }), check("2026-12-07", { mood: 4 })],
  };
  const a = adherence(daysOf(v, "2027-01-17"));
  assert.equal(a.planned, 10);
  assert.equal(a.kept, 2, "the 7th and the 13th");
  assert.equal(a.unplanned, 1, "the 11th was an off day");
  assert.equal(a.inBreak, 1);
  assert.equal(a.checkinDays, 35, "7 baseline days and 28 program days");
  assert.equal(a.checkins, 2);
  // So far, partway through.
  assert.equal(adherence(daysOf(v, "2026-12-10")).planned, 2);
});

test("dose days, off days and baseline days compare once there are three of each", () => {
  const checkins = [
    ...["2026-11-30", "2026-12-01", "2026-12-02"].map((d) => check(d, { mood: 2, calm: 3 })),
    ...["2026-12-07", "2026-12-10", "2026-12-13"].map((d) => check(d, { mood: 4 })),
    ...["2026-12-08", "2026-12-09", "2026-12-11"].map((d) => check(d, { mood: 3 })),
  ];
  const v = { program: plan(), doses: ["2026-12-07", "2026-12-10", "2026-12-13"].map(dose), checkins };
  const [mood, , , calm] = compare(daysOf(v, "2026-12-20"), DAILY_ITEMS);
  assert.deepEqual(mood.baseline, { mean: 2, n: 3 });
  assert.deepEqual(mood.dose, { mean: 4, n: 3 });
  assert.deepEqual(mood.off, { mean: 3, n: 3 });
  assert.deepEqual(calm.baseline, { mean: 3, n: 3 });
  assert.equal(calm.dose, null, "too few days to say");
});

test("check-ins are asked in the baseline and the program, once a day", () => {
  const v = { program: plan(), doses: [], checkins: [check("2026-12-08", { mood: 3 })] };
  assert.equal(checkinDue(v, "2026-11-29"), false);
  assert.equal(checkinDue(v, "2026-12-01"), true);
  assert.equal(checkinDue(v, "2026-12-08"), false, "already given");
  assert.equal(checkinDue(v, "2027-01-05"), false, "not in the break");
});

test("the WHO-5 comes first, then every two weeks, and on the last day", () => {
  const p = plan();
  const at = (days) => ({ program: p, doses: [], checkins: days.map((d) => check(d, { mood: 3 }, [3, 3, 3, 3, 3])) });
  assert.equal(who5Due(at([]), "2026-11-30"), true, "the first check-in");
  assert.equal(who5Due(at(["2026-11-30"]), "2026-12-10"), false);
  assert.equal(who5Due(at(["2026-11-30"]), "2026-12-14"), true, "two weeks on");
  assert.equal(who5Due(at(["2026-11-30", "2026-12-14", "2026-12-28"]), "2027-01-03"), false, "six days before the end is recent enough");
  assert.equal(who5Due(at(["2026-11-30", "2026-12-14", "2026-12-26"]), "2027-01-03"), true, "the last day, a week after the last");
  assert.equal(who5Score([5, 5, 5, 5, 5]), 100);
  assert.deepEqual(who5Series(at(["2026-12-14", "2026-11-30"]).checkins).map((w) => w.day), ["2026-11-30", "2026-12-14"]);
});

test("the program in force, and where it is", () => {
  const ended = plan({ id: 2, start_date: "2026-06-01" });
  assert.equal(currentProgram([plan(), ended], "2026-12-15")?.id, 1);
  assert.equal(currentProgram([ended], "2026-12-15"), null);
  assert.equal(statusOf(plan(), "2026-12-07"), "Day 1 of 28 · a dose day");
  assert.equal(statusOf(plan(), "2026-12-08"), "Day 2 of 28 · an off day");
  assert.equal(statusOf(plan(), "2026-12-05"), "Check-ins before the first dose · first dose in 2 days");
  assert.equal(statusOf(plan({ schedule: "open" }), "2026-12-08"), "Day 2 of 28");
  assert.equal(statusOf(plan(), "2027-01-17"), "Break · 1 day left");
  assert.deepEqual(itemsOf({ own_items: ["Patience"] }).map((i) => i.key).slice(-2), ["sleep", "Patience"]);
});
