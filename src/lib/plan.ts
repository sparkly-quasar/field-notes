// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Plans (src-tauri/src/plans.rs): the arithmetic behind the Plan screen, kept
// out of the component so `npm test` can reach it.
//
// The rule this file keeps: **inform, don't prescribe.** It describes the
// reference's ranges and says where an amount the person chose falls. Nothing
// here proposes an amount, a tier to aim for or a time to redose.

import type { Dose, Experience, IncomingPlanTag, PlannedDose, Plan, PlanIn, PlanPrep, PwInfo, PwRange, PwRoa, SentPlanTag, TaggedPlan, TimedDose } from "./api";
import { comparable, tierOf, type Tier } from "./arcs.ts";
import { clockTime } from "./clock.ts";
import { CACTUS_RANGES_FROM, inUnit, isCactus, isMassUnit, isMushroom, isTruffle, measure, potencyOf, psilocybinTier } from "./dosedetail.ts";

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
  return {
    title: "",
    starts_at: new Date(start).toISOString(),
    intention: "",
    setting: "",
    company: "",
    people: [],
    limits: "",
    doses: [],
    prep: { done: [], own: [] },
  };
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

// ---- the prep list

/**
 * The prep list's own items. A reminder, never a gate: nothing waits on a tick,
 * and there's no count of how many are done. Keys must match `PREP_KEYS` in
 * plans.rs (a test checks). `solo` items speak to someone planning to be alone.
 * `psychedelic` items show only when the plan has a psychedelic in it
 * (`showsPrep`): advice that fits LSD or mushrooms doesn't fit every plan.
 */
export const PREP: { key: string; label: string; hint: string; solo?: string; psychedelic?: boolean }[] = [
  {
    key: "tested",
    label: "Tested what I have",
    hint: "A reagent kit says what's in it; fentanyl strips catch fentanyl. Neither says how strong it is.",
  },
  {
    key: "meds",
    label: "Checked my regular medications",
    hint: "Add anything you take regularly (an antidepressant, lithium, ADHD medication) as a substance above, so the combination check covers it.",
  },
  {
    key: "people",
    label: "Someone knows where I'll be",
    hint: "A sitter, or a friend who knows the plan and when to check in.",
    solo: "Using alone? Never Use Alone (US) stays on the phone with you and sends help if you stop answering: 800-484-3731.",
  },
  {
    key: "help",
    label: "Know who to call if it gets hard",
    hint: "Get help lists emergency numbers and peer-support lines, like Fireside Project for psychedelic experiences.",
  },
  {
    key: "meal",
    label: "Eat a light meal 2-3 hours before dosing",
    hint: "Something light, so you're not dosing on an empty stomach or a full one.",
  },
  {
    key: "after_peak",
    label: "Wait to eat until two hours after the peak",
    hint: "Eating while it's peaking can bring on bad indigestion, with LSD for example. Each substance's Peak is in its timings above. If you need to eat regularly, for diabetes say, go by that instead.",
    psychedelic: true,
  },
  {
    key: "water",
    label: "Water nearby, and food for later",
    hint: "Sip through it rather than drinking a lot at once: too much water is a risk too. Something easy to eat for when you're hungry again.",
  },
  { key: "home", label: "A way home that isn't driving", hint: "Or a plan to stay where you are until you're clear." },
  { key: "rest", label: "Time to rest afterwards", hint: "Nothing that needs you sharp the next day." },
];

/** The reference's classes that make a plan's substance a psychedelic, as the
 *  arcs chart reads them (`PARTIAL` in arcs.ts). */
const PSYCHEDELIC = /psychedelic|hallucinogen|entheogen/i;

/** Whether a substance is a psychedelic, by the dose reference's classes. */
export function isPsychedelic(info: Pick<PwInfo, "psychoactive"> | null | undefined): boolean {
  return !!info && info.psychoactive.some((c) => PSYCHEDELIC.test(c));
}

/** Whether a prep item shows on this plan. `psychedelic` says whether any planned
 *  substance is one. A tick on an item that's hidden stays saved, and comes back
 *  with the item. */
export function showsPrep(item: (typeof PREP)[number], psychedelic: boolean): boolean {
  return !item.psychedelic || psychedelic;
}

export function blankPrep(): PlanPrep {
  return { done: [], own: [] };
}

// ---- the plan against what happened (the person says which trip report)

/** Trip reports a plan could have been for: the person's own sessions, not
 *  ones kept as a sitter. The nearest to the plan's start first; `near` keeps
 *  those that started within two days of it. */
