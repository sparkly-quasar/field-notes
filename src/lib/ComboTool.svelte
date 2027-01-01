<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  A named combination ("the Borax combo"): its provenance stated plainly, a
  choice per slot, and an intensity slider that scales the community recipe's
  own figures and plots the stack on the active-arcs chart against each part's
  dose-reference tiers. It is a map of a recipe people already follow, not a
  protocol Field Notes endorses: every figure here is the recipe's, shown
  against the reference so an intensity that pushes a part into a strong or heavy
  dose is visible, not hidden behind a number.

  The dose reference and the interaction check both come from core (the same
  answers on the desktop and the phone). Nothing here computes a warning itself.
-->
<script lang="ts">
  import {
    pwLookup,
    recipeAmount,
    type Combo,
    type Dose,
    type PwInfo,
  } from "$lib/api";
  import { routeFor, tierOf, type Tier } from "$lib/arcs";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import ActiveArcs from "$lib/ActiveArcs.svelte";

  let {
    combo,
    now = Date.now(),
    lookup = pwLookup,
    onCheck,
  }: {
    combo: Combo;
    now?: number;
    lookup?: (name: string) => Promise<PwInfo | null>;
    /** Put the chosen parts into the combination checker. */
    onCheck?: (names: string[]) => void;
  } = $props();

  const defaultChoice = (s: Combo["slots"][number]) => Math.max(0, s.options.findIndex((o) => o.default));
  // One chosen option index per slot. Reset when the combination changes, so a
  // different combo doesn't inherit the last one's picks.
  let chosen = $state<number[]>([]);
  let forCombo = "";
  $effect(() => {
    if (combo.name !== forCombo) {
      forCombo = combo.name;
      chosen = combo.slots.map(defaultChoice);
    }
  });
  // The recipe's 0..10 scale. A slider to read the graph against, not a dose to
  // reach for: it starts low on purpose.
  let intensity = $state(4);

  // Before the reset effect runs on first render, fall back to each slot's default.
  const picks = $derived(combo.slots.map((s, i) => s.options[chosen[i] ?? defaultChoice(s)]));

  // Reference entry for each chosen part, looked up once it's chosen.
  let infos = $state<Record<string, PwInfo | null>>({});
  $effect(() => {
    for (const p of picks) {
      if (!(p.name in infos)) {
        infos[p.name] = null;
        lookup(p.name).then((info) => (infos[p.name] = info));
      }
    }
  });

  const TIER_LABEL: Record<Tier, string> = {
    threshold: "threshold",
    light: "light",
    common: "common",
    strong: "strong",
    heavy: "heavy",
  };

  interface Part {
    name: string;
    role: string;
    note: string;
    /** The recipe's figure at this intensity, or null when it gives none. */
    mg: number | null;
    unit: string;
    tier: Tier | null;
    /** Pushed past a common dose at this intensity. */
    heavy: boolean;
  }

  const parts = $derived<Part[]>(
    picks.map((p, i) => {
      const mg = recipeAmount(p.recipe, intensity);
      const roa = routeFor(infos[p.name] ?? null, "oral");
      const tier = mg != null && roa ? tierOf(roa, mg) : null;
      return {
        name: p.name,
        role: combo.slots[i].label,
        note: p.note,
        mg,
        unit: p.recipe?.unit ?? "mg",
        tier,
        heavy: tier === "strong" || tier === "heavy",
      };
    }),
  );

  // Only parts the recipe gives a figure for are plotted: a part with no figure
  // (an amphetamine the recipe doesn't dose) isn't given an invented amount.
  const plotted = $derived<Dose[]>(
    parts
      .filter((p) => p.mg != null)
      .map((p, i) => ({
        id: -1 - i,
        experience_id: 0,
        substance_id: null,
        substance_name: p.name,
        amount: p.mg,
        unit: p.unit,
        route: "oral",
        taken_at: new Date(now).toISOString(),
        note: "",
      })),
  );

  const names = $derived(picks.map((p) => p.name));
  const anyHeavy = $derived(parts.some((p) => p.heavy));
  const anyNoFigure = $derived(parts.some((p) => p.mg == null));
</script>

