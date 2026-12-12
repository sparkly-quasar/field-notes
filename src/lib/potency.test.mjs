// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: published mushroom potency (potency.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { POTENCY_ROWS, SOURCES, potencyFor, potencyNote } from "./potency.ts";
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
  const nat = potencyFor("Psilocybe natalensis")[0];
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
    "Penis Envy has been measured at about 15 mg psilocybin per gram dried (Sharchaton et al. 2026, one lab grow).",
  );
  assert.equal(
    potencyNote("natalensis"),
    "Psilocybe natalensis has been measured at 6.2 to 13 mg psilocybin per gram dried (Windsor et al. 2025, 5 samples).",
  );
  assert.equal(potencyNote("wavy caps"), "Psilocybe cyanescens has been measured at 2.3 to 14 mg psilocybin per gram dried, across 2 studies.");
  assert.equal(potencyNote("Golden Teacher"), "");
});

test("measured cultivars are suggested after the well-known ones", () => {
  const s = strainSuggestions("Psilocybin Mushrooms");
  assert.ok(s.includes("Psilocybe natalensis") && !s.includes("Natalensis"));
  assert.ok(s.includes("Mak IND") && s.includes("Creeper"));
  assert.equal(s.filter((x) => x === "Penis Envy").length, 1, "each once");
  assert.ok(!strainSuggestions("Magic truffles").includes("Penis Envy"));
});
