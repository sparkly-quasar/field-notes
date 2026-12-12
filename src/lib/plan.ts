// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Plans (src-tauri/src/plans.rs): the arithmetic behind the Plan screen, kept
// out of the component so `npm test` can reach it.
//
// The rule this file keeps: **inform, don't prescribe.** It describes the
// reference's ranges and says where an amount the person chose falls. Nothing
// here proposes an amount, a tier to aim for or a time to redose.

import type { Dose, PlannedDose, Plan, PlanIn, PwInfo, PwRange, PwRoa, TimedDose } from "./api";
import { comparable, tierOf, type Tier } from "./arcs.ts";
import { CACTUS_RANGES_FROM, isCactus, isMushroom, isTruffle, measure, potencyOf, psilocybinTier } from "./dosedetail.ts";

const MIN = 60_000;
const HOUR = 60 * MIN;

/** How far before the start a dose may be planned, and how far after
 *  (`OFFSET_MIN`/`OFFSET_MAX` in plans.rs). */
export const OFFSET_MIN = -60;
export const OFFSET_MAX = 24 * 60;

/** The times a planned dose can be put at, in minutes from the start: every 15
 *  minutes from an hour before to 12 hours after, then hourly to a day. */
export const OFFSETS: number[] = [
  ...Array.from({ length: (12 * 60 - OFFSET_MIN) / 15 + 1 }, (_, i) => OFFSET_MIN + i * 15),
  ...Array.from({ length: 12 }, (_, i) => 13 * 60 + i * 60),
];

/** How long before a plan's start a logged dose still counts in its check. The
 *  checker then drops any pair that never overlapped. */
export const RECENT_HOURS = 48;

/** A new plan's start: the next whole hour. Only a default to change. */
export function nextHour(now = Date.now()): number {
  const d = new Date(now);
  d.setMinutes(0, 0, 0);
  return d.getTime() + HOUR;
}

/** "At the start", "T+1:30", "T−0:30". */
export function offsetText(min: number): string {
  if (min === 0) return "At the start";
  const a = Math.abs(min);
  return `T${min < 0 ? "−" : "+"}${Math.floor(a / 60)}:${String(a % 60).padStart(2, "0")}`;
}

/** When a planned dose is meant to happen, in ms. */
export function plannedAt(plan: Pick<Plan, "starts_at">, d: Pick<PlannedDose, "offset_min">): number {
  return Date.parse(plan.starts_at) + d.offset_min * MIN;
}

/** An empty plan starting at `start`. No dose rows: what goes in is the person's. */
export function blankPlan(start = nextHour()): PlanIn {
  return { title: "", starts_at: new Date(start).toISOString(), intention: "", setting: "", company: "", limits: "", doses: [] };
}

/** A fresh row for a substance: everything but the name left for the person. */
export function blankDose(substance = "", offset = 0): PlannedDose {
  return { substance_name: substance, amount: null, unit: "", route: "", offset_min: offset, note: "" };
}

/** The planned doses as journal-shaped doses, so the arcs chart can draw them.
 *  Negative ids: they are never saved as doses. */
export function arcDoses(plan: Pick<Plan, "starts_at" | "doses">): Dose[] {
  return plan.doses
    .filter((d) => d.substance_name.trim())
    .map((d, i) => ({
      id: -1 - i,
      experience_id: 0,
      substance_id: null,
      substance_name: d.substance_name.trim(),
      amount: d.amount,
      unit: d.unit,
      route: d.route,
      taken_at: new Date(plannedAt(plan, d)).toISOString(),
      note: d.note,
    }));
}

/**
 * What goes into the combination check for a plan: every planned dose at its
 * planned time, and every dose logged in the journal in the `RECENT_HOURS`
 * before the start (up to the last planned dose). The checker drops pairs that
 * never overlapped, so last week's coffee doesn't flag; last night's drinks
 * might. Returns the recent names that were counted, so the screen can say so.
 */
