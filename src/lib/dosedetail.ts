// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * What a dose was, beyond amount and unit: mushroom and kratom forms, how much
 * each capsule holds, and an edible's estimate (`DoseDetail` in db.rs).
 *
 * The rules here are the ones Stats uses (`measure` in stats.rs), so a dose reads
 * the same in the form, the journal and the charts:
 *
 * - Fresh mushrooms are about a tenth of their weight dried. Always "about":
 *   water content varies. Truffles hold less water, so theirs isn't converted.
 * - Capsules (pills, tabs, pieces) with an amount each are that weight in all.
 * - An edible is its estimate, in grams of dried mushroom or mg of psilocybin,
 *   never converted between the two. Without one, its weight says nothing.
 * - Kratom extract and 7-OH are far stronger per gram than leaf, so they're
 *   never read against leaf's ranges.
 * - A mushroom or truffle dose can say its strain ("Golden Teacher"). It's a
 *   note about the batch, shown with the amount, never used to work one out.
 *
 * Imports only types and potency.ts, so `npm test` runs it directly.
 */
import type { DoseDetail } from "./api";
import { POTENCY_ROWS, strainKey, strainMicroCutoff } from "./potency.ts";

/** Units that count things, which can say how much each one holds ("00 caps, 0.45 g"). */
export const COUNTED_UNITS = ["capsule", "pill", "tab", "piece"];

export interface FormChoice {
  value: string;
  label: string;
}

/**
 * The forms a dose can take, by substance (owner's decisions, 2026-10-05). An
 * empty form means "not said": mushrooms read as dried, kratom as leaf. A Rust
 * test (stats.rs) checks these names are the ones Stats understands.
 */
export const FORMS: Record<"mushrooms" | "kratom" | "cactus", FormChoice[]> = {
  mushrooms: [
    { value: "dried", label: "Dried" },
    { value: "fresh", label: "Fresh" },
    { value: "powdered", label: "Powdered" },
    { value: "edible", label: "Edible" },
  ],
  kratom: [
    { value: "leaf", label: "Leaf powder" },
    { value: "extract", label: "Extract" },
    { value: "7-oh", label: "7-OH product" },
  ],
  // Cactus (owner's decision, 2026-12-01): not said reads as dried. Fresh is
  // mostly water and gets no assumed potency (`POTENCY`).
  cactus: [
    { value: "dried", label: "Dried or powder" },
    { value: "fresh", label: "Fresh" },
  ],
};

/** Which forms to offer for a substance: mushrooms and truffles, kratom, or cactus. */
export function formsFor(substance: string): FormChoice[] {
  const s = substance.trim().toLowerCase();
  if (isCactus(s)) return FORMS.cactus;
  if (/mushroom|shroom|mushies|truffle|sclerotia|philosopher/.test(s)) return FORMS.mushrooms;
  if (s === "kratom") return FORMS.kratom;
  return [];
}

/**
 * The form a written dose names ("2g fresh shrooms", "15mg 7-OH"), when it's one
 * this substance has; "" when it names none. Tea isn't "edible": "2g in tea" is
 * 2 g of mushrooms, brewed. Chocolate and gummies are, since their weight isn't
 * the mushroom's.
 */
export function formIn(substance: string, text: string): string {
  const offered = formsFor(substance).map((f) => f.value);
  const t = text.toLowerCase();
  const said = [
    ["7-oh", /\b7[\s-]?oh\b|7-hydroxy/],
    ["extract", /\bextracts?\b/],
    ["leaf", /\bleaf\b/],
    ["fresh", /\bfresh\b/],
    ["dried", /\bdried\b|\bdry weight\b/],
    ["powdered", /\bpowder(ed)?\b|\bground\b/],
    ["edible", /\bedibles?\b|\bchoc(olate)?s?\b|\bgumm(y|ies)\b|\bcandy\b/],
  ] as const;
  for (const [form, re] of said) if (offered.includes(form) && re.test(t)) return form;
  return "";
}

/** Words that name a form, as they'd sit in a substance's name ("Fresh shrooms"). */
const FORM_WORDS = /\b(fresh|dried|powder(ed)?|edibles?|extracts?|leaf|7[\s-]?oh)\b/gi;

/**
 * A pasted dose's substance and form, with the form's word taken out of the
 * name: "Fresh shrooms" is shrooms, fresh; "Kratom extract" is kratom, extract.
 */
