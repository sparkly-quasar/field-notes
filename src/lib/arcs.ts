// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Active arcs: what each substance in a live session is likely doing now, drawn
// from the reference's own stage ranges (onset, come-up, peak, offset,
// after-effects). One line per substance, every dose of it added in, so a redose
// shows as the dose the body is carrying rather than a fresh small arc. The
// height is the reference's dose tier for what is still counting; the shape and
// timing are the reference's. Nothing here invents a number the reference lacks:
// a stage it doesn't give isn't drawn, a dose with no comparable amount gets no
// tier, and a substance with no timings stays listed instead of vanishing.
//
// One exception, owner-approved: drinks clear at a fixed rate (see
// `DRINKS_PER_HOUR`), because alcohol is cleared at a near-constant rate rather
// than tapering, and DoseWiki has no figure for it.

import type { Dose, Experience, PwInfo, PwRoa } from "./api";
import { CACTUS_RANGES_FROM, detailOf, inUnit, isCactus, measure } from "./dosedetail.ts";
import { clockHour, clockTime } from "./clock.ts";

const HOUR = 3_600_000;

/** [fastest, slowest] in hours. */
export type Span = [number, number];

export interface Stages {
  onset: Span | null;
  comeUp: Span | null;
  peak: Span | null;
  offset: Span | null;
  after: Span | null;
  total: Span | null;
}

/** A reference duration such as "20–70 minutes", "3 hours" or "10–60 seconds",
 *  in hours. Null for anything it can't read. */
export function parseSpan(s: string | null | undefined): Span | null {
  if (!s) return null;
  const nums = (s.match(/\d+(?:\.\d+)?/g) ?? []).map(Number).filter((n) => Number.isFinite(n));
  if (!nums.length) return null;
  const t = s.toLowerCase();
  const per = t.includes("sec") ? 1 / 3600 : t.includes("min") ? 1 / 60 : t.includes("day") ? 24 : t.includes("hour") ? 1 : null;
  if (per == null) return null;
  const a = nums[0] * per;
  const b = nums[nums.length - 1] * per;
  return [Math.min(a, b), Math.max(a, b)];
}

export function stagesOf(roa: PwRoa | null): Stages {
  return {
    onset: parseSpan(roa?.onset),
    comeUp: parseSpan(roa?.come_up),
    peak: parseSpan(roa?.peak),
    offset: parseSpan(roa?.offset),
    after: parseSpan(roa?.after_effects),
    total: parseSpan(roa?.total),
  };
}

/** A route's name as one spelling: the form's "IM" and the reference's
 *  "I.M." and "Intramuscular" are the same route. */
export function routeKey(route: string): string {
  const r = route.trim().toLowerCase().replace(/[.\s]/g, "");
  if (r === "im" || r === "intramuscular") return "intramuscular";
  if (r === "iv" || r === "intravenous") return "intravenous";
  return r;
}

/** The reference's entry for the route a dose was logged by: the same route by
 *  name (however it's spelled), or the first route listed when no route was
 *  logged. Never another route's: IV timings run faster and shorter than IM, so
 *  an IM dose drawn on them would end while it may still be active. */
export function routeFor(info: PwInfo | null, route: string): PwRoa | null {
  if (!info || !info.roas.length) return null;
  const want = routeKey(route);
  if (!want) return info.roas[0];
  return info.roas.find((x) => routeKey(x.name) === want) ?? null;
}

// ---- how a second dose behaves

/** How a redose shows up in the felt effect. The line always shows the combined
 *  dose; this only decides what the row and key say about it. */
export type Redose = "additive" | "blunted" | "partial" | "delayed";

export const REDOSE_NOTE: Record<Redose, string> = {
  additive: "Repeat doses add up in both the body and the effect, so the line climbs with each one.",
  blunted:
    "A second dose raises levels in your body more than it raises how it feels. The line shows the combined dose, so it can sit higher than the high does. Strain on the heart and body temperature follows the line, not the feeling.",
  partial:
    "Redosing early adds some intensity, with diminishing returns. The line shows the combined dose, so it can overstate how much stronger it feels. Tolerance builds over the next day or two.",
  delayed:
    "Effects arrive late, so a redose taken because it didn't seem to work stacks on top of a dose that was still coming up.",
};