export function checkInput(
  plan: Pick<Plan, "starts_at" | "doses">,
  recent: Dose[],
): { names: string[]; doses: TimedDose[]; counted: string[] } {
  const planned = plan.doses.filter((d) => d.substance_name.trim());
  const start = Date.parse(plan.starts_at);
  const last = planned.length ? Math.max(...planned.map((d) => plannedAt(plan, d))) : start;
  const doses: TimedDose[] = planned.map((d) => ({
    substance_name: d.substance_name.trim(),
    route: d.route,
    at_min: plannedAt(plan, d) / MIN,
    amount: d.amount,
    unit: d.unit,
  }));
  const counted: string[] = [];
  if (planned.length && Number.isFinite(start)) {
    for (const r of recent) {
      const at = Date.parse(r.taken_at);
      if (!Number.isFinite(at) || at < start - RECENT_HOURS * HOUR || at > last) continue;
      doses.push({
        substance_name: r.substance_name,
        route: r.route,
        at_min: at / MIN,
        amount: r.amount,
        unit: r.unit,
        form: r.form,
        per_unit: r.per_unit,
        per_unit_unit: r.per_unit_unit,
      });
      if (!counted.includes(r.substance_name)) counted.push(r.substance_name);
    }
  }
  const names = [...new Set(doses.map((d) => d.substance_name.trim()).filter(Boolean))];
  return { names, doses, counted };
}

/** The name to look a substance's ranges up under: cactus reads Mescaline's. */
export function rangesFrom(name: string): string {
  return isCactus(name) ? CACTUS_RANGES_FROM : name.trim();
}

const num = (n: number) => (Number.isInteger(n) ? String(n) : String(+n.toFixed(3)));

/** "10–20", "10+", "up to 20", or "—" when the reference gives nothing. */
export function rangeText(r: PwRange): string {
  if (r.min != null && r.max != null) return `${num(r.min)}–${num(r.max)}`;
  if (r.min != null) return `${num(r.min)}+`;
  if (r.max != null) return `up to ${num(r.max)}`;
  return "—";
}

export function heavyText(roa: PwRoa): string {
  if (roa.heavy == null) return "—";
  return roa.heavy_max != null ? `${num(roa.heavy)}–${num(roa.heavy_max)}` : `${num(roa.heavy)}+`;
}

/** Whether a route gives any dose figure at all. */
export function hasRanges(roa: PwRoa | null): boolean {
  return !!roa && [roa.threshold, roa.light.min, roa.light.max, roa.common.min, roa.common.max, roa.strong.min, roa.strong.max, roa.heavy].some((v) => v != null);
}

/** The reference's routes for a substance, as the plan's route choices. */
export function routesOf(info: PwInfo | null): string[] {
  return info ? info.roas.map((r) => r.name) : [];
}

/** The reference route a planned dose means: the one it names, else the first. */
export function roaFor(info: PwInfo | null, route: string): PwRoa | null {
  if (!info || !info.roas.length) return null;
  const r = route.trim().toLowerCase();
  return info.roas.find((x) => x.name.toLowerCase() === r) ?? (r ? null : info.roas[0]);
}

export type AmountRead =
  /** Where it falls, as a sentence. `level` is for colour only. */
  | { kind: "tier"; tier: Tier | "below"; text: string; level: "muted" | "ok" | "care" }
  /** It can't be compared, and why, so the person isn't left guessing. */
  | { kind: "none"; text: string };

const TIER_WORDS: Record<Tier, string> = {
  threshold: "a threshold dose",
  light: "a light dose",
  common: "a common dose",
  strong: "a strong dose",
  heavy: "a heavy dose",
};

/**
 * Where a planned amount falls against the reference's ranges, worded as a
 * description of the person's choice ("A strong dose by the reference."),
 * never as advice. `null` when there's no amount yet.
 */