export function withForm(substance: string, text: string): { substance: string; form: string } {
  const bare = substance.replace(FORM_WORDS, " ").replace(/\s+/g, " ").trim();
  const name = bare && formsFor(bare).length ? bare : substance;
  const form = formIn(name, text);
  if (!form) return { substance, form: "" };
  return { substance: name === substance ? substance : name.charAt(0).toUpperCase() + name.slice(1), form };
}

/** Psilocybin mushrooms, which have a fresh-to-dried estimate. Matches
 *  `is_mushroom` in stats.rs. */
export function isMushroom(substance: string): boolean {
  const s = substance.trim().toLowerCase();
  return !s.includes("truffle") && /mushroom|shroom|mushies/.test(s);
}

/**
 * Mescaline cacti (San Pedro and the other torch cacti, peyote), by any name
 * they're logged under. A weight of cactus says nothing about the dose, so the
 * only amount compared with ranges is the person's own estimate of the
 * mescaline in it, read against Mescaline's (`CACTUS_ESTIMATE`).
 */
export function isCactus(substance: string): boolean {
  return /san pedro|peyote|huachuma|wachuma|\btorch\b|pachanoi|peruvian|lageniformis|bridgesii|lophophora|mescal buttons|^cactus$|^buttons$/.test(
    substance.trim().toLowerCase(),
  );
}

/** Peyote, of the cacti: it has its own typical potency (`POTENCY`). */
export function isPeyote(substance: string): boolean {
  return /peyote|lophophora|mescal buttons|^buttons$/.test(substance.trim().toLowerCase());
}

/** Psilocybin truffles (sclerotia), which aren't mushrooms: `is_truffle` in stats.rs. */
export function isTruffle(substance: string): boolean {
  return /truffle|sclerotia|philosopher/.test(substance.trim().toLowerCase());
}

/** Doses that can say which strain they were: psilocybin mushrooms and truffles. */
export function hasStrain(substance: string): boolean {
  return isMushroom(substance) || isTruffle(substance);
}

/**
 * Well-known strains, offered as suggestions after the person's own (owner's
 * request, 2026-12-10). Anything else can be typed; nothing here changes how a
 * dose is read. Truffles are sold by their own names.
 */
export const COMMON_STRAINS = {
  mushrooms: ["Golden Teacher", "B+", "Penis Envy", "Albino Penis Envy", "Jack Frost", "Ecuador", "Cambodian", "Mazatapec", "Blue Meanie", "Psilocybe cubensis", "Psilocybe cyanescens", "Psilocybe semilanceata (liberty caps)", "Psilocybe azurescens", "Psilocybe natalensis", "Psilocybe ochraceocentrata", "Panaeolus cyanescens"],
  truffles: ["Tampanensis", "Mexicana", "Atlantis", "Hollandia", "Utopia", "Pajaritos", "Galindoi"],
};

/** Strains to suggest for a substance: the person's own first, then
 *  well-known ones, then the other cultivars with published measurements
 *  (potency.ts), each once. */
export function strainSuggestions(substance: string, mine: string[] = []): string[] {
  if (!hasStrain(substance)) return [];
  const common = isTruffle(substance)
    ? COMMON_STRAINS.truffles
    : [...COMMON_STRAINS.mushrooms, ...POTENCY_ROWS.filter((r) => r.group === "cultivar").map((r) => r.name)];
  const out: string[] = [];
  // Their own first, in its usual spelling when it's a known strain.
  for (const s of [...mine.map((m) => knownStrain(m) ?? m), ...common]) {
    const t = s.trim();
    if (t && !out.some((o) => strainKey(o) === strainKey(t))) out.push(t);
  }
  return out;
}

/** Every strain name Field Notes knows the spelling of. */
const KNOWN_STRAINS = [...COMMON_STRAINS.mushrooms, ...COMMON_STRAINS.truffles, ...POTENCY_ROWS.map((r) => r.name)];

/**
 * The usual spelling of a well-known or measured strain, however it was
 * typed ("golden teacher" → "Golden Teacher", "natalensis" → "Psilocybe
 * natalensis"), or null. Only for showing strains together (Stats,
 * suggestions): a dose keeps what was written.
 */
export function knownStrain(name: string): string | null {
  const k = strainKey(name);
  return k ? (KNOWN_STRAINS.find((n) => strainKey(n) === k) ?? null) : null;
}