const ADDITIVE = ["depressant", "sedative", "opioid", "gabaergic", "anxiolytic", "hypnotic", "dissociative"];
const BLUNTED = ["entactogen", "stimulant"];
const PARTIAL = ["psychedelic", "hallucinogen", "entheogen"];
const GHB_LIKE = /\b(ghb|gbl|1,4-b|14b)\b|butanediol/i;

/** Which way a redose goes for a substance, from the reference's classes (and
 *  the name for the GHB family and drinks, which DoseWiki leaves unclassed). */
export function redoseOf(info: PwInfo | null, name: string, dose?: Pick<Dose, "unit" | "route" | "form">): Redose | null {
  if (dose && dose.unit.trim().toLowerCase() === "drink") return "additive";
  const label = `${name} ${info?.name ?? ""}`;
  if (/\b(alcohol|ethanol)\b/i.test(label) || GHB_LIKE.test(label)) return "additive";
  const classes = (info?.psychoactive ?? []).map((c) => c.toLowerCase());
  const has = (list: string[]) => classes.some((c) => list.some((l) => c.startsWith(l)));
  if (classes.some((c) => c.startsWith("cannabinoid"))) {
    const eaten = (dose?.form ?? "").toLowerCase() === "edible" || /^oral$/i.test(dose?.route ?? "");
    return eaten ? "delayed" : "additive";
  }
  if (has(ADDITIVE)) return "additive";
  if (has(BLUNTED)) return "blunted";
  if (has(PARTIAL)) return "partial";
  return null;
}

// ---- series

/**
 * Drinks clear at about one standard drink an hour: the common rule of thumb,
 * owner-approved 2026-10-08 over the slower average the forensic literature gives
 * (about 0.015 g/100 mL an hour, closer to half a US drink an hour for a 70 kg
 * person). The key says so, and that many people clear more slowly.
 */
export const DRINKS_PER_HOUR = 1;
/** The top of the chart, for drinks. Drinks get their own scale: the app never
 *  compares a number of drinks with DoseWiki's alcohol ranges (quicklog.ts). */
export const DRINKS_TOP = 8;

/** shape: the reference gives come-up, peak and offset. drinks: counted in
 *  standard drinks. block: only a total duration. marker: no timings at all. */
export type ArcKind = "shape" | "drinks" | "block" | "marker";

export interface ArcDose {
  at: number;
  /** In the reference's unit (or drinks), or null when it can't be compared. */
  amount: number | null;
  dose: Dose;
}

export interface Series {
  key: string;
  /** What to call it: the reference's name, or what was written. */
  name: string;
  kind: ArcKind;
  doses: ArcDose[];
  roa: PwRoa | null;
  stages: Stages;
  unit: string;
  /** Height anchors, amount → height, ascending; null when there's no tier. */
  tiers: [number, number][] | null;
  redose: Redose | null;
}

/** Where each tier's line sits, 0 to 1. */
export const TIER_HEIGHT = { threshold: 0.18, light: 0.4, common: 0.62, strong: 0.82, heavy: 1 } as const;
export type Tier = keyof typeof TIER_HEIGHT;
export const TIERS = Object.keys(TIER_HEIGHT) as Tier[];

/** The bottom of each tier the reference gives, as (amount, height) anchors. */
export function tierAnchors(roa: PwRoa | null): [number, number][] | null {
  if (!roa) return null;
  const raw: [number | null, number][] = [
    [roa.threshold, TIER_HEIGHT.threshold],
    [roa.light.min, TIER_HEIGHT.light],
    [roa.common.min, TIER_HEIGHT.common],
    [roa.strong.min, TIER_HEIGHT.strong],
    [roa.heavy, TIER_HEIGHT.heavy],
  ];
  const pts: [number, number][] = [[0, 0]];
  for (const [a, h] of raw) {
    // A reference that skips or reverses a tier just loses that anchor.
    if (a != null && a > pts[pts.length - 1][0]) pts.push([a, h]);
  }
  return pts.length > 1 ? pts : null;
}

/** Which tier an amount falls in: at or over the bottom of a tier is that tier. */
export function tierOf(roa: PwRoa | null, amount: number): Tier | null {
  if (!roa) return null;
  if (roa.heavy != null && amount >= roa.heavy) return "heavy";
  if (roa.strong.min != null && amount >= roa.strong.min) return "strong";
  if (roa.common.min != null && amount >= roa.common.min) return "common";
  if (roa.light.min != null && amount >= roa.light.min) return "light";
  if (roa.threshold != null || roa.light.min != null) return "threshold";
  return null;
}

