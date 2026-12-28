// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Where a dose goes while a trip report is live. A dose logged from outside the
// report used to become an entry of its own without a word, so the evening ended
// up in pieces. Both screens now say where it's going, and start on the report.
import type { Experience } from "./api";

const HOUR = 3600_000;

/** Longer than this and the report is likely one nobody ended: it's still
 *  offered, but a dose doesn't go in it unless the person picks it. */
export const LIVE_HOURS = 24;
/** A dose this long before the report started still belongs with it (it was
 *  started a bit late). Earlier, and it's likely something else. */
export const LEAD_HOURS = 1;

type Entry = Pick<Experience, "id" | "kind" | "started_at" | "ended_at" | "sitting">;

/** Your own live trip report, the latest started. Never one you're sitting for:
 *  those doses are someone else's. */
export function ownLive<E extends Entry>(entries: E[]): E | null {
  return (
    entries
      .filter((e) => e.kind === "session" && !e.ended_at && !e.sitting)
      .sort((a, b) => Date.parse(b.started_at) - Date.parse(a.started_at))[0] ?? null
  );
}

/** Whether a dose taken at `at` (ms) starts out headed for the live report. Only
 *  the starting choice: the form shows it, and the person can switch. */
export function belongsInLive(live: Pick<Entry, "started_at"> | null, at: number, now = Date.now()): boolean {
  if (!live) return false;
  const start = Date.parse(live.started_at);
  if (!Number.isFinite(start) || !Number.isFinite(at)) return false;
  return now - start < LIVE_HOURS * HOUR && at >= start - LEAD_HOURS * HOUR;
}