/** A cactus dose's estimate unit, and the reference entry its ranges come from. */
export const CACTUS_ESTIMATE = "mg mescaline";
export const CACTUS_RANGES_FROM = "Mescaline";

/**
 * Typical potency of plant material (owner-approved 2026-12-01, ROADMAP
 * "Natural product potency"): the percent of the logged weight Field Notes
 * assumes is the active compound when a cactus or truffle dose has no estimate
 * of its own, and the published range around it. `POTENCY` in stats.rs is the
 * same list; a Rust test checks.
 *
 * (kind, form, compound, typical %, lowest %, highest %)
 */
export const POTENCY: [string, string, string, number, number, number][] = [
  ["san pedro", "dried", "mescaline", 1, 0.05, 4.7],
  ["peyote", "dried", "mescaline", 3, 1, 6],
  ["truffles", "fresh", "psilocybin", 0.1, 0.06, 0.17],
  ["truffles", "dried", "psilocybin", 0.5, 0.31, 0.68],
];

export interface Potency {
  compound: string;
  /** Percent of the weight. */
  typical: number;
  low: number;
  high: number;
}

/**
 * The potency to assume for a substance in a form, or null when there's none
 * to assume: anything but cactus and truffles, fresh cactus, or an edible.
 * Cactus not said reads as dried; truffles not said, as fresh (how they're sold).
 */
export function potencyOf(substance: string, form = ""): Potency | null {
  const f = form.trim().toLowerCase();
  const kind = isCactus(substance) ? (isPeyote(substance) ? "peyote" : "san pedro") : isTruffle(substance) ? "truffles" : "";
  if (!kind) return null;
  const as = f === "powdered" ? "dried" : f || (kind === "truffles" ? "fresh" : "dried");
  const row = POTENCY.find((r) => r[0] === kind && r[1] === as);
  return row ? { compound: row[2], typical: row[3], low: row[4], high: row[5] } : null;
}

/** Fresh psilocybin mushrooms are about 90% water: `FRESH_TO_DRIED` in stats.rs. */
export const FRESH_TO_DRIED = 10;

/** What an edible's estimate can be in. */
export const ESTIMATE_UNITS = [
  { value: "g", label: "g of dried mushroom" },
  { value: "mg psilocybin", label: "mg of psilocybin" },
];

const MICROGRAMS: Record<string, number> = { "µg": 1, mg: 1_000, g: 1_000_000 };

/** A unit's one spelling, for units of mass: `canon_unit` in stats.rs. */
function massUnit(u: string): string | null {
  const s = u.trim().toLowerCase();
  if (["ug", "mcg", "μg", "µg", "microgram", "micrograms"].includes(s)) return "µg";
  if (["mg", "milligram", "milligrams"].includes(s)) return "mg";
  if (["g", "gram", "grams"].includes(s)) return "g";
  return null;
}

export const isMassUnit = (u: string) => massUnit(u) != null;

/** `amount` of `from` in `to`, when both are units of mass. */
export function inUnit(amount: number, from: string, to: string): number | null {
  const f = massUnit(from);
  const t = massUnit(to);
  if (!f || !t) return from.trim().toLowerCase() === to.trim().toLowerCase() ? amount : null;
  return round(amount * (MICROGRAMS[f] / MICROGRAMS[t]));
}

const round = (v: number) => (v === 0 || !Number.isFinite(v) ? v : +v.toPrecision(12));
const fmt = (v: number) => String(+v.toFixed(3));

export interface Measured {
  amount: number;
  unit: string;
  /** An estimate: say "about". */
  approx: boolean;
  /** What the amount is of, when it isn't the substance's own weight. */
  compound?: string;
  /** Worked out from a typical potency, not the person's own estimate. */
  assumed?: Potency;
}

/** Grams of material in a dose: a weight, or a count with a weight each. */
function gramsOf(amount: number, unit: string, d: DoseDetail): number | null {
  if (isMassUnit(unit)) return inUnit(amount, unit, "g");
  if (d.per_unit != null && isMassUnit(d.per_unit_unit ?? "")) return inUnit(amount * d.per_unit, d.per_unit_unit!, "g");
  return null;
}

