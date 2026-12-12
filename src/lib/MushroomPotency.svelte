<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  How much psilocybin dried mushrooms have been measured to hold, by species and
  by P. cubensis cultivar (potency.ts). Shown with the dose reference for
  psilocybin mushrooms, on the computer and the phone. One row per source: a
  bar for what was measured (lowest to highest, or mean ± SD), a dot for the
  average. Tap or click a row for its source (hovering shows its figures);
  "Show as table" lists every figure. Below it, how cutting, mixing and storage
  change a dose (`STORAGE_STUDY`).
  Reference only: nothing here changes how a dose is read.
-->
<script lang="ts">
  import { OCHRACEOCENTRATA, POTENCY_ROWS, SOURCES, STORAGE_STUDY, identityNote, type PotencyRow, type SourceKey } from "$lib/potency";

  const MAX = 20;
  const TICKS = [0, 5, 10, 15, 20];
  const pct = (v: number) => `${(Math.min(v, MAX) / MAX) * 100}%`;
  const f = (v: number) => String(v < 10 ? +v.toFixed(2) : +v.toFixed(1));

  let asTable = $state(false);
  // Raw: compared by identity with the rows below, which a proxy would never equal.
  let picked = $state.raw<PotencyRow | null>(null);

  const groups: { title: string; rows: PotencyRow[] }[] = [
    { title: "By species", rows: POTENCY_ROWS.filter((r) => r.group === "species") },
    { title: "P. cubensis cultivars", rows: POTENCY_ROWS.filter((r) => r.group === "cultivar") },
  ];
  const used = [...new Set(POTENCY_ROWS.map((r) => r.source))] as SourceKey[];

  function amount(r: PotencyRow): string {
    const p = r.psilocybin;
    if (r.spread === "sd" && p.mean != null) return `${f(p.mean)} ± ${f(+(p.high - p.mean).toFixed(2))}`;
    const span = p.low === p.high ? f(p.low) : `${f(p.low)}–${f(p.high)}`;
    return p.mean != null ? `${span} (avg ${f(p.mean)})` : span;
  }
  function psilocin(r: PotencyRow): string {
    const p = r.psilocin;
    if (!p) return "not reported";
    if (p.high === 0) return "below detection";
    if (r.spread === "sd" && p.mean != null) return `${f(p.mean)} ± ${f(+(p.high - p.mean).toFixed(2))}`;
    return p.low === p.high ? f(p.low) : `${f(p.low)}–${f(p.high)}`;
  }
  const label = (r: PotencyRow) => `${r.name}, ${SOURCES[r.source].short}: ${amount(r)} mg psilocybin per gram dried`;
  const toggle = (r: PotencyRow) => (picked = picked === r ? null : r);
  /** Chart labels are narrow: "P. cyanescens". */
  const short = (name: string) => name.replace(/^Psilocybe /, "P. ");
</script>

