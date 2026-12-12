// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: what a dose works out to (dosedetail.ts), by the same rules as
// Stats (`measure` in stats.rs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { describeAmount, formIn, formsFor, inUnit, measure, withForm } from "./dosedetail.ts";

const M = "Psilocybin Mushrooms";

test("fresh mushrooms are about a tenth of their weight dried", () => {
  assert.deepEqual(measure(M, 3, "g", { form: "fresh" }), { amount: 0.3, unit: "g", approx: true });
  assert.deepEqual(measure(M, 2500, "mg", { form: "fresh" }), { amount: 0.25, unit: "g", approx: true });
  assert.equal(describeAmount(M, 3, "g", { form: "fresh" }), "3 g fresh (about 0.3 g dried)");
  // Dried (or not said) is just the weight.
  assert.deepEqual(measure(M, 1, "g", {}), { amount: 1, unit: "g", approx: false });
  assert.equal(describeAmount(M, 1, "g", { form: "dried" }), "1 g");
});

test("truffles are mg of psilocybin at a typical potency, fresh unless said", async () => {
  const { assumedRange, psilocybinTier } = await import("./dosedetail.ts");
  const fresh = measure("Magic truffles", 10, "g", {});
  assert.equal(fresh.amount, 10, "10 g fresh at 0.1%");
  assert.equal(fresh.compound, "psilocybin");
  assert.deepEqual(assumedRange(fresh), [6, 17]);
  assert.equal(psilocybinTier(fresh.amount), "moderate");
  assert.equal(measure("Philosopher's stones", 2, "g", { form: "dried" }).amount, 10, "dried at 0.5%");
  assert.equal(psilocybinTier(measure("truffles", 2, "g", { form: "fresh" }).amount), "microdose");
  assert.equal(psilocybinTier(measure("truffles", 3, "g", { form: "fresh" }).amount), "low", "over 2 mg since 2026-12-12");
  assert.equal(describeAmount("Magic truffles", 15, "g", { form: "fresh" }), "15 g fresh (about 15 mg psilocybin, at a typical 0.1%)");
  assert.equal(measure("Magic truffles", 20, "g", { form: "edible" }), null, "an edible is its estimate");
});

test("capsules with an amount each are that weight in all", () => {
  const caps = { per_unit: 0.45, per_unit_unit: "g", unit_label: "00 caps" };
  assert.deepEqual(measure(M, 2, "capsule", caps), { amount: 0.9, unit: "g", approx: false });
  assert.equal(describeAmount(M, 2, "capsule", caps), "2 × 00 caps, 0.45 g each (0.9 g)");
  assert.equal(
    describeAmount(M, 2, "capsule", { ...caps, form: "powdered" }),
    "2 × 00 caps, 0.45 g each, powdered (0.9 g)",
  );
  // Not sure how much is in each: nothing to compare.
  assert.equal(measure(M, 2, "capsule", {}), null);
  assert.equal(describeAmount(M, 2, "capsule", {}), "2 capsule");
});

test("an edible is its estimate, never converted between grams and psilocybin", () => {
  const g = { form: "edible", estimate: 1.5, estimate_unit: "g" };
  assert.deepEqual(measure(M, 2, "piece", g), { amount: 1.5, unit: "g", approx: true });
  assert.equal(describeAmount(M, 2, "piece", g), "2 piece edible (about 1.5 g dried mushroom)");
  const p = { form: "edible", estimate: 10, estimate_unit: "mg psilocybin" };
  assert.equal(measure(M, 2, "piece", p), null);
  assert.equal(describeAmount(M, 2, "piece", p), "2 piece edible (about 10 mg psilocybin)");
  assert.equal(measure(M, 20, "g", { form: "edible" }), null, "a weight of chocolate says nothing");
});

test("kratom extract and 7-OH are never read against leaf's ranges", () => {
  assert.deepEqual(measure("Kratom", 3, "g", { form: "leaf" }), { amount: 3, unit: "g", approx: false });
  assert.equal(measure("Kratom", 1, "g", { form: "extract" }), null);
  assert.equal(measure("Kratom", 15, "mg", { form: "7-oh" }), null);
  assert.equal(describeAmount("Kratom", 15, "mg", { form: "7-oh" }), "15 mg 7-OH product");
});

test("only mushrooms, truffles and kratom have forms", () => {
  assert.equal(formsFor("shrooms").length, 4);
  assert.equal(formsFor("Kratom").length, 3);
  assert.equal(formsFor("LSD").length, 0);
  assert.deepEqual(formsFor("San Pedro").map((f) => f.value), ["dried", "fresh"]);
});

test("a pasted dose line names its form only where the substance has one", () => {
  assert.equal(formIn(M, "2g fresh shrooms"), "fresh");
  assert.equal(formIn(M, "1.5g dried cubes"), "dried");
  assert.equal(formIn(M, "2 choc squares"), "edible");
  assert.equal(formIn(M, "2g in tea"), "", "tea is the mushroom's weight");
  assert.equal(formIn("Kratom", "15mg 7-OH tab"), "7-oh");
  assert.equal(formIn("Kratom", "1g extract"), "extract");
  assert.equal(formIn("LSD", "fresh tab"), "");
});