<section class="combo">
  <h2>{combo.name}</h2>
  <p class="summary">{combo.summary}</p>

  <p class="provenance" role="note">{combo.provenance}</p>

  <div class="slots">
    {#each combo.slots as slot, i}
      <div class="slot">
        <span class="role">{slot.label}</span>
        {#if slot.options.length > 1}
          <div class="opts" role="radiogroup" aria-label={slot.label}>
            {#each slot.options as opt, j}
              <button
                type="button"
                role="radio"
                aria-checked={chosen[i] === j}
                class:on={chosen[i] === j}
                onclick={() => (chosen[i] = j)}
              >
                {nameShown(opt.name)}
              </button>
            {/each}
          </div>
        {:else}
          <span class="only">{nameShown(slot.options[0].name)}</span>
        {/if}
      </div>
    {/each}
  </div>

  <label class="intensity">
    <span>Recipe intensity <span class="k">{intensity.toFixed(1)}</span> / 10</span>
    <input type="range" min="0" max="10" step="0.5" bind:value={intensity} />
    <span class="hint">The recipe's own scale. It moves the figures below so you can see where each part lands against its reference range; it is not a target.</span>
  </label>

  <ul class="parts">
    {#each parts as p}
      <li class:heavy={p.heavy}>
        <span class="pname">{nameShown(p.name)}</span>
        <span class="prole">{p.role}</span>
        {#if p.mg != null}
          <span class="dose">
            ≈ {Number.isInteger(p.mg) ? p.mg : p.mg.toFixed(1)} {p.unit}
            {#if p.tier}<span class="tier {p.tier}">({TIER_LABEL[p.tier]})</span>{/if}
          </span>
        {:else}
          <span class="dose none">no recipe figure</span>
        {/if}
        <span class="pnote">{p.note}</span>
      </li>
    {/each}
  </ul>

  {#if anyHeavy}
    <p class="banner caution" role="status">
      At this intensity, a part lands in the strong-to-heavy range of its own reference. The recipe is built to stay light; this is past that.
    </p>
  {/if}
  {#if anyNoFigure}
    <p class="muted small">
      A chosen part has no figure because the recipe gives none for it. Read it against its reference range in Look up, and keep it to a light stimulant dose.
    </p>
  {/if}

  {#if plotted.length}
    <ActiveArcs doses={plotted} {now} {lookup} compact={false} past planned />
  {/if}

  {#if onCheck}
    <button class="primary" type="button" onclick={() => onCheck?.(names)}>
      Check these together
    </button>
  {/if}

  <p class="muted small foot">
    A map of a community recipe, not medical advice or a protocol Field Notes
    endorses. Figures are the recipe's own, shown against the dose reference.
  </p>
</section>

<style>
  .combo {
    --c-border: var(--field-border, var(--line, var(--border, #555)));
    --c-muted: var(--text-2, var(--muted, #999));
    --c-accent: var(--note, var(--accent, #6ea8fe));
    --c-caution: var(--caution, #b7791f);
    --c-danger: var(--danger, #c0392b);
    margin: 0.5rem 0;
  }
  h2 { font-size: 1.1em; margin: 0 0 0.2rem; }
  .summary { margin: 0 0 0.6rem; }
  .provenance {
    border: 1px solid var(--c-border);
    border-left: 3px solid var(--c-accent);
    border-radius: 8px;
    padding: 0.55rem 0.7rem;
    font-size: 0.9em;
    line-height: 1.5;
    color: var(--c-muted);
    margin: 0 0 0.8rem;
  }
  .slots { display: flex; flex-direction: column; gap: 0.6rem; margin-bottom: 0.9rem; }
  .slot { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .role { font-weight: 600; min-width: 9rem; }
  .only { color: var(--c-muted); }
  .opts { display: flex; flex-wrap: wrap; gap: 0.35rem; }
  .opts button {
    border: 1px solid var(--c-border); background: transparent; color: inherit;
    border-radius: 999px; padding: 0.3rem 0.7rem; min-height: 40px; cursor: pointer; font: inherit;
  }
  .opts button.on { border-color: var(--c-accent); color: var(--c-accent); font-weight: 600; }
  .intensity { display: flex; flex-direction: column; gap: 0.3rem; margin-bottom: 0.9rem; }
  .intensity input { width: 100%; }
  .k { font-variant-numeric: tabular-nums; font-weight: 700; color: var(--c-accent); }
  .hint { font-size: 0.82em; color: var(--c-muted); line-height: 1.4; }
  .parts { list-style: none; padding: 0; margin: 0 0 0.8rem; display: flex; flex-direction: column; gap: 0.35rem; }
  .parts li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.1rem 0.6rem;
    border: 1px solid var(--c-border); border-radius: 10px; padding: 0.5rem 0.7rem;
  }
  .parts li.heavy { border-color: var(--c-caution); }
  .pname { font-weight: 600; }
  .prole { grid-row: 2; color: var(--c-muted); font-size: 0.85em; }
  .dose { grid-row: 1; grid-column: 2; text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .dose.none { color: var(--c-muted); font-style: italic; }
  .pnote { grid-column: 1 / -1; grid-row: 3; color: var(--c-muted); font-size: 0.85em; line-height: 1.4; }
  .tier { font-size: 0.85em; color: var(--c-muted); }
  .tier.strong, .tier.heavy { color: var(--c-caution); font-weight: 600; }
  .banner { border-radius: 8px; padding: 0.5rem 0.7rem; font-size: 0.9em; margin: 0 0 0.6rem; }
  .banner.caution { border: 1px solid var(--c-caution); color: var(--c-caution); }
  .muted { color: var(--c-muted); }
  .small { font-size: 0.85em; line-height: 1.45; }
  .foot { margin-top: 0.6rem; }
  .primary { min-height: 44px; }
</style>
