<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Insights: the last four weeks at a glance, at the top of Stats on both pages.
  Counted from doses, times and drug classes only ($lib/insights.ts, and
  insights.rs for overlaps); nothing written in an entry is read. Descriptive
  like every Stats card: no scores, no good or bad colouring, never an alert.
  Uses the Stats page's --st-* tokens, which it sits inside.
-->
<script lang="ts">
  import type { UsageStats } from "$lib/api";
  import { hiding, shown as nameShown } from "$lib/discreet.svelte";
  import { FAMILY_LABEL } from "$lib/stats";
  import { WINDOW, activeDays, classDays, dosesOf, experienceDays, overlapRows, upAndDownDays } from "$lib/insights";

  let {
    data,
    label,
    onPick,
    onOpen,
    onCheck,
  }: {
    /** Stats covering at least the last eight weeks. */
    data: UsageStats;
    /** A substance key as shown (discreet mode included). */
    label: (key: string) => string;
    /** Narrow Stats to one substance. */
    onPick?: (key: string) => void;
    onOpen?: (experienceId: number) => void;
    onCheck?: (names: string[]) => void;
  } = $props();

  const now = Date.now();
  const doses = $derived(dosesOf(data));
  const active = $derived(activeDays(doses, now));
  const classes = $derived(classDays(doses, now));
  const loop = $derived(upAndDownDays(doses, now));
  const split = $derived(experienceDays(doses, now));
  const overlaps = $derived(overlapRows(data.overlaps ?? [], now));
  const worth = $derived(data.substances.filter((s) => s.notes?.length));

  const plural = (n: number, w: string) => `${n} ${n === 1 ? w : `${w}s`}`;
  const sevLabel = (s: string) => (s === "danger" ? "Higher risk" : "Use care");
  const fmtDay = (t: number) => new Date(t).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  function trendText(r: { lately: number; before: number; trend: string }): string {
    if (r.trend === "up") return `up from ${r.before}`;
    if (r.trend === "down") return r.lately ? `down from ${r.before}` : `none, down from ${r.before}`;
    return "";
  }
</script>

<section class="insights" aria-labelledby="insights-h">
  <h3 id="insights-h">The last four weeks</h3>
  {#if active < 3}
    <p class="note">Not enough logged in the last {WINDOW} days to say much yet.</p>
  {:else}
    <p class="lead">You logged something on <strong>{active} of the last {WINDOW} days</strong>.</p>

    <h4>Days with each drug class</h4>
    <ul class="rows">
      {#each classes as r (r.family)}
        <li>
          <span class="lbl">{FAMILY_LABEL[r.family] ?? r.family}</span>
          <span class="track"><span class="fill" style:width={`${(r.lately / WINDOW) * 100}%`}></span></span>
          <span class="n">{r.lately}</span>
          {#if r.trend !== "same"}<span class="moved">{trendText(r)}</span>{/if}
        </li>
      {/each}
    </ul>
    <p class="note">Each class counts once a day however many doses. "Up" or "down" compares with the {WINDOW} days before, and only when the change is clear.</p>

    {#if loop >= 3}
      <h4>Up by day, down by night</h4>
      <p>On <strong>{plural(loop, "day")}</strong>, a stimulant (not counting coffee) in the daytime and a sedative, drink or opioid in the evening.</p>
    {/if}

    <h4>Experiences and everything else</h4>
    <p>
      {#if split.experience}
        <strong>{plural(split.experience, "day")}</strong> with a psychedelic, entactogen or dissociative;
        <strong>{split.other}</strong> with only other things.
      {:else}
        No psychedelic, entactogen or dissociative in these {WINDOW} days; everything logged was something else.
      {/if}
    </p>

    {#if overlaps.length && !hiding()}
      <h4>Taken close enough to overlap</h4>
      <p class="note">The interaction checker's view of doses that were active together, including ones logged as separate entries. It knows only some combinations, so one missing here isn't an all-clear.</p>
      <ul class="pairs">
        {#each overlaps as o (o.a + "|" + o.b)}
          <li>
            <div>
              <span class="pair">{nameShown(o.a)} + {nameShown(o.b)}</span>
              <span class="cap sub">{sevLabel(o.severity)} · {plural(o.days, "day")}, last {fmtDay(o.last)}</span>
              <span class="cap sub msg">{o.message}</span>
            </div>
            <span class="acts">
              {#if onOpen}<button class="link" onclick={() => onOpen?.(o.experienceIds[o.experienceIds.length - 1])}>Open</button>{/if}
              {#if onCheck}<button class="link" onclick={() => onCheck?.([o.a, o.b])}>Check</button>{/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}

    {#if worth.length && !hiding()}
      <h4>Worth knowing about</h4>
      <p class="note">These have a dependence or withdrawal note on their own page.</p>
      <div class="chips">
        {#each worth as s (s.key)}
          <button onclick={() => onPick?.(s.key)}>{label(s.key)}</button>
        {/each}
      </div>
    {/if}

    <p class="note foot">Worked out from doses, times and drug classes only; nothing you write is read. Routine and as-needed doses count here, unlike Trends.</p>
  {/if}
</section>

<style>
  .insights { background: var(--st-surface); border: 1px solid var(--st-line); border-radius: 14px; padding: 1rem; margin-bottom: 0.8rem; min-width: 0; }
  h3 { margin: 0 0 0.5rem; font-size: 1rem; }
  h4 { margin: 0.9rem 0 0.35rem; font-size: 0.85rem; color: var(--st-muted); font-weight: 500; }
  p { margin: 0.3rem 0; font-size: 0.92rem; }
  .lead { font-size: 1rem; }
  .note { color: var(--st-muted); font-size: 0.85rem; }
  .foot { margin-top: 0.9rem; }
  .cap { color: var(--st-muted); font-size: 0.8rem; }
  .cap.sub { display: block; }
  .msg { margin-top: 0.15rem; }
  .rows, .pairs { list-style: none; margin: 0; padding: 0; }
  .rows li { display: grid; grid-template-columns: 7rem 1fr 2rem minmax(0, auto); gap: 0.5rem; align-items: center; font-size: 0.9rem; padding: 0.2rem 0; }
  .lbl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { height: 8px; background: var(--st-line); border-radius: 4px; overflow: hidden; }
  .fill { display: block; height: 100%; background: var(--st-accent); border-radius: 4px; }
  .n { color: var(--st-muted); font-variant-numeric: tabular-nums; text-align: right; font-size: 0.85rem; }
  .moved { color: var(--st-muted); font-size: 0.8rem; white-space: nowrap; }
  .pairs li { display: flex; gap: 0.6rem; align-items: flex-start; justify-content: space-between; padding: 0.45rem 0; border-bottom: 1px solid var(--st-line); font-size: 0.92rem; }
  .pair { font-weight: 500; }
  .acts { display: flex; gap: 0.6rem; flex-shrink: 0; }
  .link { background: none; border: 0; color: var(--st-accent); font: inherit; font-size: 0.9rem; padding: 0.3rem 0; min-height: 36px; cursor: pointer; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .chips button { background: var(--st-surface); border: 1px solid var(--st-line); color: var(--st-text); border-radius: 999px; padding: 0.4rem 0.85rem; min-height: 40px; font: inherit; font-size: 0.9rem; cursor: pointer; }
  @media (max-width: 480px) {
    .rows li { grid-template-columns: 6rem 1fr 1.6rem; }
    .moved { grid-column: 1 / -1; padding-left: 6.5rem; }
  }
</style>
