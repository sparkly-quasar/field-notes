<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  A plan while its trip report is live: every planned dose, which ones have been
  logged, and a button on each of the rest that fills in the dose form. Filled
  in, never logged: a dose is logged when it's taken, by the person.

  The rule from Plan holds here too: inform, don't prescribe. It shows the
  person's own plan back to them. No countdown, no alert when a time comes up,
  and nothing marks a dose as late, missed or owed.
-->
<script lang="ts">
  import type { Dose, Plan, PlannedDose } from "$lib/api";
  import { offsetText, planProgress } from "$lib/plan";
  import { clockTime } from "$lib/clock";
  import { describeAmount } from "$lib/dosedetail";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import { sameSubstance } from "$lib/samesubstance.svelte";

  let { plan, doses, onTake }: { plan: Pick<Plan, "doses" | "limits">; doses: Dose[]; onTake: (d: PlannedDose) => void } = $props();

  const same = sameSubstance(() => [...plan.doses, ...doses].map((d) => d.substance_name));
  const steps = $derived(planProgress(plan, doses, same));
  const next = $derived(steps.findIndex((s) => !s.taken));
  const amount = (d: PlannedDose) => (d.amount == null ? "" : ` ${d.amount}${d.unit ? ` ${d.unit}` : ""}`);
</script>

{#if steps.length}
  <ol class="steps">
    {#each steps as s, i}
      <li class:done={!!s.taken}>
        <div class="what">
          <strong>{nameShown(s.planned.substance_name)}{amount(s.planned)}</strong>
          <span class="when">
            {#if s.taken}
              ✓ Logged {clockTime(s.taken.taken_at)}{s.taken.amount != null
                ? `, ${describeAmount(s.taken.substance_name, s.taken.amount, s.taken.unit, s.taken)}`
                : ""}
            {:else}
              Planned for {s.planned.offset_min === 0 ? "the start" : offsetText(s.planned.offset_min)}{s.at != null ? `, about ${clockTime(s.at)}` : ""}
            {/if}
          </span>
          {#if s.planned.note.trim() && !s.taken}<span class="note">{s.planned.note.trim()}</span>{/if}
        </div>
        {#if !s.taken}
          <button
            type="button"
            class:next={i === next}
            onclick={() => onTake(s.planned)}
            aria-label="I'm taking this now: {nameShown(s.planned.substance_name)}{amount(s.planned)}">I'm taking this now</button>
        {/if}
      </li>
    {/each}
  </ol>
{/if}
{#if plan.limits.trim()}
  <p class="limits"><span class="k">The limits you set:</span> {plan.limits.trim()}</p>
{/if}
{#if next >= 0}
  <p class="fine">The button fills in the dose for you to check and log. Skip anything you like.</p>
{/if}

<style>
  .steps { list-style: none; margin: 0.3rem 0 0; padding: 0; }
  li {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem 0.8rem;
    padding: 0.6rem 0; border-bottom: 1px solid var(--divider, var(--line, #444));
  }
  .what { display: grid; gap: 0.1rem; flex: 1 1 11rem; min-width: 0; overflow-wrap: anywhere; }
  .when, .note, .k, .fine { color: var(--text-2, var(--muted, #aaa)); }
  .when, .note { font-size: 0.9em; }
  .note { font-style: italic; }
  .done strong { font-weight: 500; }
  button {
    font: inherit; font-size: 0.92em; font-weight: 600; width: auto; min-height: 44px; margin: 0; padding: 0.4rem 1rem;
    border-radius: 999px; border: 1px solid var(--edge, var(--field-border, var(--line, #888)));
    background: transparent; color: inherit; cursor: pointer;
  }
  button.next { background: var(--accent); border-color: var(--accent); color: var(--accent-ink, var(--on-accent, #fff)); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .limits { margin: 0.6rem 0 0; }
  .fine { font-size: 0.85em; margin: 0.4rem 0 0; }
</style>