export function candidates<E extends Pick<Experience, "id" | "kind" | "started_at" | "sitting">>(
  plan: Pick<Plan, "starts_at">,
  entries: E[],
  near = true,
): E[] {
  const t = Date.parse(plan.starts_at);
  const gap = (e: E) => Math.abs(Date.parse(e.started_at) - t);
  return entries
    .filter((e) => e.kind === "session" && !e.sitting)
    .filter((e) => !near || gap(e) <= 48 * HOUR)
    .sort((a, b) => gap(a) - gap(b));
}

export interface CompareRow {
  name: string;
  /** "3 doses, 230 mg in all", or "" when not on that side. */
  planned: string;
  taken: string;
  /** Planned and not taken, or taken and not planned. */
  only: "planned" | "taken" | null;
}

export interface Comparison {
  rows: CompareRow[];
  /** "9:00 PM to 11:00 PM", planned and as taken; "" with no doses. */
  plannedSpan: string;
  takenSpan: string;
}

/** Amounts added up in one unit, or null when they don't share one. */
function total(items: { amount: number | null; unit: string }[]): { amount: number; unit: string } | null {
  const withAmount = items.filter((d) => d.amount != null && Number.isFinite(d.amount));
  if (!withAmount.length || withAmount.length < items.length) return null;
  const unit = withAmount[0].unit.trim();
  let sum = 0;
  for (const d of withAmount) {
    const u = d.unit.trim();
    const v = u.toLowerCase() === unit.toLowerCase() ? d.amount! : isMassUnit(u) && isMassUnit(unit) ? inUnit(d.amount!, u, unit) : null;
    if (v == null) return null;
    sum += v;
  }
  return { amount: +sum.toFixed(3), unit };
}

function describe(items: { amount: number | null; unit: string }[]): string {
  if (!items.length) return "";
  const n = items.length === 1 ? "1 dose" : `${items.length} doses`;
  const t = total(items);
  if (!t) return n;
  return items.length === 1 ? `${t.amount} ${t.unit}`.trim() : `${n}, ${t.amount} ${t.unit} in all`.trim();
}

/**
 * The plan set beside what was logged in the trip report the person picked:
 * per substance, what was planned and what was taken, and the span of time each
 * covered. Facts only, in the order things were planned: no score, no verdict
 * on whether limits were kept (the person reads their own limits beside it).
 * `same` says whether two names mean the same substance; the screen passes one
 * that knows street names.
 */
export function compare(
  plan: Pick<Plan, "starts_at" | "doses">,
  taken: Pick<Dose, "substance_name" | "amount" | "unit" | "taken_at">[],
  same: (a: string, b: string) => boolean = (a, b) => a.trim().toLowerCase() === b.trim().toLowerCase(),
): Comparison {
  const planned = plan.doses.filter((d) => d.substance_name.trim());
  const names: string[] = [];
  for (const n of [...planned.map((d) => d.substance_name), ...taken.map((d) => d.substance_name)]) {
    if (!names.some((m) => same(m, n))) names.push(n.trim());
  }
  const rows = names.map((name) => {
    const p = planned.filter((d) => same(d.substance_name, name));
    const t = taken.filter((d) => same(d.substance_name, name));
    return {
      name,
      planned: describe(p),
      taken: describe(t),
      only: !t.length ? ("planned" as const) : !p.length ? ("taken" as const) : null,
    };
  });
  const span = (ts: number[]) => {
    const ok = ts.filter(Number.isFinite);
    if (!ok.length) return "";
    const a = Math.min(...ok);
    const b = Math.max(...ok);
    return a === b ? clockTime(a) : `${clockTime(a)} to ${clockTime(b)}`;
  };
  return {
    rows,
    plannedSpan: span(planned.map((d) => plannedAt(plan, d))),
    takenSpan: span(taken.map((d) => Date.parse(d.taken_at))),
  };
}

// ---- the plan while its trip report is live

export interface PlanStep<D> {
  planned: PlannedDose;
  /** The logged dose that stands for this one, or null. */
  taken: D | null;
  /** About when it falls, counting from when the plan's doses really began, in
   *  ms. Null until one is logged: the plan's own clock times may be hours off. */
  at: number | null;
}

/**
 * The planned doses in the order they're planned, each with the logged dose
 * that stands for it: the first of the same substance not already spoken for.
 * Worked out from what's logged, so undoing or deleting a dose opens its step
 * again. A different amount still counts: the plan isn't being marked.
 */