/** A dose's amount in the reference's unit, or null when there's nothing honest
 *  to compare (a hit, a count with no amount each, an edible with no estimate). */
export function comparable(d: Dose, roa: PwRoa | null): number | null {
  if (!roa || (d.amount == null && d.estimate == null)) return null;
  const u = roa.units ?? "";
  const m = measure(d.substance_name, d.amount, d.unit, detailOf(d));
  if (m) return u ? inUnit(m.amount, m.unit, u) : m.amount;
  // Not a weight, but logged in the reference's own unit (1,4-butanediol's ml),
  // as the log form and Stats (`in_unit` in stats.rs) already compare it. Never
  // for cactus (its weight isn't mescaline) or a form or per-unit amount the
  // ranges aren't for.
  const det = detailOf(d);
  if (d.amount == null || !Number.isFinite(d.amount) || isCactus(d.substance_name) || det.form || det.per_unit != null) return null;
  return u ? inUnit(d.amount, d.unit, u) : null;
}

/** The reference entry a dose means, by the name it was logged under. */
export type InfoFor = (name: string) => PwInfo | null | undefined;

/** One series per substance, in the order each was first taken. Drinks of any
 *  name ("Beer", "Wine") are one series, counted in drinks. */
export function buildSeries(doses: Dose[], infoFor: InfoFor): Series[] {
  const byKey = new Map<string, Series>();
  const sorted = [...doses].filter((d) => Number.isFinite(Date.parse(d.taken_at))).sort((a, b) => Date.parse(a.taken_at) - Date.parse(b.taken_at));
  for (const d of sorted) {
    const isDrink = d.unit.trim().toLowerCase() === "drink";
    const info = infoFor(d.substance_name) ?? null;
    const key = isDrink ? "drinks" : (info?.name ?? d.substance_name).trim().toLowerCase();
    let s = byKey.get(key);
    if (!s) {
      let roa = isDrink ? routeFor(info, "oral") ?? info?.roas[0] ?? null : routeFor(info, d.route);
      // Cactus has no ranges of its own: its timings, with Mescaline's ranges,
      // which a dose meets only through its estimate of mescaline (`measure`).
      if (!isDrink && isCactus(d.substance_name)) {
        const from = routeFor(infoFor(CACTUS_RANGES_FROM) ?? null, d.route);
        if (from && roa) {
          roa = { ...roa, units: from.units, threshold: from.threshold, light: from.light, common: from.common, strong: from.strong, heavy: from.heavy, heavy_max: from.heavy_max };
        }
      }
      const stages = stagesOf(roa);
      const kind: ArcKind = isDrink
        ? "drinks"
        : stages.comeUp && stages.peak && stages.offset
          ? "shape"
          : stages.total
            ? "block"
            : "marker";
      s = {
        key,
        name: isDrink ? "Alcohol" : info?.name ?? d.substance_name.trim(),
        kind,
        doses: [],
        roa,
        stages,
        unit: isDrink ? "drinks" : isCactus(d.substance_name) && roa?.units ? `${roa.units} mescaline` : roa?.units ?? d.unit,
        tiers: isDrink ? null : tierAnchors(roa),
        redose: redoseOf(info, d.substance_name, d),
      };
      byKey.set(key, s);
    }
    const amount = isDrink ? (d.amount ?? null) : comparable(d, s.roa);
    s.doses.push({ at: Date.parse(d.taken_at), amount, dose: d });
  }
  // A dose with no comparable amount makes the whole line untiered: a sum that
  // left it out would understate what's there.
  for (const s of byKey.values()) if (s.doses.some((x) => x.amount == null)) s.tiers = null;
  return [...byKey.values()];
}

// ---- the curve

/** Stage boundaries, hours after a dose, at one end of each range: 0 fastest,
 *  1 slowest, 0.5 the middle. */
export interface Bounds {
  on: number;
  up: number;
  peak: number;
  off: number;
  after: number;
}
export function bounds(st: Stages, k: number): Bounds {
  const v = (r: Span | null) => (r ? r[0] + (r[1] - r[0]) * k : 0);
  const on = v(st.onset);
  const up = on + v(st.comeUp);
  const peak = up + v(st.peak);
  const off = peak + v(st.offset);
  return { on, up, peak, off, after: off + v(st.after) };
}

