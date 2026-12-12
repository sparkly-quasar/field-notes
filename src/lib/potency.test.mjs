// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: published mushroom potency (potency.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CUBENSIS_TYPICAL, POTENCY_ROWS, SOURCES, identityNote, potencyEstimate, potencyFor, potencyNote, strainMicroCutoff, strainMicroTable } from "./potency.ts";
import { microCutoff } from "./dosedetail.ts";
import { strainSuggestions } from "./dosedetail.ts";

test("every row is a sensible measurement with a source", () => {
  for (const r of POTENCY_ROWS) {
    const p = r.psilocybin;
    assert.ok(p.low >= 0 && p.low <= p.high, `${r.name}: low ≤ high`);
    if (p.mean != null) assert.ok(p.low <= p.mean && p.mean <= p.high, `${r.name}: the average sits in its spread`);
    assert.ok(p.high <= 25, `${r.name}: in mg/g (25 mg/g is 2.5%, above anything published here)`);
    if (r.psilocin) assert.ok(r.psilocin.low <= r.psilocin.high, `${r.name}: psilocin low ≤ high`);
    if (r.spread === "sd") assert.ok(p.mean != null, `${r.name}: an SD row has its mean`);
    assert.ok(SOURCES[r.source], `${r.name}: source ${r.source} is listed`);
    assert.ok(r.n, `${r.name}: says what was measured`);
  }
});

test("a few figures as their tables give them", () => {
  const pe = potencyFor("Penis Envy");
  assert.equal(pe.length, 1);
  assert.equal(pe[0].psilocybin.mean, 15.49);
  assert.equal(pe[0].psilocin.mean, 1.77);
  const nat = potencyFor("Natalensis")[0];
  assert.deepEqual(nat.psilocybin, { low: 6.2, high: 13.4, mean: 10.3 }, "Windsor 2025 Table 3: 0.62–1.34%, mean 1.03%");
  assert.deepEqual(potencyFor("liberty caps")[0].psilocybin, { low: 1.28, high: 11.421 }, "Gotvaldová 2022 Table 1");
});

test("a dose's strain finds its measurements however it's written", () => {
  assert.equal(potencyFor("penis envy")[0].name, "Penis Envy");
  assert.equal(potencyFor(" APE ")[0].name, "Albino Penis Envy");
  assert.equal(potencyFor("Jack Frost x Golden Teacher")[0].name, "Jack Frost × Golden Teacher");
  assert.equal(potencyFor("P. cyanescens").length, 2, "two sources");
  assert.equal(potencyFor("Psilocybe semilanceata (liberty caps)")[0].name, "Psilocybe semilanceata");
  assert.equal(potencyFor("Ecuador")[0].name, "Ecuadorian");
  assert.deepEqual(potencyFor("Golden Teacher"), [], "only measured crossed, so nothing on its own");
  assert.deepEqual(potencyFor(""), []);
});

test("the note under a strain says what was measured and where", () => {
  assert.equal(
    potencyNote("Penis Envy"),
    "Penis Envy has been measured at about 15.5 mg psilocybin per gram dried (Sharchaton et al. 2026, one lab grow).",
  );
  assert.equal(
    potencyNote("natalensis"),
    "Natalensis has been measured at 6.2 to 13.4 mg psilocybin per gram dried (Windsor et al. 2025, 5 samples).",
  );
  assert.equal(potencyNote("wavy caps"), "Psilocybe cyanescens has been measured at 2.3 to 13.8 mg psilocybin per gram dried, across 2 studies.");
  assert.equal(potencyNote("Golden Teacher"), "");
});

test("measured cultivars are suggested after the well-known ones", () => {
  const s = strainSuggestions("Psilocybin Mushrooms");
  assert.ok(s.includes("Natalensis") && !s.includes("Psilocybe natalensis"), "sold as Natalensis; the species is in doubt");
  assert.ok(s.includes("Mak IND") && s.includes("Creeper"));
  assert.equal(s.filter((x) => x === "Penis Envy").length, 1, "each once");
  assert.ok(!strainSuggestions("Magic truffles").includes("Penis Envy"));
});

test("a dose's dried grams of a measured strain say what they'd hold", () => {
  // Windsor 2025: 10.3 (6.2–13.4) mg/g psilocybin, 3.0 (2.6–3.8) psilocin.
  assert.equal(
    potencyEstimate("natalensis", 0.165),
    "So 0.165 g dried would hold about 1.7 mg psilocybin (1 to 2.2 mg) and about 0.49 mg psilocin (0.43 to 0.63 mg): about 2.4 mg counted as psilocybin.",
  );
  // An SD row gives its mean only: 15.49 and 1.77 mg/g.
  assert.equal(
    potencyEstimate("Penis Envy", 2),
    "So 2 g dried would hold about 31 mg psilocybin and about 3.5 mg psilocin: about 36 mg counted as psilocybin.",
  );
  assert.equal(potencyEstimate("Jack Frost", 1), "So 1 g dried would hold about 5 mg psilocybin, with no psilocin detected.");
  // Two sources: lowest to highest across both.
  assert.equal(
    potencyEstimate("cyanescens", 0.5),
    "So 0.5 g dried would hold 1.2 to 6.9 mg psilocybin and 0.2 to 5 mg psilocin, across the 2 studies.",
  );
  // Plain cubensis: the middle of Sharchaton's 14 cultivars, not 0.65 to 20.
  assert.equal(
    potencyEstimate("cubensis", 1),
    "So 1 g dried would hold about 7.3 mg psilocybin (5.1 to 12 mg) and about 0.45 mg psilocin (0.21 to 0.67 mg): about 8 mg counted as psilocybin.",
  );
  assert.equal(potencyEstimate("Ecuadorian", 3.5), "So 3.5 g dried would hold 16 to 27 mg psilocybin and up to 1.4 mg psilocin.");
});