<section class="mp" aria-label="Psilocybin measured in dried mushrooms">
  <div class="mp-head">
    <h3>How much psilocybin is in dried mushrooms</h3>
    <button type="button" class="mp-link" onclick={() => (asTable = !asTable)}>{asTable ? "Show chart" : "Show as table"}</button>
  </div>
  <p class="mp-note">
    Milligrams of psilocybin per gram of dried mushroom, as labs have measured it. So at 10 mg/g, 1 g dried holds about 10 mg.
    Your mushrooms aren't these mushrooms: even one grow differed by up to a quarter between single mushrooms, and drying and storage change it.
  </p>

  {#if asTable}
    <div class="mp-tablewrap">
      <table>
        <thead><tr><th>Mushroom</th><th>Psilocybin mg/g</th><th>Psilocin mg/g</th><th>Measured</th></tr></thead>
        <tbody>
          {#each groups as g}
            <tr class="mp-grouprow"><th colspan="4">{g.title}</th></tr>
            {#each g.rows as r}
              <tr><td>{r.name}{#if r.aka}<span class="mp-src">{r.aka}</span>{/if}</td><td>{amount(r)}</td><td>{psilocin(r)}</td><td>{r.n}<span class="mp-src">{SOURCES[r.source].short}</span></td></tr>
            {/each}
          {/each}
        </tbody>
      </table>
    </div>
    <p class="mp-note">A ± figure is the mean and one standard deviation; a dash, lowest to highest measured.</p>
  {:else}
    <div class="mp-key" aria-hidden="true">
      <span><span class="mp-keybar"></span> measured spread</span>
      <span><span class="mp-keydot"></span> average</span>
    </div>
    {#each groups as g}
      <h4>{g.title}</h4>
      <div class="mp-rows">
        <div class="mp-axis" aria-hidden="true">
          <span></span>
          <span class="mp-track">
            {#each TICKS as t}<span class="mp-tick" style:left={pct(t)}>{t}</span>{/each}
          </span>
        </div>
        {#each g.rows as r}
          <button type="button" class="mp-row" class:sel={picked === r} aria-label={label(r)} aria-expanded={picked === r}
            title={label(r)} onclick={() => toggle(r)}>
            <span class="mp-name">{short(r.name)}{#if r.aka}<span class="mp-src">{r.aka}</span>{/if}<span class="mp-src">{SOURCES[r.source].short}</span></span>
            <span class="mp-track">
              {#each TICKS as t}<span class="mp-grid" style:left={pct(t)}></span>{/each}
              <span class="mp-bar" style:left={pct(r.psilocybin.low)} style:width={`calc(${pct(r.psilocybin.high)} - ${pct(r.psilocybin.low)})`}></span>
              {#if r.psilocybin.mean != null}<span class="mp-dot" style:left={pct(r.psilocybin.mean)}></span>{/if}
            </span>
          </button>
          {#if picked === r}
            <div class="mp-detail" role="status">
              <strong>{r.name}</strong>: psilocybin {amount(r)} mg/g, psilocin {psilocin(r)}{r.psilocin && r.psilocin.high > 0 ? " mg/g" : ""}. {r.n.charAt(0).toUpperCase() + r.n.slice(1)}.
              <span class="mp-how">{SOURCES[r.source].short}: {SOURCES[r.source].how}</span>
              {#if identityNote(r.name)}<span class="mp-how">{identityNote(r.name)}</span>{/if}
            </div>
          {/if}
        {/each}
      </div>
    {/each}
    <p class="mp-note">mg of psilocybin per g dried. Bars past {MAX} mg/g are cut at the edge.</p>
  {/if}

  <p class="mp-note">
    Psilocybin turns into psilocin in the body, so a mushroom's psilocin adds to its strength (shown in each row's details).
    Labs differ in how they grow, dry, store and measure, so compare rows from the same source before comparing across sources.
  </p>

  <h4>A more even dose</h4>
  <p class="mp-note">
    Psilocybin isn't spread evenly through a batch. Stems have been measured at about half the psilocybin of caps ({STORAGE_STUDY.short}),
    and single mushrooms from one grow differed by 13 to 23% ({SOURCES.S26.short}). At a microdose, one piece can be mostly cap or mostly stem.
    Grinding a batch and mixing it well makes each dose more like the last, and a milligram scale matters as much as the strain.
    Mixing makes doses even, not known: the batch's own strength is still a guess.
  </p>

  <h4>Storage</h4>
  <p class="mp-note">
    Keep dried mushrooms dry (a desiccant pack helps), dark and airtight, at room temperature. Don't freeze fresh ones:
    in two studies, that destroyed most of their psilocybin.
  </p>
  <p class="mp-note">
    Ground mushrooms lose strength quickly. In one lab test, P. cubensis powder lost about half its psilocybin within a month, and the loss
    then slowed. Kept dark at room temperature it lost the least; in the light it lost more, and the fridge and freezer didn't help ({STORAGE_STUDY.short}).
    Whole dried mushrooms weren't tested alongside, but the authors put the loss down to grinding breaking the cells open, so keeping them whole
    and grinding what you'll use soon is the safer bet. If you grind a big batch anyway, expect it to weaken, and a freshly ground batch to be
    stronger at the same weight.
  </p>
  <details class="mp-sources">
    <summary>Sources</summary>
    <ul>
      {#each used as k}<li>{SOURCES[k].cite} doi:{SOURCES[k].doi}</li>{/each}
      <li>On “natalensis” and P. ochraceocentrata: {OCHRACEOCENTRATA.cite} doi:{OCHRACEOCENTRATA.doi}</li>
      <li>On caps, stems and storage: {STORAGE_STUDY.cite} doi:{STORAGE_STUDY.doi}</li>
    </ul>
    <p>Not included yet, for want of a source read in full: Panaeolus cyanescens and Golden Teacher on its own.</p>
  </details>
</section>

<style>
  .mp { margin: 1rem 0; }
  .mp-head { display: flex; align-items: baseline; justify-content: space-between; gap: 0.5rem; flex-wrap: wrap; }
  .mp h3 { margin: 0; font-size: 1rem; }
  .mp h4 { margin: 0.9rem 0 0.2rem; font-size: 0.9rem; color: var(--muted, var(--text-2)); font-weight: 600; }
  .mp-note { margin: 0.4rem 0; font-size: var(--fs-sm, 0.85rem); color: var(--muted, var(--text-2)); }
  .mp-link {
    width: auto; min-height: 0; margin: 0; padding: 0; border: 0; background: none;
    color: var(--accent); font: inherit; font-size: var(--fs-sm, 0.85rem); text-decoration: underline; cursor: pointer;
  }
  .mp-key { display: flex; gap: 1rem; font-size: 0.8rem; color: var(--muted, var(--text-2)); margin: 0.4rem 0; }
  .mp-key > span { display: inline-flex; align-items: center; gap: 0.35rem; }
  .mp-keybar { display: inline-block; width: 22px; height: 8px; border-radius: 4px; background: color-mix(in srgb, var(--accent) 38%, transparent); }
  .mp-keydot { display: inline-block; width: 10px; height: 10px; border-radius: 50%; background: var(--accent); }

  .mp-rows { display: flex; flex-direction: column; }
  .mp-axis, .mp-row { display: grid; grid-template-columns: minmax(7.5rem, 38%) 1fr; }
  .mp-axis .mp-track { height: 1.1rem; }
  .mp-tick { position: absolute; top: 0; transform: translateX(-50%); font-size: 0.72rem; color: var(--muted, var(--text-2)); }
  .mp-tick:first-child { transform: none; }
  .mp-tick:last-child { transform: translateX(-100%); }
  .mp-row {
    width: 100%; min-height: 0; margin: 0; padding: 0; border: 0; border-radius: 0; background: none;
    font: inherit; text-align: left; color: inherit; cursor: pointer;
  }
  .mp-name {
    display: flex; flex-direction: column; justify-content: center; padding: 0.3rem 0.5rem 0.3rem 0;
    font-size: 0.85rem; line-height: 1.2; color: var(--text, var(--ink, inherit));
    border-top: 1px solid var(--line, var(--field-border, rgba(127, 127, 127, 0.2)));
  }
  .mp-src { display: block; font-size: 0.72rem; color: var(--muted, var(--text-2)); }
  .mp-track { position: relative; display: block; min-height: 2.4rem; border-top: 1px solid var(--line, var(--field-border, rgba(127, 127, 127, 0.2))); }
  .mp-axis .mp-track, .mp-axis > span:first-child { border-top: 0; min-height: 0; }
  .mp-grid { position: absolute; top: 0; bottom: 0; width: 1px; background: var(--line, rgba(127, 127, 127, 0.18)); }
  .mp-bar {
    position: absolute; top: 50%; height: 8px; min-width: 8px; transform: translateY(-50%); border-radius: 4px;
    background: color-mix(in srgb, var(--accent) 38%, transparent);
  }
  .mp-dot {
    position: absolute; top: 50%; width: 10px; height: 10px; transform: translate(-50%, -50%); border-radius: 50%;
    background: var(--accent); box-shadow: 0 0 0 2px var(--card, var(--surface, #fff));
  }
  .mp-row:hover .mp-name, .mp-row.sel .mp-name { color: var(--accent); }
  .mp-row:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .mp-row.sel .mp-bar { background: color-mix(in srgb, var(--accent) 60%, transparent); }
  .mp-detail {
    margin: 0.1rem 0 0.4rem; padding: 0.5rem 0.6rem; font-size: 0.82rem;
    border: 1px solid var(--line, var(--field-border, rgba(127, 127, 127, 0.3))); border-radius: var(--radius, 6px);
    color: var(--text, var(--ink, inherit));
  }
  .mp-how { display: block; margin-top: 0.25rem; color: var(--muted, var(--text-2)); }

  .mp-tablewrap { max-height: 420px; overflow: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 0.82rem; }
  th, td { text-align: left; padding: 0.3rem 0.4rem; border-bottom: 1px solid var(--line, rgba(127, 127, 127, 0.25)); vertical-align: top; }
  th { color: var(--muted, var(--text-2)); font-weight: 500; }
  .mp-grouprow th { color: var(--text, inherit); font-weight: 600; padding-top: 0.7rem; }
  .mp-sources { font-size: 0.8rem; color: var(--muted, var(--text-2)); }
  .mp-sources summary { cursor: pointer; color: var(--accent); }
  .mp-sources li { margin: 0.3rem 0; }
</style>