const smooth = (x: number) => {
  const c = Math.max(0, Math.min(1, x));
  return c * c * (3 - 2 * c);
};

/** How much of one dose is still counting, hours after it: rising over the
 *  come-up, whole through the peak, falling to nothing over the offset.
 *  After-effects aren't dose; they're drawn as their own tail. */
export function share(b: Bounds, h: number): number {
  if (h < b.on) return 0;
  if (h < b.up) return smooth((h - b.on) / (b.up - b.on));
  if (h < b.peak) return 1;
  if (h < b.off) return 1 - smooth((h - b.peak) / (b.off - b.peak));
  return 0;
}

const taken = (s: Series, upTo: number) => s.doses.filter((d) => d.at <= upTo);

/** The combined dose still counting at `t`, from doses taken by `upTo`. An
 *  untiered line counts each dose as 1. */
export function combined(s: Series, t: number, k: number, upTo: number): number {
  const b = bounds(s.stages, k);
  let sum = 0;
  for (const d of taken(s, upTo)) sum += (s.tiers ? d.amount ?? 0 : 1) * share(b, (t - d.at) / HOUR);
  return sum;
}

/** Drinks still being processed, minute by minute from the first drink to `to`.
 *  Each drink is absorbed over the middle of the reference's onset range (or
 *  20 minutes without one) and the body clears `DRINKS_PER_HOUR`. */
export function drinksTrack(s: Series, to: number, upTo: number, stepMs = 60_000): [number, number][] {
  const absorb = (s.stages.onset ? (s.stages.onset[0] + s.stages.onset[1]) / 2 : 1 / 3) * HOUR;
  const doses = taken(s, upTo);
  const out: [number, number][] = [];
  if (!s.doses.length) return out;
  let load = 0;
  for (let t = s.doses[0].at; t <= to; t += stepMs) {
    for (const d of doses) {
      const a = d.amount ?? 0;
      if (t >= d.at && t < d.at + absorb) load += (a * Math.min(stepMs, d.at + absorb - t)) / absorb;
    }
    load = Math.max(0, load - (DRINKS_PER_HOUR * stepMs) / HOUR);
    out.push([t, load]);
  }
  return out;
}

export function drinksAt(s: Series, t: number, upTo: number): number {
  const tr = drinksTrack(s, t, upTo);
  return tr.length ? tr[tr.length - 1][1] : 0;
}

/** When the drinks taken by `upTo` are all processed, or null if never logged. */
export function drinksClearAt(s: Series, upTo: number): number | null {
  const last = taken(s, upTo).at(-1);
  if (!last) return null;
  for (const [t, v] of drinksTrack(s, last.at + 48 * HOUR, upTo)) if (t > last.at && v <= 0) return t;
  return null;
}

/** An amount to a height, 0 to 1, through the tier anchors. */
export function heightFor(s: Series, amount: number): number {
  if (s.kind === "drinks") return Math.min(1, amount / DRINKS_TOP);
  if (!s.tiers) return Math.min(0.9, amount * 0.45);
  const pts = s.tiers;
  const n = pts.length;
  if (amount <= 0) return 0;
  if (amount >= pts[n - 1][0]) return pts[n - 1][1];
  // A smooth, never-falling curve through the anchors (Fritsch-Carlson), so a
  // line crossing a tier bends gently instead of kinking. It levels off at the top.
  const d = pts.slice(1).map(([a, h], i) => (h - pts[i][1]) / (a - pts[i][0]));
  const m = pts.map((_, i) => (i === 0 ? d[0] : i === n - 1 ? 0 : d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2));
  for (let i = 0; i < n - 1; i++) {
    if (d[i] === 0) { m[i] = m[i + 1] = 0; continue; }
    const a = m[i] / d[i], b = m[i + 1] / d[i];
    const r = a * a + b * b;
    if (r > 9) { const t = 3 / Math.sqrt(r); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; }
  }
  let i = 1;
  while (amount > pts[i][0]) i++;
  const [a0, h0] = pts[i - 1];
  const [a1, h1] = pts[i];
  const w = a1 - a0;
  const t = (amount - a0) / w;
  const t2 = t * t, t3 = t2 * t;
  return (2 * t3 - 3 * t2 + 1) * h0 + (t3 - 2 * t2 + t) * w * m[i - 1] + (-2 * t3 + 3 * t2) * h1 + (t3 - t2) * w * m[i];
}

