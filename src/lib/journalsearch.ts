// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * The journal's search box, on the desktop and the phone: an entry matches when
 * every word typed is somewhere in its title, its write-up or the names of the
 * substances logged in it. Parts of words count ("ket" finds ketamine), and
 * case and accents don't. An empty search matches everything.
 */

export interface SearchableEntry {
  title: string;
  notes: string;
  substances: string[];
}

const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export function searchEntries<E extends SearchableEntry>(entries: E[], query: string): E[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return entries;
  return entries.filter((e) => {
    const text = plain([e.title, e.notes, ...e.substances].join("\n"));
    return words.every((w) => text.includes(w));
  });
}