test("a form word in a pasted name comes out of the name", () => {
  assert.deepEqual(withForm("Fresh shrooms", "2g fresh shrooms"), { substance: "Shrooms", form: "fresh" });
  assert.deepEqual(withForm("Kratom extract", "3g kratom extract"), { substance: "Kratom", form: "extract" });
  assert.deepEqual(withForm(M, "1.5g dried mushrooms"), { substance: M, form: "dried" });
  assert.deepEqual(withForm("LSD", "1 tab"), { substance: "LSD", form: "" });
});

test("units of mass convert; nothing else does", () => {
  assert.equal(inUnit(600, "mg", "g"), 0.6);
  assert.equal(inUnit(1, "tab", "µg"), null);
  assert.equal(inUnit(1, "ml", "g"), null);
});

test("microdose cutoffs: the table, a psychedelic's threshold, or never", async () => {
  const { microCutoff } = await import("./dosedetail.ts");
  assert.deepEqual(microCutoff("LSD", true, 10, "µg"), { amount: 20, unit: "µg" });
  assert.deepEqual(microCutoff("shrooms", true, 0.25, "g"), { amount: 0.2, unit: "g" });
  assert.deepEqual(microCutoff("2C-E", true, 2, "mg"), { amount: 2, unit: "mg" });
  assert.deepEqual(microCutoff("4-AcO-DMT", true, 5, "mg"), { amount: 2, unit: "mg" }, "psilocybin's line, 2026-12-12");
  assert.deepEqual(microCutoff("DMT", true, 10, "mg"), { amount: 10, unit: "mg" }, "a very small hit");
  assert.equal(microCutoff("25I-NBOMe", true, 50, "µg"), null);
  assert.equal(microCutoff("Caffeine", false, 10, "mg"), null);
  assert.deepEqual(microCutoff("Mescaline", true, 100, "mg"), { amount: 50, unit: "mg" }, "owner's figure, 2026-12-01");
  assert.deepEqual(microCutoff("Golden Teacher mushrooms", false, null, ""), { amount: 0.2, unit: "g" }, "the table needs no reference");
});

test("cactus is its mescaline estimate or nothing, never its weight", async () => {
  const { isCactus } = await import("./dosedetail.ts");
  for (const n of ["San Pedro", "san pedro powder", "Huachuma", "Peruvian torch", "Peyote", "cactus"]) assert.ok(isCactus(n), n);
  for (const n of ["Mescaline", "Psilocybin mushrooms", "Prickly pear"]) assert.ok(!isCactus(n), n);
  assert.deepEqual(measure("San Pedro", 20, "g", { estimate: 150, estimate_unit: "mg mescaline" }), { amount: 150, unit: "mg", approx: true, compound: "mescaline" });
  assert.equal(describeAmount("San Pedro", 20, "g", { estimate: 150, estimate_unit: "mg mescaline" }), "20 g (about 150 mg mescaline)");
});

test("cactus without an estimate is read at a typical potency, never fresh", async () => {
  const { assumedRange } = await import("./dosedetail.ts");
  const m = measure("San Pedro", 1500, "mg", {});
  assert.equal(m.amount, 15, "1.5 g at a typical 1%");
  assert.ok(m.assumed);
  assert.deepEqual(assumedRange(m), [0.75, 70.5], "0.05% to 4.7%");
  assert.equal(measure("San Pedro", 20, "g", { estimate: 150, estimate_unit: "g" }).amount, 200, "a non-mescaline estimate is ignored");
  assert.equal(measure("Peyote", 2, "g", {}).amount, 60, "dried peyote at 3%");
  assert.equal(measure("San Pedro", 300, "g", { form: "fresh" }), null, "fresh cactus is mostly water");
  assert.equal(describeAmount("San Pedro", 1.5, "g", {}), "1.5 g (about 15 mg mescaline, at a typical 1%)");
});

test("a mushroom or truffle dose can say its strain, shown after the amount", async () => {
  const { hasStrain, strainSuggestions, detailOf } = await import("./dosedetail.ts");
  assert.ok(hasStrain(M) && hasStrain("shrooms") && hasStrain("Magic truffles"));
  assert.ok(!hasStrain("LSD") && !hasStrain("San Pedro") && !hasStrain("Kratom"));
  assert.equal(describeAmount(M, 3.5, "g", { strain: "Golden Teacher" }), "3.5 g, Golden Teacher");
  assert.equal(describeAmount(M, 3, "g", { form: "fresh", strain: " B+ " }), "3 g fresh (about 0.3 g dried), B+");
  assert.equal(describeAmount(M, 1, "g", { strain: "" }), "1 g", "no strain, nothing added");
  // It's a note, never a way to work the amount out.
  assert.deepEqual(measure(M, 2, "g", { strain: "Penis Envy" }), measure(M, 2, "g", {}));
  assert.equal(detailOf({ strain: "Penis Envy" }).strain, "Penis Envy");
  assert.equal(detailOf({}).strain, "");
  // Their own first, in a known strain's usual spelling, then well-known ones, each once.
  const got = strainSuggestions(M, ["Ecuador", "golden teacher", "Ghost", "natalensis"]);
  assert.deepEqual(got.slice(0, 4), ["Ecuador", "Golden Teacher", "Ghost", "Psilocybe natalensis"]);
  assert.ok(!got.includes("golden teacher"));
  assert.equal(got.filter((s) => /natalensis/i.test(s)).length, 1);
  assert.ok(strainSuggestions("Magic truffles").includes("Tampanensis"));
  assert.ok(!strainSuggestions("Magic truffles").includes("Golden Teacher"));
  assert.deepEqual(strainSuggestions("LSD", ["x"]), []);
});
