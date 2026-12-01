// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * Microdose programs on the viewer's calendar (owner's design, 2026-12-01;
 * ROADMAP "Microdose program"). The backend (microdose.rs) stores the plan and
 * the check-ins; this works out which day is which, what was kept to, and how
 * the person's own ratings compare, on the viewer's local dates, as Stats does.
 *
 * Imports nothing but types, so `npm test` runs it directly.
 */
import type { MdCheckin, MdDose, MdNewProgram, MdProgram, MdProgramView } from "./api";

export interface ScheduleChoice {
  value: string;
  label: string;
  /** How it goes, in a few words. */
  pattern: string;
}

/** The schedules a program can follow (`SCHEDULES` in microdose.rs). */
export const SCHEDULES: ScheduleChoice[] = [
  { value: "fadiman", label: "Fadiman", pattern: "One dose day, then two days off" },
  { value: "stamets", label: "Stamets", pattern: "Four dose days, then three off" },
  { value: "alternate", label: "Every other day", pattern: "A dose day, then a day off" },
  { value: "weekdays", label: "Set days", pattern: "The same days each week" },
  { value: "open", label: "As I go", pattern: "No set days; dose when you choose" },
];

export interface Item {
  key: string;
  label: string;
  /** What 1 and 5 mean. */
  low: string;
  high: string;
}

/** The quick daily ratings everyone gets (`DAILY_ITEMS` in microdose.rs),
 *  all with 5 as the better end so they read the same way. */
export const DAILY_ITEMS: Item[] = [
  { key: "mood", label: "Mood", low: "Low", high: "Good" },
  { key: "energy", label: "Energy", low: "Drained", high: "Lively" },
  { key: "focus", label: "Focus", low: "Scattered", high: "Clear" },
  { key: "calm", label: "Calm", low: "Tense", high: "Settled" },
  { key: "sleep", label: "Last night's sleep", low: "Badly", high: "Well" },
];

/** The person's own items, rated 1 to 5 the same way. */
export const ownItem = (key: string): Item => ({ key, label: key, low: "Not at all", high: "Very much" });

/**
 * The WHO-5 Well-Being Index (WHO Regional Office for Europe, 1998), free to
 * use. Its own wording and its own time frame (the last two weeks), which is
 * why it's asked every two weeks rather than every day. Topp et al. 2015,
 * Psychother. Psychosom. 84:167, reviews its validity.
 */
export const WHO5_ITEMS = [
  "I have felt cheerful and in good spirits",
  "I have felt calm and relaxed",
  "I have felt active and vigorous",
  "I woke up feeling fresh and rested",
  "My daily life has been filled with things that interest me",
];
/** Answers, 5 down to 0, as the index lists them. */
export const WHO5_ANSWERS = [
  { value: 5, label: "All of the time" },
  { value: 4, label: "Most of the time" },
  { value: 3, label: "More than half of the time" },
  { value: 2, label: "Less than half of the time" },
  { value: 1, label: "Some of the time" },
  { value: 0, label: "At no time" },
];
/** Days between WHO-5s: its own two-week time frame. */
export const WHO5_EVERY = 14;
/** At or under this percentage score, the index's guidance is that well-being
 *  is low and worth looking at more closely (Topp et al. 2015). */
export const WHO5_LOW = 50;

/** The WHO-5 as a percentage: the raw 0–25 sum times four. */
export function who5Score(answers: number[]): number {
  return answers.reduce((a, b) => a + b, 0) * 4;
}

// ---- dates, as local "YYYY-MM-DD" strings ----

const DAY = 86_400_000;
const utc = (d: string) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10));
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);