export function planProgress<D extends Pick<Dose, "substance_name" | "taken_at">>(
  plan: Pick<Plan, "doses">,
  logged: D[],
  same: (a: string, b: string) => boolean = (a, b) => a.trim().toLowerCase() === b.trim().toLowerCase(),
): PlanStep<D>[] {
  const left = [...logged].sort((a, b) => Date.parse(a.taken_at) - Date.parse(b.taken_at));
  const steps = plan.doses
    .filter((d) => d.substance_name.trim())
    .sort((a, b) => a.offset_min - b.offset_min)
    .map((planned) => {
      const i = left.findIndex((d) => same(d.substance_name, planned.substance_name));
      return { planned, taken: i < 0 ? null : left.splice(i, 1)[0], at: null as number | null };
    });
  const first = steps.find((s) => s.taken);
  if (first) {
    const zero = Date.parse(first.taken!.taken_at) - first.planned.offset_min * MIN;
    for (const s of steps) s.at = zero + s.planned.offset_min * MIN;
  }
  return steps;
}

// ---------- tagging someone in a plan (tagging.rs) ----------

export type PlanTagState = "none" | "waiting" | "accepted" | "declined";

/** What became of the newest tag of plan `planId` to `person` (`sent` is newest first). */
export function planTagState(sent: Pick<SentPlanTag, "to" | "plan_id" | "status">[], planId: number | null | undefined, person: number): PlanTagState {
  if (planId == null) return "none";
  return sent.find((s) => s.plan_id === planId && s.to === person)?.status ?? "none";
}

/** Who a save sends the plan to: people tagged since it was opened, anyone whose
 *  tag is still waiting (so they get this version), anyone the person asked to
 *  tag again after declining, and anyone a failed send left over. Never someone
 *  who added it already, and only people who can be tagged now. Someone already
 *  in the plan when it was opened isn't sent it again on every save: that's
 *  also how the person who tagged *you* stays named in your copy without being
 *  sent it back. */
export function planSendTo(opts: {
  planId: number;
  tagged: number[];
  before: number[];
  partners: number[];
  sent: Pick<SentPlanTag, "to" | "plan_id" | "status">[];
  again?: number[];
  retry?: number[];
}): number[] {
  const { planId, tagged, before, partners, sent, again = [], retry = [] } = opts;
  return tagged.filter((id) => {
    if (!partners.includes(id)) return false;
    const s = planTagState(sent, planId, id);
    if (s === "accepted") return false;
    if (s === "waiting" || again.includes(id) || retry.includes(id)) return true;
    return s === "none" && !before.includes(id);
  });
}

/** Whether a save has to tell the server anything: someone to send to, or a
 *  waiting tag to take back from someone untagged. */
export function planTagsToSync(planId: number, to: number[], sent: Pick<SentPlanTag, "to" | "plan_id" | "status">[]): boolean {
  return to.length > 0 || sent.some((s) => s.plan_id === planId && s.status === "waiting");
}

/** Your own copy of a plan someone tagged you in: the shared event (name,
 *  time, setting, what's planned when, and the limits), with them named under
 *  "Who'll be there". Their intention and prep list are theirs: you saw them
 *  before adding it, and yours start blank. */
export function fromTagged(t: Pick<IncomingPlanTag, "from" | "from_name" | "plan">): PlanIn {
  return {
    ...blankPlan(),
    starts_at: t.plan.starts_at,
    title: t.plan.title,
    setting: t.plan.setting,
    limits: t.plan.limits,
    company: "others",
    people: [{ id: t.from, name: t.from_name }],
    doses: t.plan.doses.map((d) => ({ ...d, amount: d.amount ?? null })),
  };
}

/** One line per planned dose in a tag: "LSD, 100 µg, at the start · with food". */
export function taggedDoseLines(plan: Pick<TaggedPlan, "doses">, shown: (n: string) => string = (n) => n): string[] {
  return plan.doses.map((d) => {
    const amt = d.amount != null ? `, ${d.amount}${d.unit ? ` ${d.unit}` : ""}` : "";
    const note = d.note.trim() ? ` · ${d.note.trim()}` : "";
    return `${shown(d.substance_name)}${amt}, ${d.offset_min === 0 ? "at the start" : `at ${offsetText(d.offset_min)}`}${note}`;
  });
}

/** What the sender has ticked on their prep list, by label. */
export function taggedPrepDone(prep: PlanPrep): string[] {
  return [
    ...PREP.filter((i) => prep.done.includes(i.key)).map((i) => i.label),
    ...prep.own.filter((o) => o.done).map((o) => o.text),
  ];
}
