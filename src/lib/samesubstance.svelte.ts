// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
import { canonicalName } from "$lib/api";

/**
 * Whether two names mean the same substance, street names included ("acid" is
 * LSD), so a plan written one way and a dose logged the other still line up.
 * Call it while a component is being set up; `names` are looked up as they appear.
 */
export function sameSubstance(names: () => string[]): (a: string, b: string) => boolean {
  const canon = $state<Record<string, string>>({});
  const asked = new Set<string>();
  $effect(() => {
    for (const n of names()) {
      const k = n.trim().toLowerCase();
      if (!k || asked.has(k)) continue;
      asked.add(k);
      canonicalName(n)
        .then((c) => {
          if (c) canon[k] = c.trim().toLowerCase();
        })
        .catch(() => {});
    }
  });
  const key = (n: string) => canon[n.trim().toLowerCase()] ?? n.trim().toLowerCase();
  return (a, b) => key(a) === key(b);
}