/** The amount on the line at `t` (middle timings), with doses taken by `upTo`. */
export function amountAt(s: Series, t: number, upTo: number): number {
  if (s.kind === "drinks") return drinksAt(s, t, upTo);
  if (s.kind === "shape") return combined(s, t, 0.5, upTo);
  // Only doses still felt at `t`: yesterday's dose isn't part of today's block.
  return taken(s, upTo)
    .filter((d) => feltEnd(s, d) > t)
    .reduce((a, d) => a + (s.tiers ? d.amount ?? 0 : 1), 0);
}

// ---- words

export interface Phase {
  label: string;
  /** For styling: coming, peak, down, after, past, unknown, wait. */
  tone: string;
  detail: string;
}

const PHASES = [
  { label: "Not felt yet", tone: "wait" },
  { label: "Coming up", tone: "coming" },
  { label: "Peaking", tone: "peak" },
  { label: "Winding down", tone: "down" },
  { label: "After-effects", tone: "after" },
  { label: "Likely past", tone: "past" },
];
function phaseIdx(b: Bounds, h: number): number {
  if (h < b.on) return 0;
  if (h < b.up) return 1;
  if (h < b.peak) return 2;
  if (h < b.off) return 3;
  if (h < b.after) return 4;
  return 5;
}

/** "9:30 pm", or "21:30" on the 24-hour clock (Settings). */
export const clock = (t: number): string => clockTime(t);
export { clockHour };
const spanText = (r: Span, unit = "h") => `${+r[0].toFixed(2)}–${+r[1].toFixed(2)} ${unit}`;

/** The amounts taken, as "110 + 40 mg". */
export function amountsText(s: Series, upTo = Infinity, live: Which = false): string {
  const t = dosesFor(s, upTo, live);
  const u = t[0]?.dose.unit ?? "";
  const total = t.reduce((a, d) => a + (d.dose.amount ?? 0), 0);
  // Counted units read as words: "2 hits", "1 pill".
  const unit = s.kind === "drinks" ? "" : ` ${/^(hit|pill|tab|capsule|piece)$/i.test(u) && total !== 1 ? `${u}s` : u}`;
  const parts = t.map((d) => (d.dose.amount == null ? "?" : `${+d.dose.amount.toFixed(3)}`));
  // Cactus is tiered by its mescaline estimate, so say so beside the weight.
  if (isCactus(t[0]?.dose.substance_name ?? "") && s.tiers) {
    const est = t.reduce((a, d) => a + (d.amount ?? 0), 0);
    // Say so when it's a typical potency rather than the person's estimate.
    const typical = t.map((d) => measure(d.dose.substance_name, d.dose.amount, d.dose.unit, detailOf(d.dose))?.assumed?.typical).find((p) => p != null);
    return `${parts.join(" + ")}${unit} (about ${+est.toFixed(3)} mg mescaline${typical != null ? `, at a typical ${typical}%` : ""})`;
  }
  return s.kind === "drinks" ? `${parts.join(" + ")} ${total === 1 ? "drink" : "drinks"}` : `${parts.join(" + ")}${unit}`;
}

/** Where the line is now, in words: a phase (from the dose contributing most),
 *  when the next stage usually arrives, and what a redose means for it. Phases,
 *  never countdowns, and never a "clear by" time. */
