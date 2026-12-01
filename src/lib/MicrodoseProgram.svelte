<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Microdose programs in Stats (owner's design, 2026-12-01; ROADMAP "Microdose
  program"): set one up, see where it is (the days, what was kept to, the
  check-ins), and look back over it at the end. The plan and check-ins live in
  microdose.rs; the calendar is worked out here, on the viewer's own dates
  (mdprogram.ts).

  What it says about the evidence, once, where it matters: in blinded studies
  people improved about as much on placebo as on microdoses, so the person's
  own comparison can't tell the dose apart from expecting it.
-->
<script lang="ts">
  import {
    mdCreateProgram, mdDeleteProgram, mdEndProgram, mdProgram, mdPrograms, mdSetReflection,
    type MdNewProgram, type MdProgram, type MdProgramView,
  } from "$lib/api";
  import {
    addDays, adherence, compare, currentProgram, daysOf, itemsOf, localDay, phaseOf, plannedDose, SCHEDULES, spanOf, statusOf,
    who5Series, WHO5_LOW,
  } from "$lib/mdprogram";
  import MicrodoseCheckin from "$lib/MicrodoseCheckin.svelte";

  let { suggest = "", always = false }: {
    /** A substance to start the form with: the one microdosed most lately. */
    suggest?: string;
    /** Show the card even with no programs (the person has microdoses, or picked Psychedelics). */
    always?: boolean;
  } = $props();

  const today = localDay(Date.now());
  let programs = $state<MdProgram[]>([]);
  let view = $state<MdProgramView | null>(null);
  let loaded = $state(false);
  let err = $state("");
  let setup = $state(false);

  async function load(open?: number) {
    try {
      programs = await mdPrograms();
      const id = open ?? currentProgram(programs, today)?.id;
      view = id != null ? await mdProgram(id) : null;
      err = "";
    } catch (e) {
      // Offline on a phone, or a journal that can't be read: say nothing.
      programs = [];
      view = null;
    } finally {
      loaded = true;
    }
  }
  load();

  // ---- the setup form ----
  const blank = (): MdNewProgram => ({
    substance: suggest,
    amount: null,
    unit: "",
    schedule: "fadiman",
    weekdays: [1, 4],
    start_date: addDays(today, 7),
    weeks: 4,
    baseline_days: 7,
    break_weeks: 2,
    intention: "",
    own_items: [],
  });
  let form = $state<MdNewProgram>(blank());
  let startTouched = $state(false);
  let newItem = $state("");
  const DOW = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

  function toggleBaseline() {
    form.baseline_days = form.baseline_days ? 0 : 7;
    // Check-ins start today either way, unless the person picked a first dose day.
    if (!startTouched) form.start_date = addDays(today, form.baseline_days);
  }
  function toggleDay(d: number) {
    form.weekdays = form.weekdays.includes(d) ? form.weekdays.filter((x) => x !== d) : [...form.weekdays, d].sort();
  }
  function addItem() {
    const t = newItem.trim();
    if (t && form.own_items.length < 5 && !form.own_items.includes(t)) form.own_items = [...form.own_items, t];
    newItem = "";
  }
  async function start() {
    err = "";
    try {
      const id = await mdCreateProgram({ ...form, amount: form.amount || null });
      setup = false;
      form = blank();
      startTouched = false;
      await load(id);
    } catch (e) {
      err = typeof e === "string" ? e : String(e);
    }
  }

  // ---- the program ----
  const p = $derived(view?.program ?? null);
  const rows = $derived(view ? daysOf(view, today) : []);
  const kept = $derived(adherence(rows));
  const span = $derived(p ? spanOf(p) : null);
  const phase = $derived(p ? phaseOf(p, today) : "after");
  const comparisons = $derived(
    view ? compare(rows, itemsOf(view.program)).filter((c) => [c.baseline, c.dose, c.off].filter(Boolean).length >= 2) : [],
  );
  const who5 = $derived(view ? who5Series(view.checkins) : []);
  const schedLabel = (s: string) => SCHEDULES.find((x) => x.value === s)?.label ?? s;
  const fmtDay = (d: string) => new Date(`${d}T12:00:00`).toLocaleDateString(undefined, { month: "short", day: "numeric" });

  /** The calendar, a week to a row, from the first check-in day to the end of the break. */
  const weeks = $derived.by(() => {
    if (!p || !span) return [] as { day: string; cls: string; label: string }[][];
    const byDay = new Map(rows.map((r) => [r.day, r]));
    const out: { day: string; cls: string; label: string }[][] = [];
    let week: { day: string; cls: string; label: string }[] = [];
    for (let d = span.from; d <= span.breakEnd; d = addDays(d, 1)) {
      const r = byDay.get(d);
      const ph = phaseOf(p, d);
      const planned = plannedDose(p, d);
      const cls = [ph, planned ? "planned" : "", r?.doses ? "dosed" : "", r?.checkin ? "checked" : "", d === today ? "today" : "", d > today ? "future" : ""]
        .filter(Boolean)
        .join(" ");
      const words = [
        fmtDay(d),
        ph === "baseline" ? "before the first dose" : ph === "break" ? "break" : planned ? "dose day" : "off day",
        r?.doses ? `dose logged` : planned && d < today ? "no dose logged" : "",
        r?.checkin ? "checked in" : "",
      ].filter(Boolean);
      week.push({ day: d, cls, label: words.join(", ") });
      if (week.length === 7) {
        out.push(week);
        week = [];
      }
    }
    if (week.length) out.push(week);
    return out;
  });

  let reflection = $state("");
  let reflectSaved = $state(false);
  $effect(() => {
    reflection = view?.program.reflection ?? "";
  });
  async function saveReflection() {
    if (!p) return;
    await mdSetReflection(p.id, reflection);
    reflectSaved = true;
    setTimeout(() => (reflectSaved = false), 3000);
    await load(p.id);
  }
  async function stopEarly() {
    if (!p || !confirm("Stop this program today? Its break starts tomorrow. You can undo this.")) return;
    await mdEndProgram(p.id, today);
    await load(p.id);
  }
  async function undoStop() {
    if (!p) return;
    await mdEndProgram(p.id, null);
    await load(p.id);
  }
  async function remove() {
    if (!p || !confirm("Delete this program and its check-ins? The doses stay in your journal.")) return;
    await mdDeleteProgram(p.id);
    view = null;
    await load();
  }
  const past = $derived(programs.filter((x) => x.id !== p?.id));
