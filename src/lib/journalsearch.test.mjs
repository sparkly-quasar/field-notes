// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: which entries the journal's search box finds (journalsearch.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { searchEntries } from "./journalsearch.ts";

const entries = [
  { id: 1, title: "Night at the lake", notes: "Calm, warm, long sunrise.", substances: ["LSD", "Ketamine"] },
  { id: 2, title: "Café afternoon", notes: "", substances: ["Caffeine"] },
  { id: 3, title: "A plain note", notes: "Thinking about the lake again.", substances: [] },
];
const found = (q) => searchEntries(entries, q).map((e) => e.id);

test("finds by title, substance or write-up, in the journal's order", () => {
  assert.deepEqual(found("plain note"), [3]);
  assert.deepEqual(found("ketamine"), [1]);
  assert.deepEqual(found("sunrise"), [1]);
  assert.deepEqual(found("lake"), [1, 3]);
});

test("parts of words, any case, with or without accents", () => {
  assert.deepEqual(found("KET"), [1]);
  assert.deepEqual(found("cafe"), [2]);
  assert.deepEqual(found("CAFÉ"), [2]);
});

test("every word has to match, in any order and any field", () => {
  assert.deepEqual(found("lsd lake"), [1]);
  assert.deepEqual(found("lsd caffeine"), []);
});

test("an empty search finds everything", () => {
  assert.deepEqual(found(""), [1, 2, 3]);
  assert.deepEqual(found("   "), [1, 2, 3]);
});
