<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  On a trip report: the plan the person said it was for. While the report is
  live, its doses with a button to log each as it's taken (PlanLive); once it's
  ended, set beside what was logged (PlanCompare). Shows nothing unless they've
  linked one, from the plan (Plans.svelte: "Start trip report", "Use it with
  the live trip report" or "How it went"). This only reads. Used by the desktop
  and the phone.
-->
<script lang="ts">
  import { listPlans, type ExperienceDetail, type Plan, type PlannedDose } from "$lib/api";
  import { planLabel } from "$lib/plan";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import PlanCompare from "$lib/PlanCompare.svelte";
  import PlanLive from "$lib/PlanLive.svelte";

  let {
    entry,
    heading = "h3",
    onTake,
  }: {
    entry: ExperienceDetail;
    heading?: "h2" | "h3";
    /** "I'm taking this now" on a planned dose: the page fills in its dose form. */
    onTake?: (d: PlannedDose) => void;
  } = $props();

  let plan = $state<Plan | null>(null);
  const live = $derived(!entry.ended_at);
  $effect(() => {
    const id = entry.id;
    if (entry.kind !== "session" || entry.sitting) {
      plan = null;
      return;
    }
    let current = true;
    // Plans live on the computer; out of reach, there's simply nothing to show.
    listPlans()
      .then((all) => current && (plan = all.find((p) => p.experience_id === id) ?? null))
      .catch(() => current && (plan = null));
    return () => {
      current = false;
    };
  });
</script>

{#if plan}
  <section class="planned" aria-label={live ? "Your plan" : "Planned ahead"}>
    <svelte:element this={heading} class="h">{live ? "Your plan" : "Planned ahead"}: {planLabel(plan, nameShown)}</svelte:element>
    {#if live && onTake}
      <PlanLive {plan} doses={entry.doses} {onTake} />
    {:else}
      <PlanCompare {plan} doses={entry.doses} showIntention={false} />
    {/if}
  </section>
{/if}

<style>
  .planned {
    border: 1px solid var(--field-border, var(--line, #555));
    border-radius: 12px;
    padding: 0.6rem 0.8rem;
    margin: 0.8rem 0;
  }
  .h { font-size: 1em; margin: 0 0 0.2rem; }
</style>