export function phaseOf(s: Series, now: number): Phase | null {
  if (!taken(s, now).length) return null;
  // Go by the doses still counting; yesterday's dose isn't part of today's line.
  const t = dosesFor(s, now, true).length ? dosesFor(s, now, true) : taken(s, now);
  const last = t[t.length - 1];
  const multi = t.length > 1;

  if (s.kind === "drinks") {
    const load = drinksAt(s, now, now);
    const before = drinksAt(s, now - 10 * 60_000, now);
    if (load > 0.05) {
      const rising = load > before + 0.01;
      const r = Math.round(load);
      const amt = load < 1 ? "Under one drink's" : r === 1 ? "About one drink's" : `About ${r} drinks'`;
      return { label: rising ? "Rising" : "Coming down", tone: rising ? "coming" : "down", detail: `${amt} worth still being processed.` };
    }
    const cleared = drinksClearAt(s, now) ?? last.at;
    const after = s.stages.after;
    if (after && now - cleared < after[1] * HOUR) {
      return { label: "After-effects", tone: "after", detail: `After-effects such as poor sleep and dehydration can last ${spanText(after)}.` };
    }
    return { label: "Likely past", tone: "past", detail: "" };
  }

  if (s.kind === "marker") {
    return { label: "No duration data", tone: "unknown", detail: "The reference gives no timings for this, so it stays listed until the trip report ends." };
  }

  if (s.kind === "block") {
    const total = s.stages.total!;
    const h = (now - last.at) / HOUR;
    if (h < total[0]) return { label: "Active", tone: "coming", detail: `Total duration ${spanText(total)}; the reference gives no shape within it.` };
    if (h < total[1]) return { label: "Active or after-effects", tone: "after", detail: `Inside the ${spanText(total)} total duration.` };
    return {
      label: s.stages.after && h < total[1] + s.stages.after[1] ? "After-effects" : "Likely past",
      tone: s.stages.after && h < total[1] + s.stages.after[1] ? "after" : "past",
      detail: s.stages.after ? `After-effects can last ${spanText(s.stages.after)}.` : "",
    };
  }

  const mid = bounds(s.stages, 0.5);
  let lead = last;
  let best = 0;
  for (const d of t) {
    const c = (s.tiers ? d.amount ?? 0 : 1) * share(mid, (now - d.at) / HOUR);
    if (c > best) {
      best = c;
      lead = d;
    }
  }
  // Nothing at its middle timings any more: go by the latest dose still felt
  // at the slowest ones.
  if (best <= 0) lead = [...t].reverse().find((d) => feltEnd(s, d) > now) ?? last;
  const fast = bounds(s.stages, 0);
  const slow = bounds(s.stages, 1);
  const h = (now - lead.at) / HOUR;
  const a = phaseIdx(fast, h);
  const b = phaseIdx(slow, h);
  const lo = Math.min(a, b);
  const hi = Math.max(a, b);
  const label = lo === hi ? PHASES[lo].label : `${PHASES[lo].label}${hi - lo > 1 ? " to " : " or "}${PHASES[hi].label.toLowerCase()}`;
  const ends: (keyof Bounds)[] = ["on", "up", "peak", "off", "after"];
  const what = ["Effects usually begin", "The peak usually arrives", "The peak usually ends", "Felt effects usually fade", "After-effects can last until"];
  let detail = "";
  if (lo < 5) {
    const key = ends[lo];
    const from = clock(lead.at + fast[key] * HOUR);
    const to = clock(lead.at + slow[key] * HOUR);
    // A reference giving one figure ("10 minutes") has no range to show.
    detail = `${what[lo]} ${from === to ? `around ${from}` : `${from}–${to}`}${multi ? `, going by the ${clock(lead.at)} dose.` : "."}`;
  }
  if (lo >= 4 && s.roa?.half_life) detail += ` Half-life ${s.roa.half_life}, so it still counts for combinations.`;
  if (multi && (s.redose === "blunted" || s.redose === "partial")) detail += ` ${REDOSE_NOTE[s.redose].split(". ")[0]}.`;
  return { label, tone: PHASES[lo].tone, detail: detail.trim() };
}

/** The tier the line reaches, in words for the row: "strong range combined". */
export function tierText(s: Series, now: number, live: Which = false): string {
  if (s.kind === "drinks") return "drinks scale";
  const t = dosesFor(s, now, live);
  if (!s.tiers || !s.roa) return t.some((d) => d.dose.unit.trim().toLowerCase() === "hit") ? "hits: no tier" : "no tier";
  const sum = t.reduce((a, d) => a + (d.amount ?? 0), 0);
  const tier = tierOf(s.roa, sum);
  return tier ? `${tier} range${t.length > 1 ? " combined" : ""}` : "no tier";
}