/** mg of the active compound in `amount` of material, at its typical potency. */
function assumedDose(substance: string, amount: number | null, unit: string, d: DoseDetail): Measured | null {
  const p = potencyOf(substance, d.form ?? "");
  const g = amount != null && Number.isFinite(amount) ? gramsOf(amount, unit, d) : null;
  if (!p || g == null) return null;
  return { amount: round(g * p.typical * 10), unit: "mg", approx: true, compound: p.compound, assumed: p };
}

/** The same dose at the lowest and highest published potency, in mg. */
export function assumedRange(m: Measured): [number, number] | null {
  if (!m.assumed) return null;
  const g = m.amount / (m.assumed.typical * 10);
  return [round(g * m.assumed.low * 10), round(g * m.assumed.high * 10)];
}

/**
 * The amount to compare with dose ranges, or null when there's nothing honest
 * to compare: a count with no amount each, an edible without an estimate, mg of
 * psilocybin (the reference has no psilocybin entry), kratom extract or 7-OH,
 * fresh truffles.
 */
export function measure(
  substance: string,
  amount: number | null,
  unit: string,
  d: DoseDetail = {},
): Measured | null {
  // Cactus: the person's estimate of its mescaline, else its weight at a
  // typical potency (`POTENCY`). Never fresh cactus's weight.
  if (isCactus(substance)) {
    return d.estimate != null && Number.isFinite(d.estimate) && d.estimate_unit === CACTUS_ESTIMATE
      ? { amount: d.estimate, unit: "mg", approx: true, compound: "mescaline" }
      : assumedDose(substance, amount, unit, d);
  }
  // Truffles: mg of psilocybin at a typical potency, for Field Notes'
  // psilocybin scale. An edible is its estimate, below.
  if (isTruffle(substance) && (d.form ?? "").trim().toLowerCase() !== "edible") {
    return assumedDose(substance, amount, unit, d);
  }
  if (amount == null || !Number.isFinite(amount)) {
    if (d.form === "edible" && d.estimate != null && isMassUnit(d.estimate_unit ?? "")) {
      return { amount: d.estimate, unit: massUnit(d.estimate_unit!)!, approx: true };
    }
    return null;
  }
  const form = (d.form ?? "").trim().toLowerCase();
  if (form === "7-oh" || form === "extract") return null;
  if (form === "edible") {
    if (d.estimate != null && isMassUnit(d.estimate_unit ?? "")) {
      return { amount: d.estimate, unit: massUnit(d.estimate_unit!)!, approx: true };
    }
    return null;
  }
  if (!isMassUnit(unit) && d.per_unit != null && isMassUnit(d.per_unit_unit ?? "")) {
    return { amount: round(amount * d.per_unit), unit: massUnit(d.per_unit_unit!)!, approx: false };
  }
  if (form === "fresh") {
    if (!isMushroom(substance) || !isMassUnit(unit)) return null;
    const g = inUnit(amount, unit, "g");
    return g == null ? null : { amount: round(g / FRESH_TO_DRIED), unit: "g", approx: true };
  }
  return isMassUnit(unit) ? { amount, unit: massUnit(unit)!, approx: false } : null;
}

/** A dose's amount as the journal shows it: what was written, then what it
 *  works out to when that differs, then its strain when it has one.
 *  "3 g fresh (about 0.3 g dried), Golden Teacher". */
export function describeAmount(
  substance: string,
  amount: number | null,
  unit: string,
  d: DoseDetail = {},
): string {
  const text = amountText(substance, amount, unit, d);
  const strain = (d.strain ?? "").trim();
  return strain ? `${text}, ${strain}` : text;
}

