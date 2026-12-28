// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
import { test } from "node:test";
import assert from "node:assert/strict";
import { belongsInLive, ownLive } from "./livereport.ts";

const at = (s) => Date.parse(s);
const e = (id, started_at, more = {}) => ({ id, kind: "session", started_at, ended_at: null, sitting: false, ...more });

test("your own live report is the latest one still open, never a sit or a note", () => {
  const list = [
    e(1, "2026-12-20T20:00:00Z"),
    e(2, "2026-12-26T20:00:00Z"),
    e(3, "2026-12-26T21:00:00Z", { sitting: true }),
    e(4, "2026-12-26T22:00:00Z", { kind: "note" }),
    e(5, "2026-12-26T23:00:00Z", { ended_at: "2026-12-26T23:00:00Z" }),
  ];
  assert.equal(ownLive(list).id, 2);
  assert.equal(ownLive(list.slice(2)), null);
});

test("a dose goes in the live report unless it's from well before it, or the report was never ended", () => {
  const live = e(1, "2026-12-26T20:00:00Z");
  const now = at("2026-12-26T23:00:00Z");
  assert.equal(belongsInLive(live, now, now), true);
  assert.equal(belongsInLive(live, at("2026-12-26T19:30:00Z"), now), true, "report started a bit late");
  assert.equal(belongsInLive(live, at("2026-12-26T02:00:00Z"), now), false, "last night's dose");
  assert.equal(belongsInLive(live, at("2026-12-28T23:00:00Z"), at("2026-12-28T23:00:00Z")), false, "left open for days");
  assert.equal(belongsInLive(live, NaN, now), false, "no time yet");
  assert.equal(belongsInLive(null, now, now), false);
});