/** What the key's tooltip says about a line. */
export function aboutLines(s: Series, now = Infinity, live: Which = false): string[] {
  const out: string[] = [];
  const doses = dosesFor(s, now, live);
  const list = doses.map((d) => `${d.dose.amount ?? "?"} ${d.dose.unit} at ${clock(d.at)}`).join(", ");
  out.push(doses.length > 1 ? `Logged ${list}. Each dose is a tick on the time axis, and they add into one line.` : `Logged ${list}.`);
  if (live && soonDoses(s, now).length) out.push("The dotted line is a dose that's logged but likely not felt yet. It turns solid once effects may have begun.");
  if (s.kind === "drinks") {
    out.push("The height is standard drinks still being processed, on its own scale at the right. Drinks aren't compared with the reference's alcohol ranges, which mix UK units and drinks.");
    out.push(
      "Clearing is drawn at about one standard drink an hour, a common rule of thumb. Many people clear more slowly: the average rate measured in blood works out nearer half a drink an hour for a 70 kg person, and less for smaller bodies. Food and liver health change it too.",
    );
  } else if (s.tiers && s.roa) {
    const sum = doses.reduce((a, d) => a + (d.amount ?? 0), 0);
    const tier = tierOf(s.roa, sum);
    out.push(`${doses.length > 1 ? "Combined, that's" : "That's"} ${+sum.toFixed(3)} ${s.unit}${tier ? `, in the ${tier} range` : ""} for ${s.roa.name.toLowerCase()}. The height follows the dose still counting against the reference's tiers.`);
  } else {
    out.push("The amount can't be placed on the reference's tiers (a hit, a count with no amount each, or no ranges for this route), so this line shows timing only, dashed.");
  }
  if (s.redose) out.push(REDOSE_NOTE[s.redose]);
  if (s.kind === "shape" && s.stages.total) out.push(`Tapping this shows the timing band, from the fastest to the slowest timings the reference gives. Felt effects usually last ${spanText(s.stages.total)} a dose.`);
  if (s.kind === "block") out.push(`The reference gives only a total duration (${spanText(s.stages.total!)}), so no curve is drawn.`);
  if (s.kind === "marker") out.push("The reference gives no timings for this. It stays on the chart until the trip report ends.");
  if (s.stages.after) out.push(`After-effects can last ${spanText(s.stages.after)}.`);
  if (s.roa?.half_life) out.push(`Half-life ${s.roa.half_life}.`);
  return out;
}

/** The window to draw for a finished trip report: from just before the first
 *  dose to an hour past the slowest end of felt effects, at most 36 hours. */
export function windowOf(series: Series[], now: number): [number, number] {
  const firsts = series.flatMap((s) => s.doses.map((d) => d.at));
  if (!firsts.length) return [now - HOUR, now + HOUR];
  const start = Math.min(...firsts) - 15 * 60_000;
  let end = now + HOUR;
  for (const s of series) {
    const last = taken(s, now).at(-1) ?? s.doses[0];
    let felt = 0;
    if (s.kind === "shape") felt = bounds(s.stages, 1).off;
    else if (s.kind === "block") felt = s.stages.total![1];
    else if (s.kind === "drinks") felt = ((drinksClearAt(s, now) ?? last.at) - last.at) / HOUR;
    end = Math.max(end, last.at + (felt + 1) * HOUR);
  }
  return [start, Math.min(end, start + 36 * HOUR)];
}

// ---- what's active now

/** A substance with no timings counts as active this long after its last dose:
 *  the combination check's `UNKNOWN_DURATION_MIN` (check.rs). */
export const UNKNOWN_ACTIVE_HOURS = 8;

/** When a dose's felt effects likely end, at the slowest timings the reference
 *  gives. After-effects don't count: they aren't the substance being active. */
export function feltEnd(s: Series, d: ArcDose): number {
  if (s.kind === "shape") return d.at + bounds(s.stages, 1).off * HOUR;
  if (s.kind === "block") return d.at + s.stages.total![1] * HOUR;
  return d.at + UNKNOWN_ACTIVE_HOURS * HOUR;
}

/** Doses taken after this aren't felt yet: `now`, less the fastest onset the
 *  reference gives. The fastest, so nothing is called "soon" once it may have
 *  begun. With no onset given, a dose counts from when it's taken. Drinks are
 *  processed from the first sip, so a drink waits only when it's the first. */
export function feltUpTo(s: Series, now: number): number {
  const before = now - (s.stages.onset?.[0] ?? 0) * HOUR;
  if (s.kind === "drinks" && drinksAt(s, now, before) > 0.05) return now;
  return before;
}

/** The doses logged but likely not felt yet: just taken, or logged for later
 *  (within the day the chart can reach). */
export function soonDoses(s: Series, now: number): ArcDose[] {
  const from = feltUpTo(s, now);
  return s.doses.filter((d) => d.at > from && d.at <= now + 24 * HOUR);
}

/** What to say about the doses not felt yet, going by the first of them. Null
 *  when there are none. */
