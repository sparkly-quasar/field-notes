// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: sharing a trip report and a sitter's handoff (sharing.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { canShare, defaultPicks, offered, sentTo, statusWords, untilWords } from "./sharing.ts";

const entry = (over = {}) => ({
  id: 7, kind: "session", title: "Forest", intention: "", setting: "", notes: "", rating: null,
  started_at: "2026-12-01T20:00:00Z", ended_at: "2026-12-02T02:00:00Z", created_at: "", sitting: false,
  doses: [], timeline: [], ...over,
});

test("doses are left out of a report by default and ticked in a handoff", () => {
  assert.equal(defaultPicks("report").doses, false);
  assert.equal(defaultPicks("handoff").doses, true);
  assert.equal(defaultPicks("handoff").rating, false, "the rating stays with the sitter");
});

test("only what the entry has is offered, and never a sitter's rating", () => {
  assert.deepEqual(offered(entry(), "report"), []);
  const full = entry({ setting: "Cabin", notes: "x", rating: 8, doses: [{}], timeline: [{}] });
  assert.deepEqual(offered(full, "report"), ["intention", "moments", "writeup", "rating", "doses"]);
  assert.deepEqual(offered(full, "handoff"), ["intention", "moments", "writeup", "doses"]);
});

test("a finished report is shared, a finished sit is handed over, nothing live goes", () => {
  assert.ok(canShare(entry(), "report") && !canShare(entry(), "handoff"));
  assert.ok(canShare(entry({ sitting: true }), "handoff") && !canShare(entry({ sitting: true }), "report"));
  assert.ok(!canShare(entry({ ended_at: null }), "report"));
  assert.ok(!canShare(entry({ kind: "note" }), "report"));
});

test("the newest send to someone decides, per entry and kind", () => {
  const s = (id, to, status, sent_at, kind = "report", experience_id = 7) => ({ id, to, status, sent_at, kind, experience_id });
  const sent = [s(1, 2, "declined", "2026-12-10T00:00:00Z"), s(2, 2, "waiting", "2026-12-11T00:00:00Z"), s(3, 2, "accepted", "2026-12-12T00:00:00Z", "handoff")];
  assert.equal(sentTo(sent, 7, 2, "report").id, 2);
  assert.equal(sentTo(sent, 7, 2, "handoff").status, "accepted");
  assert.equal(sentTo(sent, 8, 2, "report"), undefined);
  assert.match(statusWords(s(4, 2, "not_delivered", "")), /Send again/);
});

test("how long until it disappears", () => {
  const now = Date.parse("2026-12-15T12:00:00Z");
  assert.equal(untilWords("2026-12-15T13:00:00Z", now), "Disappears in 1 hour");
  assert.equal(untilWords("2026-12-16T12:00:00Z", now), "Disappears in 24 hours");
  assert.equal(untilWords("2026-12-22T12:00:00Z", now), "Disappears in 7 days");
  assert.equal(untilWords("2026-12-15T11:00:00Z", now), "Disappearing now");
});
