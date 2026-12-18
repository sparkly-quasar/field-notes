// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: the arcs chart's layout (arcchart.ts), shared by the screen and the PDFs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { arcChart, arcModel, lookupAll, namesFor } from "./arcchart.ts";

const range = (min, max) => ({ min, max });
const LSD = {
  name: "LSD", common_names: [], psychoactive: ["Psychedelic"], chemical: [], interactions: [],
  roas: [{
    name: "oral", units: "µg", threshold: 15, light: range(25, 75), common: range(75, 150), strong: range(150, 300), heavy: 300,
    onset: "20–40 minutes", come_up: "15–30 minutes", peak: "3–5 hours", offset: "3–5 hours",
    after_effects: "12–48 hours", total: "8–12 hours", half_life: null,
  }],
};
const T0 = Date.UTC(2026, 9, 3, 20, 0);
const dose = (substance_name, amount, unit, h) => ({
  id: 1, experience_id: 1, substance_id: null, substance_name, amount, unit, route: "oral",
  taken_at: new Date(T0 + h * 3_600_000).toISOString(), note: "",
});

test("every name is looked up once, Mescaline for cactus, and a failed lookup is null", async () => {
  const asked = [];
  const lookup = async (n) => {
    asked.push(n);
    if (n === "lsd") return LSD;
    if (n === "san pedro") throw new Error("offline");
    return null;
  };
  const doses = [dose("LSD", 100, "µg", 0), dose(" lsd ", 50, "µg", 2), dose("San Pedro", 20, "g", 1)];
  assert.deepEqual(namesFor(doses), ["LSD", "lsd", "San Pedro", "Mescaline"]);
  const infos = await lookupAll(doses, lookup);
  assert.deepEqual(asked.sort(), ["lsd", "mescaline", "san pedro"]);
  assert.deepEqual(infos, { lsd: LSD, "san pedro": null, mescaline: null });
});

test("a finished report's chart is drawn whole, with its moments on the line", () => {
  const doses = [dose("LSD", 100, "µg", 0), dose("Mystery", null, "", 1)];
  const { minute, series, drawn } = arcModel(doses, { lsd: LSD }, T0 + 12 * 3_600_000, true);
  assert.equal(drawn.length, 2);
  const moments = [{ id: 1, experience_id: 1, at: new Date(T0 + 3 * 3_600_000).toISOString(), note: "", mood: "", intensity: null }];
  const c = arcChart({ series, drawn, minute, past: true, width: 600, moments, colorFor: () => "", titleOf: (s) => s.name });
  assert.equal(c.W, 600);
  assert.equal(c.H, 260);
  const [lsd, mystery] = c.lines;
  assert.match(lsd.line, /^M[\d.]+,[\d.]+L/);
  assert.match(lsd.line, /^[MLZ\d.,-]+$/, "only M, L and Z, which the PDF reads");
  assert.ok(mystery.marker, "no timings: a marker, not left out");
  assert.equal(c.dots.length, 1);
  assert.ok(c.dots[0].y < c.base, "the moment sits on the line, above the baseline");
});