test("no estimate without a measured strain and a weight", () => {
  assert.equal(potencyEstimate("Golden Teacher", 1), "");
  assert.equal(potencyEstimate("", 1), "");
  assert.equal(potencyEstimate("natalensis", null), "");
  assert.equal(potencyEstimate("natalensis", 0), "");
  assert.equal(potencyEstimate("natalensis", Number.NaN), "");
});

test("natalensis, NSS and ochraceocentrata say they're probably one species", () => {
  for (const s of ["natalensis", "Psilocybe natalensis", "NSS", "Natal Super Strength", "P. ochraceocentrata"]) {
    assert.match(identityNote(s), /ochraceocentrata/, s);
    assert.equal(potencyFor(s)[0]?.name, "Natalensis", `${s}: Windsor's cultivated figures`);
  }
  assert.equal(identityNote("Penis Envy"), "");
  assert.equal(identityNote(""), "");
});

test("a strain measured stronger than usual has a lower microdose", () => {
  // 2 mg / (10.3 + 3.0 × 1.39) mg per g = 0.138 g, rounded down.
  assert.equal(strainMicroCutoff("natalensis"), 0.13);
  assert.equal(strainMicroCutoff("NSS"), 0.13);
  assert.equal(strainMicroCutoff("Penis Envy"), 0.11);
  assert.equal(strainMicroCutoff("Mak IND"), 0.09);
  assert.equal(strainMicroCutoff("Thai"), null, "weaker than usual: never above 0.2 g");
  assert.equal(strainMicroCutoff("cubensis"), null, "the middle cultivar's 0.25 g is above 0.2 g");
  assert.equal(strainMicroCutoff("Golden Teacher"), null);
  assert.deepEqual(microCutoff("Psilocybin Mushrooms", true, 0.25, "g", "natalensis"), { amount: 0.13, unit: "g" });
  assert.deepEqual(microCutoff("Psilocybin Mushrooms", true, 0.25, "g", "Golden Teacher"), { amount: 0.2, unit: "g" });
  assert.deepEqual(microCutoff("Truffles", true, null, "", "natalensis"), null, "mushroom strains only");
});

test("Stats uses the same strain microdoses (STRAIN_MICRODOSE in stats.rs)", () => {
  const rs = readFileSync(new URL("../../src-tauri/src/stats.rs", import.meta.url), "utf8");
  const start = rs.indexOf("pub const STRAIN_MICRODOSE");
  assert.ok(start >= 0, "STRAIN_MICRODOSE in stats.rs");
  const block = rs.slice(start, rs.indexOf("];", start));
  const got = [...block.matchAll(/\("([^"]+)", ([\d.]+)\)/g)].map((m) => [m[1], Number(m[2])]);
  assert.deepEqual(got, strainMicroTable(), "rebuild the table from strainMicroTable() in potency.ts");
});

test("plain cubensis reads as the middle of the cultivars measured side by side", () => {
  const t = CUBENSIS_TYPICAL;
  assert.equal(t.cultivars, 14);
  assert.deepEqual(t.psilocybin, { low: 5.12, high: 11.53, mean: 7.33 }, "quartiles of Sharchaton's Table 1 means");
  assert.equal(
    potencyNote("cubes"),
    "Cultivated P. cubensis has been measured at about 7.3 mg psilocybin per gram dried, half of 14 cultivars between 5.1 and 11.5, the weakest 2 and the strongest 19.6 (Sharchaton et al. 2026). Naming the cultivar gives a closer figure.",
  );
});

test("a powdered mushroom dose gets the powder note, a small whole one the cap and stem note", async () => {
  const { handlingNote, SMALL_DRIED_G } = await import("./potency.ts");
  assert.match(handlingNote("powdered", 0.15).text, /more like the last.*lose strength/s);
  assert.match(handlingNote("powdered", null).text, /freshly ground batch can be stronger/);
  for (const form of ["", "dried"]) {
    assert.match(handlingNote(form, 0.15).text, /mostly cap or mostly stem/, form);
    assert.equal(handlingNote(form, SMALL_DRIED_G), null, `${form} at ${SMALL_DRIED_G} g isn't small`);
    assert.equal(handlingNote(form, null), null, "no amount, no note");
    assert.equal(handlingNote(form, 0), null);
  }
  assert.equal(handlingNote("fresh", 0.15), null);
  assert.equal(handlingNote("edible", 0.15), null);
  // Each remembers its own "Got it": dismissing one doesn't hide the other.
  assert.notEqual(handlingNote("powdered", 0.1).key, handlingNote("dried", 0.1).key);
  for (const n of [handlingNote("powdered", 0.1), handlingNote("dried", 0.1)]) assert.doesNotMatch(n.text, /—/);
});
