<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  A plan set beside the trip report the person said it was for (plan.ts
  `compare`): per substance, what was planned and what was taken, and when.
  Facts only, worded as something to notice. No score, no "kept to plan", and
  no verdict on the limits: they're shown as the person wrote them, to read
  beside it. Shown on the plan (Plans.svelte) and on the trip report
  (PlanForEntry.svelte), on the desktop and the phone.
-->
<script lang="ts">
  import { canonicalName, type Dose, type Plan } from "$lib/api";
  import { compare } from "$lib/plan";
  import { shown as nameShown } from "$lib/discreet.svelte";

  let { plan, doses, showIntention = true }: { plan: Pick<Plan, "starts_at" | "doses" | "limits" | "intention">; doses: Dose[]; showIntention?: boolean } = $props();

  // Street names mean the substance ("acid" is LSD), so a plan written one way
  // and a dose logged the other still line up.
  let canon = $state<Record<string, string>>({});
  $effect(() => {
    const names = [...plan.doses.map((d) => d.substance_name), ...doses.map((d) => d.substance_name)];
    for (const n of names) {
      const k = n.trim().toLowerCase();
      if (!k || k in canon) continue;
      canon[k] = k;
      canonicalName(n)
        .then((c) => {
          if (c) canon[k] = c.trim().toLowerCase();
        })
        .catch(() => {});
    }
  });
  const key = (n: string) => canon[n.trim().toLowerCase()] ?? n.trim().toLowerCase();
  const result = $derived(compare(plan, doses, (a, b) => key(a) === key(b)));
</script>

<div class="cmp">
  {#if showIntention && plan.intention.trim()}
    <p class="said"><span class="k">You set out to:</span> {plan.intention.trim()}</p>
  {/if}
  {#if result.rows.length}
    <table>
      <thead>
        <tr><th scope="col">Substance</th><th scope="col">Planned</th><th scope="col">Taken</th></tr>
      </thead>
      <tbody>
        {#each result.rows as r}
          <tr>
            <th scope="row">{nameShown(r.name)}</th>
            <td class:none={r.only === "taken"}>{r.only === "taken" ? "not on the plan" : r.planned}</td>
            <td class:none={r.only === "planned"}>{r.only === "planned" ? "not taken" : r.taken}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if result.plannedSpan || result.takenSpan}
    <p class="when">
      {#if result.plannedSpan}Planned: {result.plannedSpan}.{/if}
      {#if result.takenSpan}Taken: {result.takenSpan}.{:else}Nothing was logged in this trip report.{/if}
    </p>
  {/if}
  {#if plan.limits.trim()}
    <p class="said"><span class="k">The limits you set:</span> {plan.limits.trim()}</p>
  {/if}
  <p class="fine">Something to notice, not a score.</p>
</div>

<style>
  .cmp {
    --c-muted: var(--text-2, var(--muted, #aaa));
    --c-line: var(--divider, var(--line, #444));
    font-size: 0.95em;
  }
  table { width: 100%; border-collapse: collapse; margin: 0.4rem 0; font-variant-numeric: tabular-nums; }
  th, td { text-align: left; padding: 0.4rem 0.5rem 0.4rem 0; border-bottom: 1px solid var(--c-line); vertical-align: top; }
  thead th { font-size: 0.82em; color: var(--c-muted); font-weight: 600; }
  tbody th { font-weight: 600; }
  td.none { color: var(--c-muted); font-style: italic; }
  .said { margin: 0.4rem 0; }
  .k { color: var(--c-muted); }
  .when { margin: 0.4rem 0; color: var(--c-muted); }
  .fine { font-size: 0.85em; color: var(--c-muted); margin: 0.4rem 0 0; }
</style>
