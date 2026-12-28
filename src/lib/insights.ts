// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Insights (the card at the top of Stats): the last four weeks in a few plain
// lines. Read from doses, times and drug classes only, as the rest of Stats is;
// nothing written in an entry is read. Descriptive, like every Stats card: no
// scores, no good or bad colouring, never an alert.
//
// Unlike Trends, routine and as-needed doses count here. The point of the card
// is the everyday picture, and a sleeping pill most nights is part of it.
//
// A day runs from 4am to 4am, as Trends' time-of-day card counts it, so a dose
// at 1am belongs to the evening before.

import type { UsageStats } from "./api";
import { dayKey, splitP, ts } from "./stats.ts";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
/** The card's window, in days. Overlaps come from the server over the same. */
export const WINDOW = 28;
const DAY_STARTS = 4;

/** The 4am-to-4am day a time belongs to, as `YYYY-MM-DD`. */
export function dayOf(t: number): string {
  return dayKey(t - DAY_STARTS * HOUR);
}

/** Hours since the day began (4am is 0, 3am the next morning is 23). */
function hourOfDay(t: number): number {
  const d = new Date(t);
  return (d.getHours() + d.getMinutes() / 60 - DAY_STARTS + 24) % 24;
}

export type InsightDose = { t: number; key: string; families: string[]; kind: string };

/** Every dose in `data`, flattened, with its substance's classes and kind. */
export function dosesOf(data: Pick<UsageStats, "substances">): InsightDose[] {
  const out: InsightDose[] = [];
  for (const s of data.substances) {
    for (const u of s.series) {
      for (const p of u.points) {
        const t = ts(p.taken_at);
        if (t != null) out.push({ t, key: s.key, families: s.families ?? [], kind: s.kind ?? "" });
      }
    }
  }
  return out.sort((a, b) => a.t - b.t);
}

const inWindow = (t: number, now: number, from: number, to: number) => t > now - from * DAY && t <= now - to * DAY;

export type ClassTrend = "up" | "down" | "same";
export type ClassDays = { family: string; lately: number; before: number; trend: ClassTrend };

/**
 * Days with at least one dose of each drug class: the last `WINDOW` days
 * against the `WINDOW` before them, most days first. Counted in days, not
 * doses, so three redoses in a night are one day and a pill every night isn't
 * outweighed by them. A class has moved under the same rule as Trends'
 * drug-class card: the bigger period has at least 3, one has at least 1.5
 * times the other, and a split that uneven is unlikely by chance (under 0.1).
 */
export function classDays(doses: InsightDose[], now = Date.now()): ClassDays[] {
  const lately = new Map<string, Set<string>>();
  const before = new Map<string, Set<string>>();
  for (const d of doses) {
    const into = inWindow(d.t, now, WINDOW, 0) ? lately : inWindow(d.t, now, 2 * WINDOW, WINDOW) ? before : null;
    if (!into) continue;
    for (const f of d.families) {
      if (!into.has(f)) into.set(f, new Set());
      into.get(f)!.add(dayOf(d.t));
    }
  }
  const rows: ClassDays[] = [];
  for (const family of new Set([...lately.keys(), ...before.keys()])) {
    const a = lately.get(family)?.size ?? 0;
    const b = before.get(family)?.size ?? 0;
    const moved = Math.max(a, b) >= 3 && Math.max(a, b) >= 1.5 * Math.min(a, b) && splitP(a, b) < 0.1;
    rows.push({ family, lately: a, before: b, trend: !moved ? "same" : a > b ? "up" : "down" });
  }
  return rows.filter((r) => r.lately > 0 || r.trend === "down").sort((x, y) => y.lately - x.lately || y.before - x.before);
}

/** Distinct days in the last `WINDOW` with any dose at all. */
export function activeDays(doses: InsightDose[], now = Date.now()): number {
  return new Set(doses.filter((d) => inWindow(d.t, now, WINDOW, 0)).map((d) => dayOf(d.t))).size;
}

const EVENING = ["depressants", "alcohol", "opioids"];
/** Stimulants too ordinary to make a morning "up": coffee before work and a
 *  drink after it is most people's week. Still counted in the class rows. */
const EVERYDAY = ["caffeine", "coffee", "tea", "nicotine"];

/**
 * Days in the last `WINDOW` with a stimulant other than caffeine or nicotine
 * in the daytime (4am to 4pm) and a sedative, a drink or an opioid in the
 * evening (6pm to 4am). A rhythm worth seeing because each half can come to
 * lean on the other; it says nothing about why.
 */
export function upAndDownDays(doses: InsightDose[], now = Date.now()): number {
  const up = new Set<string>();
  const down = new Set<string>();
  for (const d of doses) {
    if (!inWindow(d.t, now, WINDOW, 0)) continue;
    const h = hourOfDay(d.t);
    if (h < 12 && d.families.includes("stimulants") && !EVERYDAY.includes(d.key.toLowerCase())) up.add(dayOf(d.t));
    if (h >= 14 && d.families.some((f) => EVENING.includes(f))) down.add(dayOf(d.t));
  }
  return [...up].filter((k) => down.has(k)).length;
}

/** The classes people usually reflect on (stats.rs `ASKS_FOR_WRITEUP`, less "other"). */
const REFLECTIVE = ["psychedelics", "entactogens", "dissociatives"];

/**
 * Of the days in the last `WINDOW` with any dose, how many held a
 * psychedelic, entactogen or dissociative taken as an experience, and how many
 * held only other things (sleep aids, stimulants, drinks, kratom...).
 */
export function experienceDays(doses: InsightDose[], now = Date.now()): { experience: number; other: number } {
  const any = new Set<string>();
  const exp = new Set<string>();
  for (const d of doses) {
    if (!inWindow(d.t, now, WINDOW, 0)) continue;
    any.add(dayOf(d.t));
    if (!d.kind && d.families.some((f) => REFLECTIVE.includes(f))) exp.add(dayOf(d.t));
  }
  return { experience: exp.size, other: any.size - exp.size };
}

export type OverlapRow = {
  a: string;
  b: string;
  severity: "danger" | "caution";
  message: string;
  /** Distinct days it happened on. */
  days: number;
  last: number;
  /** The entries of the most recent time. */
  experienceIds: number[];
};

/**
 * The server's overlaps (insights.rs) as one row per pair: on how many days,
 * the most recent, and the most severe grading. Most days first.
 */
export function overlapRows(overlaps: NonNullable<UsageStats["overlaps"]>, now = Date.now()): OverlapRow[] {
  const by = new Map<string, OverlapRow & { dayset: Set<string> }>();
  for (const o of overlaps) {
    const t = ts(o.at);
    if (t == null || !inWindow(t, now, WINDOW, 0)) continue;
    const id = `${o.a.toLowerCase()}|${o.b.toLowerCase()}`;
    const sev = o.severity === "danger" ? "danger" : "caution";
    let row = by.get(id);
    if (!row) {
      row = { a: o.a, b: o.b, severity: sev, message: o.message, days: 0, last: t, experienceIds: o.experience_ids, dayset: new Set() };
      by.set(id, row);
    }
    row.dayset.add(dayOf(t));
    if (sev === "danger" && row.severity !== "danger") {
      row.severity = "danger";
      row.message = o.message;
    }
    if (t >= row.last) {
      row.last = t;
      row.experienceIds = o.experience_ids;
    }
  }
  return [...by.values()]
    .map(({ dayset, ...r }) => ({ ...r, days: dayset.size }))
    .sort((x, y) => y.days - x.days || y.last - x.last);
}
