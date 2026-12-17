// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * Sharing a trip report, and a sitter's handoff (sharing.rs): the words and the
 * small decisions the phone and the computer share, so the two can't drift.
 */
import type { ExperienceDetail, SentShare, ShareKind, SharePicks } from "./api";

/** A report starts with everything but doses ticked; a handoff with all of it.
 *  The rating stays with the sitter: how it went is the person's to say. */
export function defaultPicks(kind: ShareKind): SharePicks {
  return kind === "report"
    ? { intention: true, moments: true, writeup: true, rating: true, doses: false }
    : { intention: true, moments: true, writeup: true, rating: false, doses: true };
}

/** Which picks this entry has anything for, so the screen offers only those. */
export function offered(e: ExperienceDetail, kind: ShareKind): (keyof SharePicks)[] {
  const out: (keyof SharePicks)[] = [];
  if (e.intention.trim() || e.setting.trim()) out.push("intention");
  if (e.timeline.length) out.push("moments");
  if (e.notes.trim()) out.push("writeup");
  if (kind === "report" && e.rating != null) out.push("rating");
  if (e.doses.length) out.push("doses");
  return out;
}

export function pickLabel(k: keyof SharePicks, e: ExperienceDetail, kind: ShareKind): string {
  switch (k) {
    case "intention":
      return "Intention and setting";
    case "moments":
      return `Moments (${e.timeline.length})`;
    case "writeup":
      return kind === "handoff" ? "Your notes" : "Write-up";
    case "rating":
      return `Rating (${e.rating}/10)`;
    case "doses":
      return kind === "handoff" ? `Their doses (${e.doses.length})` : `Doses and amounts (${e.doses.length})`;
  }
}

/** Whether `e` can go as `kind` at all: finished, and a sit only as a handoff. */
export function canShare(e: ExperienceDetail, kind: ShareKind): boolean {
  return e.kind === "session" && !!e.ended_at && (kind === "handoff") === !!e.sitting;
}

export const EXPIRY_CHOICES: { days: number | null; label: string }[] = [
  { days: null, label: "Keep it" },
  { days: 1, label: "1 day" },
  { days: 7, label: "1 week" },
  { days: 30, label: "30 days" },
];

export function expiryWords(days: number | null): string {
  return days === 1 ? "1 day" : days === 7 ? "1 week" : days === 30 ? "30 days" : `${days} days`;
}

/** Said to the sender whenever an expiry is chosen. Honest about what it can't do. */
export const EXPIRY_HONESTY =
  "It disappears from their Field Notes on that day. It can't stop them copying, screenshotting or photographing it while it's there.";

/** Said once per share, before it's sent. */
export const namedLine = (name: string) => `Anyone named in this will be visible to ${name}.`;

/** The newest thing sent of this entry to this person decides how it stands. */
export function sentTo(sent: SentShare[], experienceId: number, to: number, kind: ShareKind): SentShare | undefined {
  return sent
    .filter((s) => s.experience_id === experienceId && s.to === to && s.kind === kind)
    .sort((a, b) => (a.sent_at < b.sent_at ? 1 : a.sent_at > b.sent_at ? -1 : b.id - a.id))[0];
}

export function statusWords(s: SentShare): string {
  switch (s.status) {
    case "waiting":
      return "Waiting for them to accept";
    case "accepted":
      return s.kind === "handoff" ? "Added to their journal" : "Accepted";
    case "declined":
      return "Declined";
    case "not_delivered":
      return "Not delivered: the server restarted before they answered. Send again?";
  }
}

/** "Disappears in 3 days", "Disappears in 5 hours", for one already accepted. */
export function untilWords(expiresAt: string, now = Date.now()): string {
  const ms = Date.parse(expiresAt) - now;
  if (!(ms > 0)) return "Disappearing now";
  const h = Math.ceil(ms / 3_600_000);
  if (h < 48) return `Disappears in ${h} ${h === 1 ? "hour" : "hours"}`;
  const d = Math.round(ms / 86_400_000);
  return `Disappears in ${d} days`;
}
