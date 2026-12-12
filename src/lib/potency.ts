// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * How much psilocybin dried mushrooms have been measured to hold, by species
 * and by P. cubensis cultivar (owner's request, 2026-12-12). Reference only:
 * shown as a chart beside the dose reference, and as a note under a dose's
 * strain that works out what its dried grams would hold (owner's request,
 * 2026-12-12). Never used to work out a dose's amount for Stats or the dose
 * reference (a strain is a note).
 *
 * Every figure is copied from a table in the source named on its row, in mg
 * per gram of dry weight (10 mg/g = 1%). Sources were read in full on
 * 2026-12-12; two rows come from a review's table and say so. Labs, methods,
 * drying and storage differ between sources, so rows compare best within a
 * source. Not included, for want of a source read in full: Panaeolus
 * cyanescens, Gartz's 1995 P. natalensis figures, truffles (their own
 * `POTENCY` in dosedetail.ts).
 *
 * Imports nothing, so `npm test` runs it directly.
 */

export interface Measured {
  /** mg per g dried. */
  low: number;
  high: number;
  /** The average, when the source gives one. */
  mean?: number;
}

export interface PotencyRow {
  /** As the source names it ("Penis Envy", "Psilocybe azurescens"), or as
   *  it's sold when the species is in doubt ("Natalensis"). */
  name: string;
  group: "species" | "cultivar";
  /** What the name doesn't say, shown under it ("probably P. ochraceocentrata"). */
  aka?: string;
  /** Other names a dose's strain might use for it. */
  aliases?: string[];
  psilocybin: Measured;
  /** Psilocybin becomes psilocin in the body, so psilocin adds to strength too.
   *  Absent when the source doesn't say; `{ low: 0, high: 0 }` when below detection. */
  psilocin?: Measured;
  /** "range": lowest to highest measured. "sd": mean ± one standard deviation. */
  spread: "range" | "sd";
  /** What was measured: "12 samples", "9 mushrooms from 4 collections". */
  n: string;
  source: SourceKey;
}

export type SourceKey = "S26" | "W25" | "G22" | "Goff24" | "BB82";

export interface Source {
  short: string;
  cite: string;
  doi: string;
  /** How the mushrooms were grown, dried and measured. */
  how: string;
}

export const SOURCES: Record<SourceKey, Source> = {
  S26: {
    short: "Sharchaton et al. 2026",
    cite: "Sharchaton A, Parsha S, Azerrad SP, Dekel Y, Rabah N, Páleníček T, Kurzbaum E. Surprising variability in tryptamine profiles of Psilocybe cubensis fruiting bodies: inter- and intra-strain differences across 14 strains cultivated under controlled conditions. J. Fungi 2026;12:486 (Table 1).",
    doi: "10.3390/jof12070486",
    how: "14 cultivars grown side by side in one lab, freeze-dried, HPLC. Mean ± SD of at least three extracts of each cultivar's pooled powder. Single mushrooms of one cultivar differed by 13 to 23% (CV, Table 2).",
  },
  W25: {
    short: "Windsor et al. 2025",
    cite: "Windsor C, Kreynes AE, Chilton JS, Chioffi WA, Niebergall C, Dodds K. Development of Psilocybe mushroom species reference material: cultivation parameters and chemical profiles. J. AOAC Int. 2025 (Table 3).",
    doi: "10.1093/jaoacint/qsaf007",
    how: "Six species grown indoors by one commercial lab, freeze-dried right after harvest, HPTLC. Freezing mushrooms before drying cut psilocybin drastically (1.29% to 0.08% in P. zapotecorum).",
  },
  G22: {
    short: "Gotvaldová et al. 2022",
    cite: "Gotvaldová K, Borovička J, Hájková K, Cihlářová P, Rockefeller A, Kuchař M. Extensive collection of psychotropic mushrooms with determination of their tryptamine alkaloids. Int. J. Mol. Sci. 2022;23:14068 (Table 1).",
    doi: "10.3390/ijms232214068",
    how: "226 mushrooms from 82 collections, mostly wild, dried at no more than about 40 °C and stored in the dark until analysis (sometimes long after), UHPLC-MS/MS.",
  },
  Goff24: {
    short: "Goff et al. 2024",
    cite: "Goff R, Smith M, Islam S, et al. Determination of psilocybin and psilocin content in multiple Psilocybe cubensis mushroom strains using liquid chromatography-tandem mass spectrometry. Anal. Chim. Acta 2024;1288:342161. Figures as tabulated in Kurzbaum E, et al. J. Fungi 2025;11:99 (Table 1).",
    doi: "10.3390/jof11020099",
    how: "Lab-grown (Scottsdale Research Institute), LC-MS/MS. Mean ± SD. Read here from a review's table, not the paper itself.",
  },
  BB82: {
    short: "Bigwood & Beug 1982",
    cite: "Bigwood J, Beug MW. Variation of psilocybin and psilocin levels with repeated flushes (harvests) of mature sporocarps of Psilocybe cubensis. J. Ethnopharmacol. 1982;5:287–291. Figures as tabulated in Kurzbaum E, et al. J. Fungi 2025;11:99 (Table 1).",
    doi: "10.3390/jof11020099",
    how: "Grown on rye from Peruvian spore prints, across repeated flushes. Read here from a review's table, not the paper itself.",
  },
};