export function soonPhase(s: Series, now: number): Phase | null {
  const soon = soonDoses(s, now);
  const d = soon[0];
  if (!d) return null;
  const later = d.at > now;
  const parts: string[] = [];
  if (later) parts.push(`Logged for ${clock(d.at)}.`);
  const on = s.stages.onset;
  if (on) {
    const from = clock(d.at + on[0] * HOUR);
    const to = clock(d.at + on[1] * HOUR);
    parts.push(`Effects usually begin ${from === to ? `around ${from}` : `${from}–${to}`}${soon.length > 1 ? `, going by the ${clock(d.at)} dose` : ""}.`);
  }
  return { label: later ? "Logged for later" : "Not felt yet", tone: "wait", detail: parts.join(" ") };
}

/** Whether a substance is likely active now: a dose that may have begun and is
 *  still inside its felt window, or, for drinks, some still being processed. */
export function isActive(s: Series, now: number): boolean {
  const t = taken(s, feltUpTo(s, now));
  if (!t.length) return false;
  if (s.kind === "drinks") return drinksAt(s, now, now) > 0.05;
  return t.some((d) => feltEnd(s, d) > now);
}

/** The doses behind what's active now: those still inside their felt window,
 *  and for drinks, every drink since the last time none were being processed. */
function liveDoses(s: Series, now: number): ArcDose[] {
  const t = taken(s, feltUpTo(s, now));
  if (s.kind !== "drinks") return t.filter((d) => feltEnd(s, d) > now);
  let clear = -Infinity;
  for (const [at, v] of drinksTrack(s, now, now)) if (v <= 0) clear = at;
  return t.filter((d) => d.at >= clear);
}

/** Which doses to describe: all taken by now (false), those active now (true),
 *  those not felt yet ("soon"), or the last two together ("both"). */
export type Which = boolean | "soon" | "both";
function dosesFor(s: Series, now: number, which: Which): ArcDose[] {
  if (which === "soon") return soonDoses(s, now);
  if (which === "both") return [...(isActive(s, now) ? liveDoses(s, now) : []), ...soonDoses(s, now)];
  return which ? liveDoses(s, now) : taken(s, now);
}

/** The window to draw for what's active now or soon: from the earliest dose still
 *  counting (at most 12 hours back) to half an hour past the slowest end of
 *  felt effects, and at least an hour past now. */
export function nowWindow(active: Series[], now: number): [number, number] {
  if (!active.length) return [now - HOUR, now + HOUR];
  let start = now;
  let end = now + HOUR;
  for (const s of active) {
    const live = dosesFor(s, now, "both");
    for (const d of live) start = Math.min(start, d.at);
    if (s.kind === "drinks") end = Math.max(end, (drinksClearAt(s, live.at(-1)?.at ?? now) ?? now) + HOUR / 2);
    else for (const d of live) end = Math.max(end, feltEnd(s, d) + HOUR / 2);
  }
  return [Math.max(start - 15 * 60_000, now - 12 * HOUR), Math.min(end, now + 24 * HOUR)];
}

// ---- what's recent enough to still be active

/** How far back to look for doses that may still be active: the longest
 *  after-effects the reference gives for common substances (LSD, alcohol). */
export const RECENT_HOURS = 48;

/** The trip reports whose doses may still be active at `now`: live, or started or
 *  ended within `RECENT_HOURS`. Plain notes have no doses. Newest first, at most
 *  `limit`, so a busy weekend doesn't mean dozens of lookups. */
export function recentEntries<E extends Pick<Experience, "id" | "kind" | "started_at" | "ended_at">>(entries: E[], now: number, limit = 10): E[] {
  const since = now - RECENT_HOURS * HOUR;
  const t = (iso: string | null) => (iso ? Date.parse(iso) : NaN);
  return entries
    .filter((e) => e.kind === "session" && (e.ended_at == null || t(e.started_at) >= since || t(e.ended_at) >= since))
    .sort((a, b) => t(b.started_at) - t(a.started_at))
    .slice(0, limit);
}

/**
 * What a live trip report's arcs draw: its own doses (fresh right after logging),
 * then, for your own report, everything else still active in you. A sitter
 * report draws only its own: the coffee you had before sitting isn't in the
 * person you're sitting for.
 */
export function arcDosesFor(live: { doses: Dose[]; sitting?: boolean } | null, active: Dose[]): Dose[] {
  const own = live?.doses ?? [];
  if (live?.sitting) return own;
  return [...own, ...active.filter((d) => !own.some((o) => o.id === d.id))];
}