export function readAmount(d: PlannedDose, roa: PwRoa | null): AmountRead | null {
  if (d.amount == null || !Number.isFinite(d.amount)) return null;
  // Plant material read at a typical potency (cactus, truffles): say what it
  // works out to, since that, not the weight, is what's compared.
  const m = measure(d.substance_name, d.amount, d.unit);
  const about = m?.assumed ? `About ${+m.amount.toFixed(1)} mg ${m.compound} at a typical ${m.assumed.typical}%` : "";
  // Truffles have no reference entry: mg of psilocybin go on Field Notes' own
  // psilocybin scale, as in Stats.
  if (m?.compound === "psilocybin") {
    const label = psilocybinTier(m.amount);
    return {
      kind: "tier",
      tier: label === "high" || label === "very high" ? "strong" : "light",
      text: `${about}: ${label === "microdose" ? "a microdose" : `${label}`} on Field Notes' psilocybin scale.`,
      level: label === "high" || label === "very high" ? "care" : "ok",
    };
  }
  if (!roa || !hasRanges(roa)) return { kind: "none", text: "The reference has no ranges to compare this with." };
  const asDose: Dose = {
    id: 0,
    experience_id: 0,
    substance_id: null,
    substance_name: d.substance_name,
    amount: d.amount,
    unit: d.unit,
    route: d.route,
    taken_at: "",
    note: "",
  };
  const v = comparable(asDose, roa);
  if (v == null) {
    return {
      kind: "none",
      text: roa.units
        ? `The ranges are in ${roa.units}. Give the amount as a weight to compare it with them.`
        : "This amount can't be compared with the reference's ranges.",
    };
  }
  const lead = about ? `${about}: ` : "";
  if (roa.threshold != null && v < roa.threshold) {
    return { kind: "tier", tier: "below", text: `${lead}${lead ? "below" : "Below"} the reference's threshold.`, level: "muted" };
  }
  const tier = tierOf(roa, v);
  if (!tier) return { kind: "none", text: "The reference has no ranges to compare this with." };
  const past = tier === "heavy" && roa.heavy_max != null && v > roa.heavy_max ? " Past the top of its heavy range." : "";
  const words = TIER_WORDS[tier];
  return {
    kind: "tier",
    tier,
    text: lead ? `${lead}${words} by the reference.${past}` : `${words[0].toUpperCase()}${words.slice(1)} by the reference.${past}`,
    level: tier === "strong" || tier === "heavy" ? "care" : tier === "threshold" ? "muted" : "ok",
  };
}

/**
 * What the ranges assume, in a line or two: always that the substance is what
 * it's thought to be, plus what's particular to plant material.
 */
export function assumptions(name: string): string[] {
  const out = ["These ranges assume it's what you think it is, at full strength. A test kit can tell you what's in it, though not how much."];
  if (isMushroom(name)) out.push("Mushrooms vary a lot from batch to batch and species to species, so the same weight can land quite differently.");
  const p = potencyOf(name);
  if (p) {
    const what = isTruffle(name) ? "Truffles" : "Cactus";
    out.push(
      `${what} is read at a typical ${p.typical}% ${p.compound}${isCactus(name) ? ", against Mescaline's ranges" : ""}; real material runs from about ${p.low}% to ${p.high}%.`,
    );
  }
  return out;
}

/** The plan's substances, once each, in the order they're planned. */
export function substancesOf(plan: Pick<Plan, "doses">): string[] {
  const out: string[] = [];
  for (const d of plan.doses) {
    const n = d.substance_name.trim();
    if (n && !out.some((o) => o.toLowerCase() === n.toLowerCase())) out.push(n);
  }
  return out;
}

/** What the plan is called in the list: its title, else its substances. */
export function planLabel(plan: Pick<Plan, "title" | "doses">, shown: (n: string) => string = (n) => n): string {
  if (plan.title.trim()) return plan.title.trim();
  const subs = substancesOf(plan).map(shown);
  return subs.length ? subs.join(" + ") : "Untitled plan";
}

/** Whether a plan's start has passed. */
export function isPast(plan: Pick<Plan, "starts_at">, now = Date.now()): boolean {
  return Date.parse(plan.starts_at) < now;
}

// ---- the start field: "YYYY-MM-DDTHH:MM" in local time, as DateTimeField takes

export function toLocalInput(iso: string): string {
  const d = new Date(iso);
  if (!Number.isFinite(d.getTime())) return "";
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

export function fromLocalInput(v: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(v)) return null;
  const t = new Date(v).getTime();
  return Number.isFinite(t) ? new Date(t).toISOString() : null;
}
