// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * The sitter note: shown once per device, the first time a live trip report is
 * started as someone's sitter, and on request after that ("Sitting tips").
 *
 * The phone and the desktop show the same words from here. The note is about the
 * sitter's attention and the person's record, not about the app: tell them a
 * record exists, keep it unidentifying, stay off the phone, silence it.
 */

export const SITTER_NOTE_KEY = "fieldnotes.sitterNoteSeen";

export interface SitterPoint {
  head: string;
  body: string;
}

export const SITTER_POINTS: SitterPoint[] = [
  {
    head: "Tell them you're keeping a record.",
    body:
      "Before they take anything, say that you'll note dose times and a few moments. " +
      "It's kept for them: they can have a copy (Save as PDF), or it can go into " +
      "clinical notes, depending on the setting.",
  },
  {
    head: "Leave out who they are.",
    body:
      "No name, initials or contact details in the title, intention or notes. " +
      "What they took, when, and how it went is all the record needs.",
  },
  {
    head: "Stay off the phone.",
    body:
      "Log doses as they happen. For anything else, tap Mark moment and add the " +
      "words after. Keep notes to a few words, and the phone face down between them.",
  },
  {
    head: "Turn on Do Not Disturb.",
    body:
      "So nothing buzzes or lights up in the room. Field Notes can't switch it on " +
      "for you: it's in your phone's settings or control centre (and the laptop's, " +
      "if it's in the room).",
  },
];

export function sitterNoteSeen(): boolean {
  try {
    return localStorage.getItem(SITTER_NOTE_KEY) === "1";
  } catch {
    return false;
  }
}

export function markSitterNoteSeen(): void {
  try {
    localStorage.setItem(SITTER_NOTE_KEY, "1");
  } catch {}
}

/** Said wherever a sit is started or ticked, beside the title. */
export const SIT_PRIVACY_HINT =
  "Keep their name out of it: no name or initials in the title or notes. Left blank, the title takes the first substance logged.";

/** A moment marked in one tap, with its words still to come. */
export const isMarkOnly = (m: { note: string; mood: string; intensity: number | null }) =>
  !m.note.trim() && !m.mood && m.intensity == null;
