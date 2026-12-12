<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  On a trip report: the plan the person said it was for, set beside what was
  logged (PlanCompare). Shows nothing unless they've linked one, from the plan
  (Plans.svelte, "How it went"). A plan never starts or changes a trip report;
  this only reads. Used by the desktop and the phone.
-->
<script lang="ts">
  import { listPlans, type ExperienceDetail, type Plan } from "$lib/api";
  import { planLabel } from "$lib/plan";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import PlanCompare from "$lib/PlanCompare.svelte";

  let { entry, heading = "h3" }: { entry: ExperienceDetail; heading?: "h2" | "h3" } = $props();

  let plan = $state<Plan | null>(null);
  $effect(() => {
    const id = entry.id;
    if (entry.kind !== "session" || entry.sitting) {
      plan = null;
      return;
    }
    let live = true;
    // Plans live on the computer; out of reach, there's simply nothing to show.
    listPlans()
      .then((all) => live && (plan = all.find((p) => p.experience_id === id) ?? null))
      .catch(() => live && (plan = null));
    return () => {
      live = false;
    };
  });
</script>

{#if plan}
  <section class="planned" aria-label="Planned ahead">
    <svelte:element this={heading} class="h">Planned ahead: {planLabel(plan, nameShown)}</svelte:element>
    <PlanCompare {plan} doses={entry.doses} showIntention={false} />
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