export function addDays(day: string, n: number): string {
  return iso(utc(day) + n * DAY);
}
/** Whole days from `a` to `b` (negative if `b` is earlier). */
export function daysBetween(a: string, b: string): number {
  return Math.round((utc(b) - utc(a)) / DAY);
}
/** Monday 1 to Sunday 7. */
export function isoWeekday(day: string): number {
  const d = new Date(utc(day)).getUTCDay();
  return d === 0 ? 7 : d;
}
/** A moment's date on the viewer's own calendar. */
export function localDay(at: string | number | Date): string {
  const d = new Date(at);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

// ---- the plan ----

type Plan = Pick<MdNewProgram, "schedule" | "weekdays" | "start_date" | "weeks" | "baseline_days" | "break_weeks"> & {
  ended_on?: string | null;
};

export interface Span {
  /** The first check-in day: the baseline's, or the first dose day. */
  from: string;
  start: string;
  /** The last day of the program: its last planned day, or the day it was stopped. */
  last: string;
  /** The last day of the break after it. */
  breakEnd: string;
}

export function spanOf(p: Plan): Span {
  const planned = addDays(p.start_date, p.weeks * 7 - 1);
  const last = p.ended_on && p.ended_on < planned ? p.ended_on : planned;
  return { from: addDays(p.start_date, -p.baseline_days), start: p.start_date, last, breakEnd: addDays(last, p.break_weeks * 7) };
}

export type Phase = "before" | "baseline" | "program" | "break" | "after";

export function phaseOf(p: Plan, day: string): Phase {
  const s = spanOf(p);
  if (day < s.from) return "before";
  if (day < s.start) return "baseline";
  if (day <= s.last) return "program";
  if (day <= s.breakEnd && p.break_weeks > 0) return "break";
  return "after";
}

/** Is `day` a planned dose day? Never outside the program, and never for "As I go". */
export function plannedDose(p: Plan, day: string): boolean {
  if (phaseOf(p, day) !== "program") return false;
  const i = daysBetween(p.start_date, day);
  switch (p.schedule) {
    case "fadiman":
      return i % 3 === 0;
    case "stamets":
      return i % 7 < 4;
    case "alternate":
      return i % 2 === 0;
    case "weekdays":
      return p.weekdays.includes(isoWeekday(day));
    default:
      return false;
  }
}

/** Planned dose days in the program, all of them. */
export function plannedDays(p: Plan): string[] {
  const s = spanOf(p);
  const out: string[] = [];
  for (let d = s.start; d <= s.last; d = addDays(d, 1)) if (plannedDose(p, d)) out.push(d);
  return out;
}

// ---- what happened ----

export interface DayRow {
  day: string;
  phase: Phase;
  planned: boolean;
  /** Doses of the program's substance logged that day. */
  doses: number;
  checkin: MdCheckin | null;
}

/** Every day from the first check-in day through `today` (or the end of the
 *  break, if that's sooner), with what was planned and what happened. */
export function daysOf(view: MdProgramView, today: string): DayRow[] {
  const p = view.program;
  const s = spanOf(p);
  const byDay = new Map<string, number>();
  for (const d of view.doses) {
    const k = localDay(d.taken_at);
    byDay.set(k, (byDay.get(k) ?? 0) + 1);
  }
  const checks = new Map(view.checkins.map((c) => [c.day, c]));
  const to = today < s.breakEnd ? today : s.breakEnd;
  const out: DayRow[] = [];
  for (let d = s.from; d <= to; d = addDays(d, 1)) {
    out.push({ day: d, phase: phaseOf(p, d), planned: plannedDose(p, d), doses: byDay.get(d) ?? 0, checkin: checks.get(d) ?? null });
  }
  return out;
}

export interface Adherence {
  /** Planned dose days so far (through today). */
  planned: number;
  /** Of those, days a dose was logged. */
  kept: number;
  /** Program days with a dose that wasn't planned (for "As I go", every dose day). */
  unplanned: number;
  /** Days with a dose during the break. */
  inBreak: number;
  /** Check-ins so far, of the days they could have been. */
  checkins: number;
  checkinDays: number;
}

export function adherence(rows: DayRow[]): Adherence {
  const a: Adherence = { planned: 0, kept: 0, unplanned: 0, inBreak: 0, checkins: 0, checkinDays: 0 };
  for (const r of rows) {
    if (r.planned) {
      a.planned++;
      if (r.doses) a.kept++;
    } else if (r.phase === "program" && r.doses) a.unplanned++;
    if (r.phase === "break" && r.doses) a.inBreak++;
    if (r.phase === "baseline" || r.phase === "program") {
      a.checkinDays++;
      if (r.checkin) a.checkins++;
    }
  }
  return a;
}

// ---- check-ins due ----

/** Should today ask for a check-in? Only in the baseline or the program, and
 *  only until it's been given. Nothing is owed: a skipped day is just a day. */
export function checkinDue(view: MdProgramView, today: string): boolean {
  const ph = phaseOf(view.program, today);
  return (ph === "baseline" || ph === "program") && !view.checkins.some((c) => c.day === today);
}

/** Is a WHO-5 due today? On the first check-in, then every two weeks (its own
 *  time frame), and on the program's last day if the last one was a week or
 *  more before. */
export function who5Due(view: MdProgramView, today: string): boolean {
  const ph = phaseOf(view.program, today);
  if (ph !== "baseline" && ph !== "program") return false;
  const done = view.checkins.filter((c) => c.who5 && c.day < today).map((c) => c.day).sort();
  if (view.checkins.some((c) => c.who5 && c.day === today)) return false;
  const lastDone = done[done.length - 1];
  if (!lastDone) return true;
  const since = daysBetween(lastDone, today);
  return since >= WHO5_EVERY || (today === spanOf(view.program).last && since >= 7);
}

// ---- how the ratings compare ----

export interface Mean {
  mean: number;
  n: number;
}
export interface ItemCompare {
  item: Item;
  baseline: Mean | null;
  dose: Mean | null;
  off: Mean | null;
}

/** Fewer days than this in a group, and its average isn't shown. */
export const MIN_DAYS = 3;

const meanOf = (xs: number[]): Mean | null =>
  xs.length >= MIN_DAYS ? { mean: Math.round((xs.reduce((a, b) => a + b, 0) / xs.length) * 10) / 10, n: xs.length } : null;

/**
 * Each item's average on baseline days, dose days (a dose was logged that day)
 * and off days (program days without one). By what was logged, not what was
 * planned: a planned day that was skipped is an off day.
 */
export function compare(rows: DayRow[], items: Item[]): ItemCompare[] {
  return items.map((item) => {
    const pick = (f: (r: DayRow) => boolean) =>
      rows.filter((r) => f(r) && r.checkin?.ratings[item.key] != null).map((r) => r.checkin!.ratings[item.key]);
    return {
      item,
      baseline: meanOf(pick((r) => r.phase === "baseline")),
      dose: meanOf(pick((r) => r.phase === "program" && r.doses > 0)),
      off: meanOf(pick((r) => r.phase === "program" && r.doses === 0)),
    };
  });
}

/** The WHO-5s so far, oldest first, as percentages. */
export function who5Series(checkins: MdCheckin[]): { day: string; score: number }[] {
  return checkins
    .filter((c) => c.who5 && c.who5.length === 5)
    .map((c) => ({ day: c.day, score: who5Score(c.who5!) }))
    .sort((a, b) => (a.day < b.day ? -1 : 1));
}

/** Every item a program's check-in asks: the daily ones, then the person's own. */
export const itemsOf = (p: Pick<MdProgram, "own_items">): Item[] => [...DAILY_ITEMS, ...p.own_items.map(ownItem)];

/** The program that's on now (baseline, program or break), if any: the latest. */
export function currentProgram(programs: MdProgram[], today: string): MdProgram | null {
  return programs.find((p) => ["baseline", "program", "break"].includes(phaseOf(p, today))) ?? null;
}

/** Where the program is today, in words: "Day 9 of 28 · a dose day". */
export function statusOf(p: Plan, today: string): string {
  const s = spanOf(p);
  const ph = phaseOf(p, today);
  const total = daysBetween(s.start, s.last) + 1;
  if (ph === "before") return `Starts ${s.from === s.start ? "" : "its check-ins "}in ${daysBetween(today, s.from)} ${daysBetween(today, s.from) === 1 ? "day" : "days"}`;
  if (ph === "baseline") {
    const left = daysBetween(today, s.start);
    return `Check-ins before the first dose · first dose in ${left} ${left === 1 ? "day" : "days"}`;
  }
  if (ph === "program") {
    const n = daysBetween(s.start, today) + 1;
    const kind = p.schedule === "open" ? "" : plannedDose(p, today) ? " · a dose day" : " · an off day";
    return `Day ${n} of ${total}${kind}`;
  }
  if (ph === "break") {
    const left = daysBetween(today, s.breakEnd) + 1;
    return `Break · ${left} ${left === 1 ? "day" : "days"} left`;
  }
  return "Finished";
}

/** Doses of the program's substance between two local days, inclusive. */
export const dosesBetween = (doses: MdDose[], from: string, to: string) =>
  doses.filter((d) => {
    const k = localDay(d.taken_at);
    return k >= from && k <= to;
  });