function amountText(substance: string, amount: number | null, unit: string, d: DoseDetail): string {
  const form = (d.form ?? "").trim().toLowerCase();
  const found = [...FORMS.mushrooms, ...FORMS.kratom].find((f) => f.value === form)?.label;
  const formLabel = found && found.charAt(0).toLowerCase() + found.slice(1);
  const n = amount == null ? "?" : fmt(amount);
  const label = (d.unit_label ?? "").trim();
  const each = d.per_unit != null && !isMassUnit(unit);
  let text = label && !isMassUnit(unit) ? `${n} × ${label}` : `${n} ${unit}`;
  if (each) text += `, ${fmt(d.per_unit!)} ${d.per_unit_unit} each`;
  // Leaf and dried are what a plain weight already means; only say the others.
  if (formLabel && form !== "dried" && form !== "leaf") text += `${each ? "," : ""} ${formLabel}`;
  if (form === "edible") {
    if (d.estimate != null && d.estimate_unit) {
      const of = d.estimate_unit === "g" ? "g dried mushroom" : d.estimate_unit;
      text += ` (about ${fmt(d.estimate)} ${of})`;
    }
    return text;
  }
  if (isCactus(substance) && d.estimate != null && d.estimate_unit === CACTUS_ESTIMATE) {
    return `${text} (about ${fmt(d.estimate)} mg mescaline)`;
  }
  if (isCactus(substance) || isTruffle(substance)) {
    const a = measure(substance, amount, unit, d);
    if (a?.assumed) text += ` (about ${fmt(a.amount)} mg ${a.compound}, at a typical ${a.assumed.typical}%)`;
    return text;
  }
  const m = measure(substance, amount, unit, d);
  if (m && (m.approx || massUnit(unit) == null)) {
    text += ` (${m.approx ? "about " : ""}${fmt(m.amount)} ${m.unit}${form === "fresh" ? " dried" : ""})`;
  }
  return text;
}

/** The detail fields of a dose (or anything carrying them), as `DoseDetail`. */
export function detailOf(d: DoseDetail): DoseDetail {
  return {
    form: d.form ?? "",
    per_unit: d.per_unit ?? null,
    per_unit_unit: d.per_unit_unit ?? "",
    unit_label: d.unit_label ?? "",
    estimate: d.estimate ?? null,
    estimate_unit: d.estimate_unit ?? "",
    strain: d.strain ?? "",
  };
}

/**
 * Microdose cutoffs (owner-approved 2026-10-05; psilocybin and mushrooms
 * lowered to 2 mg and 0.2 g on 2026-12-12): at or under these, a
 * psychedelic dose is a microdose. `MICRODOSE` in stats.rs is the same list; a
 * Rust test checks. Mushrooms are compared as dried (fresh by its estimate).
 */
export const MICRODOSE: [string, number, string][] = [
  ["lsd", 20, "µg"],
  ["1p-lsd", 20, "µg"],
  ["1cp-lsd", 20, "µg"],
  ["ald-52", 20, "µg"],
  ["al-lad", 30, "µg"],
  ["psilocybin mushrooms", 0.2, "g"],
  ["psilocybin", 2, "mg"],
  ["4-aco-dmt", 2, "mg"],
  ["4-ho-met", 2, "mg"],
  ["mescaline", 50, "mg"],
  ["2c-b", 3, "mg"],
];

/**
 * Field Notes' psilocybin scale (owner-approved 2026-10-05), for mg of
 * psilocybin: `psilocybin_scale` in stats.rs. Microdose up to 2 mg (3 mg until
 * 2026-12-12, when the owner judged 2.4 mg more than a microdose), low to 10,
 * moderate to 20, high to 30, very high over 30.
 */
export function psilocybinTier(mg: number): string {
  if (mg <= 2) return "microdose";
  if (mg < 10) return "low";
  if (mg < 20) return "moderate";
  if (mg < 30) return "high";
  return "very high";
}

/** Never called a microdose: `never_micro` in stats.rs. */
const NEVER_MICRO = ["lsa", "morning glory", "hawaiian baby woodrose", "hbwr",
  "doc", "dob", "doi", "dom", "doet", "dopr", "dox"];

/**
 * The microdose cutoff for a substance, or null if it isn't microdosed: from
 * the table, else a psychedelic's threshold in the reference's unit. A
 * mushroom strain measured stronger than usual has a lower one
 * (`strainMicroCutoff` in potency.ts), as in Stats.
 */
export function microCutoff(
  substance: string,
  psychedelic: boolean,
  threshold: number | null,
  thresholdUnit: string,
  strain = "",
): { amount: number; unit: string } | null {
  const s = substance.trim().toLowerCase();
  if (NEVER_MICRO.includes(s) || s.includes("nbome")) return null;
  const k = isMushroom(s) ? "psilocybin mushrooms" : s;
  const own = isMushroom(s) ? strainMicroCutoff(strain) : null;
  if (own != null) return { amount: own, unit: "g" };
  const row = MICRODOSE.find((r) => r[0] === k);
  if (row) return { amount: row[1], unit: row[2] };
  return psychedelic && threshold != null ? { amount: threshold, unit: thresholdUnit } : null;
}