</script>

{#if loaded && (always || programs.length || setup)}
  <section class="card md" aria-label="Microdose program">
    <div class="head">
      <h3>Microdose program</h3>
      {#if !setup && (!p || p.ended_on || phase === "break" || phase === "after")}
        <button class="link" onclick={() => { setup = true; form = blank(); }}>Plan a program</button>
      {/if}
    </div>

    {#if setup}
      <!-- ---- set one up ---- -->
      <div class="form">
        <label class="f"><span>Substance</span><input bind:value={form.substance} placeholder="e.g. Psilocybin Mushrooms" /></label>
        <div class="f2">
          <label class="f"><span>Amount</span><input type="number" step="any" min="0" bind:value={form.amount} placeholder="optional" /></label>
          <label class="f"><span>Unit</span><input bind:value={form.unit} placeholder="g, mg, µg" /></label>
        </div>
        <div class="f">
          <span>Schedule</span>
          <div class="chips" role="group" aria-label="Schedule">
            {#each SCHEDULES as s}
              <button type="button" class:on={form.schedule === s.value} aria-pressed={form.schedule === s.value} onclick={() => (form.schedule = s.value)}>{s.label}</button>
            {/each}
          </div>
          <span class="note">{SCHEDULES.find((s) => s.value === form.schedule)?.pattern}.</span>
        </div>
        {#if form.schedule === "weekdays"}
          <div class="chips" role="group" aria-label="Days of the week">
            {#each DOW as d, i}
              <button type="button" class:on={form.weekdays.includes(i + 1)} aria-pressed={form.weekdays.includes(i + 1)} onclick={() => toggleDay(i + 1)}>{d}</button>
            {/each}
          </div>
        {/if}
        <div class="f2">
          <label class="f"><span>Weeks</span><input type="number" min="1" max="26" bind:value={form.weeks} /></label>
          <label class="f"><span>Break after (weeks)</span><input type="number" min="0" max="12" bind:value={form.break_weeks} /></label>
        </div>
        <label class="check">
          <input type="checkbox" checked={form.baseline_days > 0} onchange={toggleBaseline} />
          <span>A week of check-ins before the first dose, to compare with</span>
        </label>
        <label class="f"><span>First dose day</span><input type="date" bind:value={form.start_date} oninput={() => (startTouched = true)} /></label>
        <label class="f"><span>Intention <span class="muted">(optional)</span></span><input bind:value={form.intention} placeholder="What you hope changes" /></label>
        <div class="f">
          <span>Your own check-in items <span class="muted">(up to 5, rated 1 to 5)</span></span>
          {#if form.own_items.length}
            <ul class="own">
              {#each form.own_items as it}
                <li>{it} <button type="button" class="link" aria-label={`Remove ${it}`} onclick={() => (form.own_items = form.own_items.filter((x) => x !== it))}>Remove</button></li>
              {/each}
            </ul>
          {/if}
          {#if form.own_items.length < 5}
            <div class="additem">
              <input bind:value={newItem} placeholder="e.g. Patience with the kids" onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), addItem())} />
              <button type="button" class="link" onclick={addItem} disabled={!newItem.trim()}>Add</button>
            </div>
          {/if}
          <span class="note">Each day also asks mood, energy, focus, calm and last night's sleep, and every two weeks the WHO-5, a short well-being index.</span>
        </div>
        <p class="note guide">
          In blinded studies, people who microdosed improved about as much as people taking a placebo without knowing it
          (Szigeti et al. 2021; Cavanna et al. 2022). Expectation is part of what anyone notices, which doesn't make it less real.
          Your check-ins show how your days went; they can't tell the dose apart from expecting it.
        </p>
        <p class="note guide">
          A break after a few weeks is common practice: tolerance builds, and the long-term effects of regular dosing aren't known,
          including a possible strain on heart valves from drugs that act on the same serotonin receptor. Each dose you log is
          still checked against what else you've taken.
        </p>
        {#if err}<p class="err" role="alert">{err}</p>{/if}
        <div class="actions">
          <button class="primary" onclick={start} disabled={!form.substance.trim()}>Start</button>
          <button class="link" onclick={() => { setup = false; err = ""; }}>Cancel</button>
        </div>
      </div>
    {:else if p && span}
      <!-- ---- the program ---- -->
      <p class="title">
        <strong>{p.substance}</strong>{p.amount ? ` · ${p.amount} ${p.unit}` : ""} · {schedLabel(p.schedule)}{p.schedule === "weekdays" ? ` (${p.weekdays.map((d) => DOW[d - 1]).join(", ")})` : ""}
      </p>
      <p class="status">{statusOf(p, today)} · {fmtDay(span.start)} to {fmtDay(span.last)}{p.ended_on ? " (stopped early)" : ""}</p>
      {#if p.intention}<p class="intention">“{p.intention}”</p>{/if}

      <div class="cal" role="img" aria-label="The program's days">
        {#each weeks as w}
          <div class="wk">
            {#each w as c}<span class="d {c.cls}" title={c.label} aria-label={c.label}></span>{/each}
          </div>
        {/each}
      </div>
      <p class="legend">
        <span><i class="d baseline"></i> before</span>
        {#if p.schedule !== "open"}<span><i class="d program planned"></i> dose day</span>{/if}
        <span><i class="d program dosed"></i> dose logged</span>
        <span><i class="d program checked"></i> checked in</span>
        {#if p.break_weeks}<span><i class="d break"></i> break</span>{/if}
      </p>

      <div class="facts">
        {#if p.schedule !== "open"}
          <div><span class="big">{kept.kept} of {kept.planned}</span><span class="cap">dose days so far with a dose logged</span></div>
        {/if}
        <div><span class="big">{kept.checkins} of {kept.checkinDays}</span><span class="cap">days checked in</span></div>
        {#if kept.unplanned}<div><span class="big">{kept.unplanned}</span><span class="cap">{p.schedule === "open" ? "dose days" : `${kept.unplanned === 1 ? "dose" : "doses"} on off days`}</span></div>{/if}
        {#if kept.inBreak}<div><span class="big">{kept.inBreak}</span><span class="cap">{kept.inBreak === 1 ? "dose" : "doses"} in the break</span></div>{/if}
      </div>

      {#if phase === "baseline" || phase === "program"}
        <h4>Today</h4>
        <MicrodoseCheckin {view} day={today} onSaved={() => load(p.id)} />
      {/if}

      <h4>Your ratings</h4>
      {#if comparisons.length}
        <table class="cmp">
          <thead><tr><th></th>{#if p.baseline_days}<th>Before</th>{/if}<th>Dose days</th><th>Off days</th></tr></thead>
          <tbody>
            {#each comparisons as c}
              <tr>
                <th scope="row">{c.item.label}</th>
                {#if p.baseline_days}<td>{c.baseline ? c.baseline.mean : "–"}{#if c.baseline}<small>&nbsp;({c.baseline.n})</small>{/if}</td>{/if}
                <td>{c.dose ? c.dose.mean : "–"}{#if c.dose}<small>&nbsp;({c.dose.n})</small>{/if}</td>
                <td>{c.off ? c.off.mean : "–"}{#if c.off}<small>&nbsp;({c.off.n})</small>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="note">
          Averages of your own 1-to-5 ratings, with the number of days in brackets. Dose days are days a dose was logged.
          Your own numbers can't tell the dose apart from expecting it, and dose days and off days can differ in other ways too
          (sleep, plans, the day of the week).
        </p>
      {:else}
        <p class="note">Once there are three or more check-ins on dose days and on off days{p.baseline_days ? " (or before the first dose)" : ""}, their averages show here.</p>
      {/if}

      {#if who5.length}
        <h4>WHO-5 well-being</h4>
        <p class="who5">{#each who5 as w, i}{i ? " · " : ""}<span><strong>{w.score}</strong> {fmtDay(w.day)}</span>{/each}</p>
        <p class="note">Out of 100, over the two weeks before each. {who5.length > 1 ? `From ${who5[0].score} to ${who5[who5.length - 1].score}.` : ""}</p>
        {#if who5[who5.length - 1].score <= WHO5_LOW}
          <p class="note guide">A score of {WHO5_LOW} or under means the last two weeks have been hard going. If that's how things are, talking it over with someone you trust, or a professional, can help.</p>
        {/if}
      {/if}

      {#if phase === "break" || phase === "after" || p.ended_on}
        <h4>Looking back</h4>
        <textarea rows="3" bind:value={reflection} placeholder="What you noticed, what you'd keep or change"></textarea>
        <div class="actions">
          <button class="link" onclick={saveReflection}>Save</button>
          {#if reflectSaved}<span class="muted" role="status">Saved.</span>{/if}
        </div>
      {/if}

      <div class="actions end">
        {#if phase === "program" && !p.ended_on}<button class="link" onclick={stopEarly}>Stop early</button>{/if}
        {#if p.ended_on && phase !== "after"}<button class="link" onclick={undoStop}>Undo stop</button>{/if}
        <button class="link danger" onclick={remove}>Delete program</button>
      </div>
    {:else}
      <p class="note">
        Plan a few weeks of microdosing: a schedule, a short daily check-in, a break after, and a look back at the end.
        {#if !programs.length}Nothing is asked until you start one.{/if}
      </p>
    {/if}

    {#if past.length && !setup}
      <h4>{p ? "Other programs" : "Earlier programs"}</h4>
      <ul class="past">
        {#each past as x}
          <li>
            <button class="link" onclick={() => load(x.id)}>{x.substance} · {schedLabel(x.schedule)} · {fmtDay(x.start_date)}</button>
            <span class="muted">{statusOf(x, today)}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .md { margin-bottom: 0.8rem; }
  .head { display: flex; justify-content: space-between; align-items: baseline; gap: 0.5rem; }
  h3 { margin: 0 0 0.6rem; font-size: 1rem; }
  h4 { margin: 1rem 0 0.4rem; font-size: 0.9rem; }
  .note { color: var(--st-muted); font-size: 0.85rem; margin: 0.3rem 0; }
  .guide { border-left: 2px solid var(--st-line); padding-left: 0.6rem; }
  .muted { color: var(--st-muted); font-weight: 400; }
  .link { background: none; border: 0; color: var(--st-accent); font: inherit; font-size: 0.9rem; padding: 0.3rem 0; min-height: 36px; cursor: pointer; }
  .link:disabled { color: var(--st-muted); opacity: 0.5; cursor: default; }
  .danger { color: var(--danger, #d66); }
  .primary {
    min-height: 40px; padding: 0.4rem 1.1rem; border-radius: 10px; border: 0; background: var(--st-accent);
    color: var(--on-accent, var(--accent-ink, #0c0e12)); font: inherit; font-weight: 600; cursor: pointer;
  }
  .primary:disabled { opacity: 0.5; cursor: default; }
  .form { display: flex; flex-direction: column; gap: 0.7rem; }
  .f { display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.9rem; }
  .f input, .additem input, textarea { font: inherit; background: var(--bg, var(--surface, transparent)); color: var(--ink, var(--text, inherit)); border: 1px solid var(--line, var(--divider, currentColor)); border-radius: 8px; padding: 0.5rem 0.65rem; }
  .f2 { display: grid; grid-template-columns: 1fr 1fr; gap: 0.6rem; }
  .check { display: flex; gap: 0.5rem; align-items: center; font-size: 0.9rem; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .chips button { background: var(--st-surface); border: 1px solid var(--st-line); color: var(--st-text); border-radius: 999px; padding: 0.35rem 0.8rem; min-height: 38px; font: inherit; font-size: 0.9rem; cursor: pointer; }
  .chips button.on { border-color: var(--st-accent); box-shadow: inset 0 0 0 1px var(--st-accent); }
  .own { list-style: none; padding: 0; margin: 0; }
  .own li { display: flex; justify-content: space-between; align-items: center; font-size: 0.9rem; }
  .additem { display: flex; gap: 0.5rem; }
  .additem input { flex: 1; }
  .actions { display: flex; gap: 1rem; align-items: center; }
  .end { margin-top: 0.8rem; border-top: 1px solid var(--st-line); padding-top: 0.3rem; }
  .err { color: var(--danger, #d66); font-size: 0.85rem; margin: 0; }
  .title { margin: 0; }
  .status { margin: 0.2rem 0 0; color: var(--st-muted); font-size: 0.9rem; }
  .intention { margin: 0.4rem 0 0; font-style: italic; }
  .cal { display: flex; flex-direction: column; gap: 3px; margin: 0.8rem 0 0.3rem; }
  .wk { display: flex; gap: 3px; }
  .d { display: inline-block; width: 16px; height: 16px; border-radius: 4px; box-sizing: border-box; background: var(--st-line); position: relative; }
  .d.baseline { background: transparent; border: 1px dashed var(--st-muted); }
  .d.program { background: color-mix(in srgb, var(--st-line) 70%, var(--st-surface)); }
  .d.planned { box-shadow: inset 0 0 0 2px var(--st-accent); }
  .d.dosed { background: var(--st-accent); }
  .d.break { background: transparent; border: 1px solid var(--st-line); }
  .d.checked::after { content: ""; position: absolute; left: 50%; bottom: -5px; width: 4px; height: 4px; margin-left: -2px; border-radius: 50%; background: var(--st-text); }
  .d.future { opacity: 0.55; }
  .d.today { outline: 2px solid var(--st-text); outline-offset: 1px; }
  .legend { display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; font-size: 0.78rem; color: var(--st-muted); margin: 0.5rem 0 0; }
  .legend .d { width: 11px; height: 11px; vertical-align: -1px; margin-right: 0.2rem; }
  .legend .d.checked::after { bottom: -4px; width: 3px; height: 3px; margin-left: -1.5px; }
  .facts { display: flex; flex-wrap: wrap; gap: 0.8rem 1.6rem; margin-top: 0.8rem; }
  .facts > div { display: flex; flex-direction: column; }
  .big { font-size: 1.3rem; font-weight: 600; font-variant-numeric: tabular-nums; }
  .cap { color: var(--st-muted); font-size: 0.8rem; }
  .cmp { border-collapse: collapse; font-size: 0.9rem; font-variant-numeric: tabular-nums; }
  .cmp th, .cmp td { text-align: right; padding: 0.25rem 0.7rem 0.25rem 0; }
  .cmp th[scope="row"] { text-align: left; font-weight: 400; }
  .cmp thead th { color: var(--st-muted); font-weight: 400; font-size: 0.8rem; }
  .cmp small { color: var(--st-muted); }
  .who5 { margin: 0; font-size: 0.9rem; }
  textarea { width: 100%; box-sizing: border-box; }
  .past { list-style: none; padding: 0; margin: 0; }
  .past li { display: flex; flex-wrap: wrap; gap: 0.2rem 0.6rem; align-items: baseline; }
  @media (max-width: 480px) { .f2 { grid-template-columns: 1fr; } }
</style>