const sd = (mean: number, s: number): Measured => ({ low: Math.max(0, +(mean - s).toFixed(2)), high: +(mean + s).toFixed(2), mean });
const none: Measured = { low: 0, high: 0 };

export const POTENCY_ROWS: PotencyRow[] = [
  // ---- species ----
  { name: "Psilocybe cubensis", group: "species", aliases: ["cubensis", "cubes"], psilocybin: { low: 2.03, high: 19.6 }, spread: "range", n: "averages of 14 cultivars", source: "S26" },
  { name: "Psilocybe cubensis", group: "species", aliases: ["cubensis", "cubes"], psilocybin: { low: 0.651, high: 3.509 }, psilocin: { low: 0.208, high: 5.344 }, spread: "range", n: "9 mushrooms from 4 collections", source: "G22" },
  { name: "Psilocybe azurescens", group: "species", aliases: ["azurescens", "azzies"], psilocybin: { low: 8.1, high: 17.7, mean: 13.3 }, psilocin: { low: 0.8, high: 2.9, mean: 2.0 }, spread: "range", n: "12 samples", source: "W25" },
  { name: "Psilocybe zapotecorum", group: "species", aliases: ["zapotecorum"], psilocybin: { low: 10.9, high: 18.9, mean: 14.6 }, psilocin: { low: 0.2, high: 1.7, mean: 1.0 }, spread: "range", n: "25 samples", source: "W25" },
  { name: "Psilocybe zapotecorum", group: "species", aliases: ["zapotecorum"], psilocybin: { low: 9.022, high: 9.655 }, psilocin: { low: 0.293, high: 0.369 }, spread: "range", n: "2 mushrooms from 1 collection", source: "G22" },
  { name: "Psilocybe cyanescens", group: "species", aliases: ["cyanescens", "wavy caps"], psilocybin: { low: 8.2, high: 13.2, mean: 10.6 }, psilocin: { low: 0.4, high: 2.9, mean: 1.2 }, spread: "range", n: "12 samples", source: "W25" },
  { name: "Psilocybe cyanescens", group: "species", aliases: ["cyanescens", "wavy caps"], psilocybin: { low: 2.34, high: 13.808 }, psilocin: { low: 0.409, high: 10.018 }, spread: "range", n: "13 mushrooms from 4 collections", source: "G22" },
  { name: "Natalensis", group: "species", aka: "probably P. ochraceocentrata", aliases: ["natalensis", "Natal Super Strength", "NSS", "Psilocybe ochraceocentrata", "ochraceocentrata"], psilocybin: { low: 6.2, high: 13.4, mean: 10.3 }, psilocin: { low: 2.6, high: 3.8, mean: 3.0 }, spread: "range", n: "5 samples", source: "W25" },
  { name: "Psilocybe subaeruginosa", group: "species", aliases: ["subaeruginosa", "subs"], psilocybin: { low: 6.7, high: 15.8, mean: 10.1 }, psilocin: { low: 1.0, high: 4.5, mean: 2.6 }, spread: "range", n: "14 samples", source: "W25" },
  { name: "Psilocybe subaeruginosa", group: "species", aliases: ["subaeruginosa", "subs"], psilocybin: { low: 0.102, high: 0.195 }, psilocin: { low: 0.081, high: 0.326 }, spread: "range", n: "2 mushrooms from 1 collection", source: "G22" },
  { name: "Psilocybe stuntzii", group: "species", aliases: ["stuntzii"], psilocybin: { low: 4.5, high: 11.1, mean: 8.4 }, psilocin: { low: 0.6, high: 1.2, mean: 0.9 }, spread: "range", n: "15 samples", source: "W25" },
  { name: "Psilocybe semilanceata", group: "species", aliases: ["semilanceata", "liberty caps", "liberty cap", "libs"], psilocybin: { low: 1.28, high: 11.421 }, psilocin: { low: 0.033, high: 0.619 }, spread: "range", n: "18 mushrooms from 5 collections", source: "G22" },
  { name: "Psilocybe serbica var. bohemica", group: "species", aliases: ["bohemica", "psilocybe bohemica"], psilocybin: { low: 1.553, high: 15.543 }, psilocin: { low: 0.027, high: 2.485 }, spread: "range", n: "20 mushrooms from 8 collections", source: "G22" },
  { name: "Psilocybe mexicana", group: "species", aliases: ["mexicana"], psilocybin: { low: 3.286, high: 3.934 }, psilocin: { low: 1.944, high: 1.974 }, spread: "range", n: "2 mushrooms from 1 collection", source: "G22" },
  { name: "Panaeolus cinctulus", group: "species", aliases: ["cinctulus", "panaeolus subbalteatus", "subbalteatus"], psilocybin: { low: 0.114, high: 1.578 }, psilocin: { low: 0.007, high: 0.257 }, spread: "range", n: "12 mushrooms from 3 collections", source: "G22" },

  // ---- P. cubensis cultivars ----
  { name: "Mak IND", group: "cultivar", psilocybin: sd(19.6, 2.93), psilocin: sd(0.65, 0.38), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Penis Envy", group: "cultivar", aliases: ["PE"], psilocybin: sd(15.49, 1.08), psilocin: sd(1.77, 0.14), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Sat", group: "cultivar", psilocybin: sd(13.53, 2.96), psilocin: sd(0.38, 0.17), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Creeper", group: "cultivar", psilocybin: sd(13, 3), psilocin: sd(0.24, 0.07), spread: "sd", n: "one lab grow", source: "Goff24" },
  { name: "Blue Meanie", group: "cultivar", psilocybin: sd(11.8, 0.4), psilocin: sd(0.36, 0.15), spread: "sd", n: "one lab grow", source: "Goff24" },
  { name: "Jedi Mind Fck", group: "cultivar", psilocybin: sd(11.58, 1.71), psilocin: sd(0.99, 0.2), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Albino Penis Envy", group: "cultivar", aliases: ["APE", "Albino PE"], psilocybin: sd(11.38, 2.01), psilocin: sd(0.67, 0.3), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "B+", group: "cultivar", aliases: ["B plus"], psilocybin: sd(11.1, 2.5), psilocin: sd(0.22, 0.09), spread: "sd", n: "one lab grow", source: "Goff24" },
  { name: "Jack Frost × Golden Teacher", group: "cultivar", aliases: ["Jack Frost x Golden Teacher"], psilocybin: sd(11.03, 1.52), psilocin: sd(0.15, 0.05), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Texas Yellow", group: "cultivar", psilocybin: sd(10.8, 0.8), psilocin: sd(0.24, 0.05), spread: "sd", n: "one lab grow", source: "Goff24" },
  { name: "Thai", group: "cultivar", aliases: ["Thai cubensis"], psilocybin: sd(8.1, 0.7), psilocin: sd(0.7, 0.2), spread: "sd", n: "one lab grow", source: "Goff24" },
  { name: "Enigma", group: "cultivar", psilocybin: sd(7.91, 0.87), psilocin: sd(0.11, 0.03), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Jack Frost × Shakti", group: "cultivar", aliases: ["Jack Frost x Shakti"], psilocybin: sd(6.75, 1.73), psilocin: sd(0.4, 0.22), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Xico", group: "cultivar", psilocybin: sd(6.22, 1.73), psilocin: sd(0.65, 0.36), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Ecuadorian", group: "cultivar", aliases: ["Ecuador"], psilocybin: { low: 4.7, high: 7.6 }, psilocin: { low: 0, high: 0.4 }, spread: "range", n: "repeated flushes of one grow", source: "BB82" },
  { name: "Amazon", group: "cultivar", aliases: ["Amazonian"], psilocybin: { low: 5.7, high: 5.7 }, psilocin: { low: 0, high: 0.1 }, spread: "range", n: "repeated flushes of one grow", source: "BB82" },
  { name: "Mal", group: "cultivar", psilocybin: sd(5.62, 0.36), psilocin: sd(0.38, 0.25), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Jack Frost", group: "cultivar", psilocybin: sd(4.95, 0.05), psilocin: none, spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Z+", group: "cultivar", aliases: ["Z plus"], psilocybin: sd(3.24, 0.18), psilocin: none, spread: "sd", n: "one lab grow", source: "S26" },
  { name: "SE Houston", group: "cultivar", aliases: ["Southeast Houston"], psilocybin: sd(2.28, 0.6), psilocin: sd(0.68, 0.14), spread: "sd", n: "one lab grow", source: "S26" },
  { name: "Oak Ridge light", group: "cultivar", aliases: ["Oak Ridge"], psilocybin: sd(2.03, 0.56), psilocin: sd(0.49, 0.23), spread: "sd", n: "one lab grow", source: "S26" },
];

/** A strain as written, for matching: lower case, "x" for "×", one space, no "P." or "Psilocybe" prefix. */
function key(s: string): string {
  return s
    .toLowerCase()
    .replace(/\(.*?\)/g, " ")
    .replace(/×/g, " x ")
    .replace(/^\s*(psilocybe|p\.)\s+/, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** A strain as written, for matching ("Psilocybe natalensis" and "natalensis" are one). */
export const strainKey = key;

/**
 * Which strain a name is, for grouping in Stats: a measured strain's other
 * names are one with it ("NSS", "ochraceocentrata" and "natalensis"; "PE" and
 * "Penis Envy"), anything else by its spelling (`strainKey`).
 */
export function strainGroup(strain: string): string {
  const r = potencyFor(strain)[0];
  return r ? key(r.name) : key(strain);
}

/** What a measured strain's name doesn't say ("probably P. ochraceocentrata"), or "". */
export function strainAka(strain: string): string {
  const r = potencyFor(strain)[0];
  return r?.aka && !key(strain).includes(key(r.aka.replace(/^probably /, ""))) ? r.aka : "";
}

/** The measured rows for a dose's strain ("penis envy", "Liberty caps"), or none. */
export function potencyFor(strain: string): PotencyRow[] {
  const k = key(strain);
  if (!k) return [];
  return POTENCY_ROWS.filter((r) => [r.name, ...(r.aliases ?? [])].some((n) => key(n) === k));
}

/** The value `p` of the way through sorted `v` (0 to 1), between neighbours. */
function quantile(v: number[], p: number): number {
  const s = [...v].sort((a, b) => a - b);
  const i = (s.length - 1) * p;
  const lo = Math.floor(i);
  return +(s[lo] + (s[Math.ceil(i)] - s[lo]) * (i - lo)).toFixed(2);
}

/**
 * Where cultivated P. cubensis sits, for a dose that says only "cubensis"
 * (owner's request, 2026-12-12: lowest to highest across both studies,
 * 0.65 to 19.6 mg/g, says nothing useful). The middle of the 14 cultivars
 * Sharchaton grew side by side as `mean`, the middle half as `low` to `high`;
 * a cultivar with no psilocin detected counts as 0. Wild collections (G22)
 * stay in the chart.
 */
export const CUBENSIS_TYPICAL = (() => {
  const rows = POTENCY_ROWS.filter((r) => r.source === "S26" && r.group === "cultivar");
  const of = (v: number[]): Measured => ({ low: quantile(v, 0.25), high: quantile(v, 0.75), mean: quantile(v, 0.5) });
  const ps = rows.map((r) => r.psilocybin.mean!);
  return {
    cultivars: rows.length,
    psilocybin: of(ps),
    psilocin: of(rows.map((r) => r.psilocin?.mean ?? 0)),
    min: Math.min(...ps),
    max: Math.max(...ps),
  };
})();

const isCubensis = (rows: PotencyRow[]) => rows[0]?.name === "Psilocybe cubensis";

/** mg per g to one decimal, as the tables give them. */
const fmt = (v: number) => String(+v.toFixed(1));

/**
 * One line for under a dose's strain: what it has been measured at, in mg per
 * gram dried, and from how many sources. "" when there's nothing measured.
 */
export function potencyNote(strain: string): string {
  const rows = potencyFor(strain);
  if (!rows.length) return "";
  const name = rows[0].name;
  if (isCubensis(rows)) {
    const t = CUBENSIS_TYPICAL;
    return `Cultivated P. cubensis has been measured at about ${fmt(t.psilocybin.mean!)} mg psilocybin per gram dried, half of ${t.cultivars} cultivars between ${fmt(t.psilocybin.low)} and ${fmt(t.psilocybin.high)}, the weakest ${fmt(t.min)} and the strongest ${fmt(t.max)} (${SOURCES.S26.short}). Naming the cultivar gives a closer figure.`;
  }
  if (rows.length === 1) {
    const r = rows[0];
    const p = r.psilocybin;
    const amount = p.mean != null && r.spread === "sd" ? `about ${fmt(p.mean)}` : p.low === p.high ? fmt(p.low) : `${fmt(p.low)} to ${fmt(p.high)}`;
    return `${name} has been measured at ${amount} mg psilocybin per gram dried (${SOURCES[r.source].short}, ${r.n}).`;
  }
  const low = Math.min(...rows.map((r) => r.psilocybin.low));
  const high = Math.max(...rows.map((r) => r.psilocybin.high));
  return `${name} has been measured at ${fmt(low)} to ${fmt(high)} mg psilocybin per gram dried, across ${rows.length} studies.`;
}

/** Psilocybin's molar mass over psilocin's (284.25 / 204.27): a mg of psilocin
 *  is the same number of molecules as about 1.39 mg of psilocybin, which the
 *  body turns into psilocin. */
export const PSILOCIN_AS_PSILOCYBIN = 1.39;

/** mg for a dose: two significant figures under 1, one decimal under 10, whole above. */
const mg = (v: number) => String(v < 1 ? +v.toPrecision(2) : v < 10 ? +v.toFixed(1) : Math.round(v));

/** "X" or "A to B", "up to B" when nothing was found in some. */
const span = (lo: number, hi: number) => (mg(lo) === mg(hi) ? mg(lo) : lo === 0 ? `up to ${mg(hi)}` : `${mg(lo)} to ${mg(hi)}`);

/** "about X mg psilocybin (A to B mg)" from a mean and range, "about X mg
 *  psilocybin" from a mean ± SD, "A to B mg psilocybin" from a range. */
function amountOf(m: Measured, g: number, sd: boolean, what: string): string {
  const range = span(m.low * g, m.high * g);
  if (m.mean == null) return `${range} mg ${what}`;
  const about = `about ${mg(m.mean * g)} mg ${what}`;
  return sd || !range.includes(" ") ? about : `${about} (${range} mg)`;
}

/**
 * What `gramsDried` of this strain would hold, from its measurements: "So
 * 0.17 g dried would hold about 1.7 mg psilocybin (1 to 2.2 mg) and about 0.49 mg
 * psilocin (0.43 to 0.63 mg): about 2.4 mg counted as psilocybin." "" when the
 * strain hasn't been measured or there's no weight.
 *
 * An SD row gives its mean only: mean ± SD of pooled powder from one grow is
 * far narrower than batches differ, so a range from it would look surer than
 * it is. Several sources give the lowest to highest across them. The total
 * counted as psilocybin needs both averages from one source.
 */
export function potencyEstimate(strain: string, gramsDried: number | null): string {
  const rows = potencyFor(strain);
  const g = gramsDried;
  if (!rows.length || g == null || !Number.isFinite(g) || g <= 0) return "";
  const grams = `${+g.toPrecision(3)} g dried`;
  if (rows.length === 1 || isCubensis(rows)) {
    const r: Pick<PotencyRow, "psilocybin" | "psilocin" | "spread"> = isCubensis(rows)
      ? { psilocybin: CUBENSIS_TYPICAL.psilocybin, psilocin: CUBENSIS_TYPICAL.psilocin, spread: "range" }
      : rows[0];
    const sd = r.spread === "sd";
    let text = `So ${grams} would hold ${amountOf(r.psilocybin, g, sd, "psilocybin")}`;
    const c = r.psilocin;
    if (c && c.high > 0) {
      text += ` and ${amountOf(c, g, sd, "psilocin")}`;
      if (r.psilocybin.mean != null && c.mean != null) {
        text += `: about ${mg((r.psilocybin.mean + c.mean * PSILOCIN_AS_PSILOCYBIN) * g)} mg counted as psilocybin`;
      }
    } else if (c) {
      text += ", with no psilocin detected";
    }
    return `${text}.`;
  }
  const lowest = (ms: Measured[]) => Math.min(...ms.map((m) => m.low)) * g;
  const highest = (ms: Measured[]) => Math.max(...ms.map((m) => m.high)) * g;
  const ps = rows.map((r) => r.psilocybin);
  let text = `So ${grams} would hold ${span(lowest(ps), highest(ps))} mg psilocybin`;
  const withPsilocin = rows.filter((r) => r.psilocin && r.psilocin.high > 0).map((r) => r.psilocin!);
  if (withPsilocin.length) {
    text += ` and ${span(lowest(withPsilocin), highest(withPsilocin))} mg psilocin`;
  }
  return `${text}, across the ${rows.length} studies.`;
}

/**
 * Most cultivated "natalensis", the Natal Super Strength (NSS) isolate
 * included, is probably a different species (owner's request, 2026-12-12),
 * from Bradshaw et al. 2026, read in full (the owner's copy):
 *
 * - P. ochraceocentrata is a cryptic species, the closest wild relative of
 *   P. cubensis (common ancestor about 1.56 million years ago). The holotype
 *   of P. natalensis sits elsewhere, beside P. chuxiongensis and P. maluti,
 *   and matched no public sequence.
 * - The NSS sequence (OK491080.1) didn't match the P. natalensis type; four of
 *   the five public "natalensis" sequences clustered with ochraceocentrata.
 * - It's told from P. cubensis by DNA and by round-headed (capitate)
 *   cheilocystidia under a microscope. The paper gives nothing that tells it
 *   from P. natalensis by eye, and notes Psilocybe's shape varies so much that
 *   names need checking against type specimens' DNA.
 * - No chemistry: the psilocybin genes were found in three samples, nothing
 *   was measured.
 *
 * Windsor 2025's DNA-checked "natalensis" was identified before the type had
 * been sequenced, against public sequences that were mostly ochraceocentrata,
 * and its caps were "yellow center with white edges" (ochraceocentrata: ochre
 * centre, pale yellow margin). So its figures are shown for both names. Its
 * spores (9 to 10 × 5.5 to 6 µm) are smaller than either species' type
 * (natalensis 10 to 15 × 7 to 9.4; ochraceocentrata 11 to 12.5 × 6.5 to 8,
 * though one collection had "much smaller spores"), so they settle nothing.
 */
export const OCHRACEOCENTRATA = {
  cite: "Bradshaw AJ, Sharp C, Van Der Merwe B, Tremble KS, Dentinger BTM. Discovery of the closest free-living relative of the domesticated ‘magic mushroom’ Psilocybe cubensis in Africa. Proc. R. Soc. B 2026;293:20252270.",
  doi: "10.1098/rspb.2025.2270",
};
const NATAL_NAMES = ["natalensis", "ochraceocentrata", "nss", "natal super strength"];

/** What a strain's name may not say about what it is, or "". */
export function identityNote(strain: string): string {
  if (!NATAL_NAMES.includes(key(strain))) return "";
  return "Most “natalensis” grown and sold, Natal Super Strength (NSS) included, is probably Psilocybe ochraceocentrata, named in 2026: four of five public “natalensis” DNA sequences match it, not the 1995 P. natalensis. It's the closest wild relative of P. cubensis, and not a close one of true natalensis. Nothing known tells them apart by eye; a DNA (ITS) test against the 2026 reference sequences does. These figures come from cultivated “natalensis” identified before 2026, so they likely describe ochraceocentrata.";
}

/** Field Notes' psilocybin microdose: up to 2 mg (`psilocybinTier` in dosedetail.ts). */
export const MICRO_MG = 2;
/** The microdose cutoff for mushrooms with no measured strain, in g dried (`MICRODOSE`). */
export const MICRO_G = 0.2;

/**
 * A measured strain's microdose cutoff in grams dried, when it's lower than
 * the usual 0.2 g (owner's request, 2026-12-12: natalensis is clearly active
 * at 0.2 g). The grams that hold 2 mg of psilocybin, counting psilocin as
 * psilocybin, at the strongest average measured for it (plain cubensis: the
 * middle cultivar, `CUBENSIS_TYPICAL`), rounded down to 0.01 g. Only rows with an average count, and the cutoff only ever goes
 * down: one lab's weak batch is no reason to call more a microdose. null for
 * anything else. `STRAIN_MICRODOSE` in stats.rs mirrors it; a test checks.
 */
export function strainMicroCutoff(strain: string): number | null {
  const rows = potencyFor(strain);
  const t = CUBENSIS_TYPICAL;
  const eq = isCubensis(rows)
    ? [t.psilocybin.mean! + t.psilocin.mean! * PSILOCIN_AS_PSILOCYBIN]
    : rows.filter((r) => r.psilocybin.mean != null).map((r) => r.psilocybin.mean! + (r.psilocin?.mean ?? 0) * PSILOCIN_AS_PSILOCYBIN);
  if (!eq.length) return null;
  const cut = Math.floor((MICRO_MG * 100) / Math.max(...eq)) / 100;
  return cut < MICRO_G ? cut : null;
}

/** Every strain name with its own cutoff, as `strainMicroCutoff` matches it: for stats.rs. */
export function strainMicroTable(): [string, number][] {
  const out = new Map<string, number>();
  for (const r of POTENCY_ROWS) {
    for (const n of [r.name, ...(r.aliases ?? [])]) {
      const c = strainMicroCutoff(n);
      if (c != null) out.set(key(n), c);
    }
  }
  return [...out].sort((a, b) => a[0].localeCompare(b[0]));
}

/**
 * How mushrooms are cut, mixed and kept: the reference's "A more even dose"
 * and "Storage", and the dose form's one-line notes.
 *
 * Gotvaldová 2021 (one lab-grown batch of P. cubensis, UHPLC-MS/MS):
 * - Stems held about half the psilocybin of caps (0.47 vs 0.88 wt.%, six
 *   dried mushrooms; not statistically significant, as single mushrooms varied
 *   so much).
 * - Fresh mushrooms cut and frozen at -80 °C lost 94% of their psilocybin
 *   against pieces dried in the dark at room temperature; -20 °C and freezing
 *   before freeze-drying (88%) lost most of it too.
 * - Dried, ground powder in zip bags lost about half its psilocybin within a
 *   month whatever the storage (1.51 wt.% to 0.85 in the dark at 20 °C, 0.72
 *   in the light), 0.82 at two months, little change after. Dark at room
 *   temperature lost least; the fridge and freezers didn't help.
 * - It has no whole dried mushrooms stored alongside, so it doesn't show whole
 *   keeps better. The authors put the loss down to grinding breaking the cells
 *   and recommend an inert gas. The abstract's "lowest decay... in dried biomass
 *   stored in the dark at room temperature" is easily read as "keep powder
 *   dark"; it was the best of the powder arms, not powder against whole.
 * - No desiccant was tested; "dry" rests on psilocybin breaking down in water.
 */
export const STORAGE_STUDY = {
  short: "Gotvaldová et al. 2021",
  cite: "Gotvaldová K, Hájková K, Borovička J, Jurok R, Cihlářová P, Kuchař M. Stability of psilocybin and its four analogs in the biomass of the psychotropic mushroom Psilocybe cubensis. Drug Test. Anal. 2021;13:439–446.",
  doi: "10.1002/dta.2950",
};

/** A whole dried dose under this many grams can be mostly cap or mostly stem. */
export const SMALL_DRIED_G = 0.5;

export interface HandlingNote {
  /** Where "Got it" is remembered. */
  key: string;
  text: string;
}

/**
 * The dose form's note on how a mushroom dose was prepared, or null: powder
 * (more even, but it weakens), or a small whole dried dose (cap or stem).
 * `form` "" reads as dried; `gramsDried` is the dose in grams, or null.
 */
export function handlingNote(form: string, gramsDried: number | null): HandlingNote | null {
  if (form === "powdered") {
    return {
      key: "fn.powderNoteSeen",
      text: "A well-mixed powder makes each dose more like the last. Ground mushrooms also lose strength quickly (about half their psilocybin within a month in one lab test), so a freshly ground batch can be stronger than old powder at the same weight.",
    };
  }
  if ((form === "" || form === "dried") && gramsDried != null && gramsDried > 0 && gramsDried < SMALL_DRIED_G) {
    return {
      key: "fn.smallDoseNoteSeen",
      text: "At this size one piece can be mostly cap or mostly stem, and stems have been measured at about half the psilocybin of caps. Grinding and mixing the batch makes doses more even.",
    };
  }
  return null;
}
