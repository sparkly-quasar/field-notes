<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  A trip report as it travels (sharing.rs): the sender's preview, the
  recipient's review before accepting, and a report kept under Shared with me.
  The same component for all three, so the preview is what arrives.
-->
<script lang="ts">
  import type { SharedReport } from "$lib/api";
  import { describeAmount } from "$lib/dosedetail";
  import { clockTime } from "$lib/clock";
  import { shown } from "$lib/discreet.svelte";

  let { report, notesLabel = "Write-up" }: { report: SharedReport; notesLabel?: string } = $props();

  const day = (iso: string) =>
    new Date(iso).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short", year: "numeric" });
  const when = $derived.by(() => {
    const s = report.started_at;
    const e = report.ended_at;
    if (!e) return `${day(s)}, ${clockTime(s)}`;
    return `${day(s)}, ${clockTime(s)} to ${day(e) === day(s) ? "" : `${day(e)}, `}${clockTime(e)}`;
  });

  type Item = { at: string; dose?: NonNullable<SharedReport["doses"]>[number]; moment?: NonNullable<SharedReport["moments"]>[number] };
  const items = $derived<Item[]>(
    [
      ...(report.doses ?? []).map((d) => ({ at: d.taken_at, dose: d })),
      ...(report.moments ?? []).map((m) => ({ at: m.at, moment: m })),
    ].sort((a, b) => Date.parse(a.at) - Date.parse(b.at)),
  );
  const multiDay = $derived(new Set(items.map((i) => day(i.at))).size > 1);
</script>

<div class="shared-report">
  <h3 class="title">{report.title || "Trip report"}</h3>
  <p class="muted">{when}{report.rating != null ? ` · Rated ${report.rating}/10` : ""}</p>

  {#if report.intention || report.setting}
    <dl>
      {#if report.intention}<dt>Intention</dt><dd>{report.intention}</dd>{/if}
      {#if report.setting}<dt>Setting</dt><dd>{report.setting}</dd>{/if}
    </dl>
  {/if}

  {#if items.length}
    <p class="h">{report.moments && report.doses ? "Timeline" : report.doses ? "Doses" : "Moments"}</p>
    <ul class="timeline">
      {#each items as it, i (i)}
        <li>
          <span class="at">{multiDay ? `${day(it.at)}, ` : ""}{clockTime(it.at)}</span>
          {#if it.dose}
            {@const d = it.dose}
            <span>
              <strong>{shown(d.substance_name)}</strong>{d.amount != null ? ` · ${describeAmount(d.substance_name, d.amount, d.unit, d)}` : ""}{d.route ? ` · ${d.route}` : ""}
              {#if d.note.trim()}<span class="muted"> · {d.note.trim()}</span>{/if}
            </span>
          {:else if it.moment}
            {@const m = it.moment}
            <span>
              {m.note.trim() || "Moment marked"}
              {#if m.mood || m.intensity != null}<span class="muted"> ({[m.mood, m.intensity != null ? `intensity ${m.intensity}/10` : ""].filter(Boolean).join(", ")})</span>{/if}
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if report.writeup}
    <p class="h">{notesLabel}</p>
    <p class="prose">{report.writeup}</p>
  {/if}

  {#if !items.length && !report.writeup && !report.intention && !report.setting}
    <p class="muted">Only the title and times.</p>
  {/if}
</div>

<style>
  .shared-report { color: var(--text, var(--ink, inherit)); line-height: 1.45; }
  .title { margin: 0 0 0.15rem; font-size: 1.1em; }
  .muted { color: var(--text-2, var(--muted, #999)); }
  p { margin: 0.25rem 0; }
  .h { margin-top: 0.9rem; font-size: 0.8em; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; color: var(--text-2, var(--muted, #999)); }
  dl { margin: 0.6rem 0 0; display: grid; grid-template-columns: max-content 1fr; gap: 0.2rem 0.8rem; }
  dt { color: var(--text-2, var(--muted, #999)); font-size: 0.9em; }
  dd { margin: 0; white-space: pre-line; }
  .timeline { list-style: none; margin: 0.3rem 0 0; padding: 0; display: grid; gap: 0.35rem; }
  .timeline li { display: grid; grid-template-columns: auto 1fr; gap: 0.7rem; }
  .at { color: var(--text-2, var(--muted, #999)); font-variant-numeric: tabular-nums; white-space: nowrap; font-size: 0.92em; }
  .prose { white-space: pre-wrap; }
</style>
