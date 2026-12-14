<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Active arcs: a chart of what each substance in a live trip report is likely
  doing, and a row each saying where it is now (arcs.ts has the model). Names sit
  in a key under the chart, not on it; the details for a line sit behind a tap on
  its key entry, which also shows that line's timing band and fades the others.
  Combinations stay with the combination notes, not here.

  Used by the desktop and the phone, so the two can't drift. Like RiskNotes, it
  styles itself from whichever page hosts it, falling back between the two pages'
  variable names.
-->
<script lang="ts" module>
  let instances = 0;
</script>

<script lang="ts">
  import { pwLookup, type Dose, type PwInfo, type TimelineEvent } from "$lib/api";
  import {
    DRINKS_TOP,
    TIERS,
    TIER_HEIGHT,
    aboutLines,
    amountAt,
    amountsText,
    bounds,
    buildSeries,
    clock,
    clockHour,
    combined,
    drinksClearAt,
    drinksTrack,
    heightFor,
    phaseOf,
    tierText,
    windowOf,
    isActive,
    nowWindow,
    type Series,
  } from "$lib/arcs";
  import { CACTUS_RANGES_FROM, isCactus } from "$lib/dosedetail";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import MyTimings from "$lib/MyTimings.svelte";
  import { holdSplash } from "$lib/splash";

  let {
    doses,
    moments = [],
    now,
    lookup = pwLookup,
    past = false,
    planned = false,
    compact = false,
    showChart = true,
    onCheck,
  }: {
    doses: Dose[];
    moments?: TimelineEvent[];
    /** The live clock; for a finished trip report, when it ended. */
    now: number;
    /** Where reference entries come from; the app's lookup unless a test swaps it. */
    lookup?: (name: string) => Promise<PwInfo | null>;
    /** A finished trip report: every arc drawn whole, no "now", no rows. */
    past?: boolean;
    /** A plan (Plans): drawn whole like a finished report, from `now` as its
     *  start, and worded as what would likely happen. Pass with `past`. */
    planned?: boolean;
    /** The rows first, the chart behind a tap (remembered on this device). */
    compact?: boolean;
    showChart?: boolean;
    /** Offer to put what's still active into the combination check. */
    onCheck?: (names: string[]) => void;
  } = $props();

  // The reference for each name logged, looked up once. A name that can't be
  // looked up (offline, unknown) is drawn as a marker rather than left out.
  // A name is in `infos` once its lookup has answered: an entry, or null when
  // there's none (or it failed). Until every name has answered, nothing is
  // drawn, so a substance never flashes up as "no duration data" while loading.
  let infos = $state<Record<string, PwInfo | null>>({});
  const asked = new Set<string>();
  /** Names to look up: each dose's, and Mescaline's when there's cactus, whose
   *  ranges a cactus dose's mescaline estimate is read against. */
  const names = $derived([
    ...doses.map((d) => d.substance_name.trim()),
    ...(doses.some((d) => isCactus(d.substance_name)) ? [CACTUS_RANGES_FROM] : []),
  ]);
  $effect(() => {
    for (const n of names) {
      const k = n.toLowerCase();
      if (!k || asked.has(k)) continue;
      asked.add(k);
      lookup(n)
        .then((i) => (infos[k] = i ?? null))
        .catch(() => (infos[k] = null));
    }
  });
  const ready = $derived(names.every((n) => !n || n.toLowerCase() in infos));
  // At startup, the loading splash waits for these lookups, so the chart is there
  // when it lifts rather than popping in after.
  const releaseSplash = holdSplash();
  $effect(() => {
    if (ready) releaseSplash();
  });
  $effect(() => releaseSplash);

  // Redrawn once a minute, not on every second the live clock ticks. A finished
  // trip report is drawn as of its last dose at the earliest, so every arc is whole.
  const lastAt = $derived(Math.max(0, ...doses.map((d) => Date.parse(d.taken_at)).filter((t) => Number.isFinite(t))));
  const minute = $derived(past ? Math.max(Math.floor(now / 60_000) * 60_000, lastAt) : Math.floor(now / 60_000) * 60_000);

  const CHART_KEY = "fieldnotes.arcsChart";
  let chartOpen = $state(
    (() => {
      try {
        return localStorage.getItem(CHART_KEY) === "1";
      } catch {
        return false;
      }
    })(),
  );
  function toggleChart() {
    chartOpen = !chartOpen;
    try {
      localStorage.setItem(CHART_KEY, chartOpen ? "1" : "0");
    } catch {
      // Not remembered on this device; it still applies until the page closes.
    }
  }
  const series = $derived(buildSeries(doses, (n) => infos[n.trim().toLowerCase()]));
  // Only what's active now: felt effects, not after-effects. A finished trip
  // report shows everything it had. Colours follow the full list, so a line
  // keeps its colour as others drop out.
  const drawn = $derived(past ? series : series.filter((s) => isActive(s, minute)));
  const colorFor = (s: Series) => colorOf(series.indexOf(s));

  let width = $state(600);
  let focus = $state<string | null>(null);
  let open = $state<string | null>(null);

  // Each chart on a page needs its own clip path id.
  const clipId = `arcs-plot-${++instances}`;

  const COLORS = 6;
  const colorOf = (i: number) => `var(--arc-${(i % COLORS) + 1})`;

  const chart = $derived.by(() => {
    const W = Math.max(280, width);
    const narrow = W < 520;
    const H = narrow ? 210 : 260;
    const tiered = drawn.some((s) => s.tiers);
    const drinks = drawn.some((s) => s.kind === "drinks");
    const m = { l: tiered ? (narrow ? 62 : 72) : 10, r: drinks ? (narrow ? 44 : 56) : 10, t: 12, b: 28 };
    const pw = W - m.l - m.r;
    const ph = H - m.t - m.b;
    const [t0, t1] = past ? windowOf(series, minute) : nowWindow(drawn, minute);
    const x = (t: number) => m.l + ((t - t0) / (t1 - t0)) * pw;
    const y = (v: number) => m.t + (1 - v) * ph;
    const step = Math.max(60_000, (t1 - t0) / (pw / 2));
    const pts = (list: [number, number][]) => "M" + list.map(([a, b]) => `${a.toFixed(1)},${b.toFixed(1)}`).join("L");
    // A line only where something is counting: a stretch along the baseline
    // (before a dose, or between a finished dose and the next) isn't drawn, so
    // an earlier, long-finished dose doesn't pull the line back to its time.
    const above = (b: number) => b < y(0) - 0.5;
    const live = (list: [number, number][]) => {
      let d = "";
      let pen = false;
      list.forEach(([a, b], i) => {
        const on = above(b) || (i > 0 && above(list[i - 1][1])) || (i < list.length - 1 && above(list[i + 1][1]));
        if (on) d += `${pen ? "L" : "M"}${a.toFixed(1)},${b.toFixed(1)}`;
        pen = on;
      });
      return d;
    };
    // Round the knees where a line takes off or levels out. The blur is measured
    // in time, so the phone and the desktop look alike, and follows the nearest
    // come-up or comedown: 30% of its length, kept between 10 and 25 minutes so a
    // short come-up still rounds and a long comedown keeps the reference's timing.
    // Drawing only; every number the chart reports comes from the unsoftened values.
    const pxPerMs = pw / (t1 - t0);
    const soft = (list: [number, number][], s: Series, doses: number[]): [number, number][] => {
      if (list.length < 3 || !doses.length) return list;
      const b = bounds(s.stages, 0.5);
      const stages = doses.flatMap((at) => [
        [at + ((b.on + b.up) / 2) * 3_600_000, (b.up - b.on) * 3_600_000],
        [at + ((b.peak + b.off) / 2) * 3_600_000, (b.off - b.peak) * 3_600_000],
      ]);
      const dx = Math.max(0.5, list[1][0] - list[0][0]);
      // Doses taken from rest: nothing of this line counting just before them.
      // The blur mustn't reach back past one, or a fast come-up (a vape, a
      // smoke) is averaged into the baseline before it and the line starts in
      // mid-air at the dose, or rises before anything was taken. So within
      // three blurs of such a dose, the blur narrows to fit: the line leaves the
      // baseline at the dose and rounds more as it goes.
      const rests = doses.filter((at) => combined(s, at - 1, 0.5, at - 1) < 1e-9);
      return list.map(([a, v], i) => {
        // Blend the nearby stages' lengths so the blur changes smoothly.
        const t = t0 + (a - m.l) / pxPerMs;
        let sw = 0, sl = 0;
        for (const [c, len] of stages) {
          const w = 1 / ((t - c) ** 2 + 900_000 ** 2);
          sw += w;
          sl += w * len;
        }
        let sigMs = Math.min(25 * 60_000, Math.max(10 * 60_000, (0.3 * sl) / sw));
        // Both ways: after such a dose, and before the next, so the baseline
        // ahead of a later dose isn't lifted toward it either.
        const rest = rests.filter((r) => r <= t).at(-1);
        const next = rests.find((r) => r > t);
        if (rest != null) sigMs = Math.min(sigMs, (t - rest) / 3);
        if (next != null) sigMs = Math.min(sigMs, (next - t) / 3);
        const sig = (sigMs * pxPerMs) / dx;
        if (sig < 0.2) return [a, v];
        const r = Math.ceil(sig * 3);
        let tw = 0, tv = 0;
        for (let j = -r; j <= r; j++) {
          const k = Math.min(list.length - 1, Math.max(0, i + j));
          const w = Math.exp(-(j * j) / (2 * sig * sig));
          tw += w;
          tv += w * list[k][1];
        }
        return [a, tv / tw];
      });
    };

    const hours = (t1 - t0) / 3_600_000;
    const every = [1, 2, 3, 6].find((n) => pw / (hours / n) >= 46) ?? 6;
    const ticks: { x: number; label: string }[] = [];
    const first = new Date(t0);
    first.setMinutes(0, 0, 0);
    for (let t = first.getTime() + 3_600_000; t <= t1; t += 3_600_000) {
      if (new Date(t).getHours() % every === 0) ticks.push({ x: x(t), label: clockHour(t) });
    }

    const lines = drawn.map((s) => {
      const lastNow = s.doses.filter((d) => d.at <= minute).at(-1);
      // `path` is every point of the line as drawn (solid and dotted tail), so a
      // moment can be put on the line itself rather than on a second reckoning of it.
      const base = { s, color: colorFor(s), line: "", band: "", tail: "", preview: "", path: [] as [number, number][], marker: null as null | { x: number; y: number; to: number } };
      const tick = s.doses.map((d) => ({ x: x(d.at), future: d.at > minute }));
      const hasFuture = s.doses.some((d) => d.at > minute);
      if (s.kind === "drinks") {
        if (hasFuture) base.preview = live(drinksTrack(s, t1, Infinity, step).map(([t, v]) => [x(t), y(heightFor(s, v))]));
        if (lastNow) {
          const clear = drinksClearAt(s, minute);
          const track: [number, number][] = drinksTrack(s, clear ? Math.min(t1, clear) : t1, minute, step).map(([t, v]) => [x(t), y(heightFor(s, v))]);
          base.line = live(track);
          base.path = track;
          const after = s.stages.after;
          if (clear && after) {
            const until = clear + ((after[0] + after[1]) / 2) * 3_600_000;
            const tail: [number, number][] = [];
            for (let t = clear; t <= Math.min(t1, until); t += step) tail.push([x(t), y(afterLift(t, clear, clear + 15 * 60_000, until))]);
            if (tail.length > 1) {
              base.tail = pts(tail);
              base.path = [...track, ...tail];
            }
          }
        }
      } else if (s.kind === "shape") {
        const start = s.doses[0].at;
        const slow = bounds(s.stages, 1);
        const mid = bounds(s.stages, 0.5);
        if (hasFuture) {
          const end = Math.min(t1, s.doses.at(-1)!.at + slow.off * 3_600_000);
          const p: [number, number][] = [];
          for (let t = start; t <= end; t += step) p.push([x(t), y(heightFor(s, combined(s, t, 0.5, Infinity)))]);
          base.preview = live(soft(p, s, s.doses.map((d) => d.at)));
        }
        if (lastNow) {
          const solidEnd = lastNow.at + mid.off * 3_600_000;
          const end = Math.min(t1, lastNow.at + slow.off * 3_600_000);
          // The middle line runs on through the after-effects, so the dotted
          // tail is the same curve as the solid line, not a second one.
          const tailUntil = s.stages.after ? lastNow.at + mid.after * 3_600_000 : 0;
          const lineEnd = Math.min(t1, Math.max(end, tailUntil));
          const peakEnd = lastNow.at + mid.peak * 3_600_000;
          const middle: [number, number][] = [];
          let up: [number, number][] = [];
          let dn: [number, number][] = [];
          let solid = 0;
          for (let t = start; t <= lineEnd; t += step) {
            if (t <= end) {
              const a = combined(s, t, 0, minute);
              const b = combined(s, t, 1, minute);
              up.push([x(t), y(heightFor(s, Math.max(a, b)))]);
              dn.push([x(t), y(heightFor(s, Math.min(a, b)))]);
            }
            const h = heightFor(s, combined(s, t, 0.5, minute));
            middle.push([x(t), y(tailUntil ? Math.max(h, afterLift(t, peakEnd, solidEnd, tailUntil)) : h)]);
            if (t <= solidEnd) solid++;
          }
          // Softened whole, then cut, so the solid line ends where it would have
          // and the dotted tail picks up from its last point.
          const taken = s.doses.filter((d) => d.at <= minute).map((d) => d.at);
          const softened = soft(middle, s, taken);
          const line = softened.slice(0, solid);
          up = soft(up, s, taken);
          dn = soft(dn, s, taken);
          base.line = live(line);
          base.path = softened;
          base.band = up.length ? pts(up) + "L" + dn.reverse().map(([a, b]) => `${a.toFixed(1)},${b.toFixed(1)}`).join("L") + "Z" : "";
          const rest = softened.slice(Math.max(0, solid - 1));
          if (tailUntil && rest.length > 1) base.tail = live(rest);
        }
      } else if (s.kind === "block" && lastNow) {
        const on = s.stages.onset ? ((s.stages.onset[0] + s.stages.onset[1]) / 2) * 3_600_000 : 0;
        const h = heightFor(s, amountAt(s, minute, minute));
        const a = x(lastNow.at + on);
        const b = x(lastNow.at + s.stages.total![0] * 3_600_000);
        const c = x(lastNow.at + s.stages.total![1] * 3_600_000);
        base.band = `M${a},${y(0)}L${a},${y(h)}L${c},${y(h)}L${c},${y(0)}Z`;
        base.line = `M${a},${y(0)}L${a},${y(h)}L${b},${y(h)}`;
        // Flat across the block's top, out to the end of its band.
        base.path = [[a, y(h)], [c, y(h)]];
      } else if (s.kind === "marker" && lastNow) {
        base.marker = { x: x(lastNow.at), y: y(0.5), to: x(Math.max(minute, lastNow.at + 1_800_000)) };
      }
      return { ...base, ticks: tick };
    });

    // Moments sit on their own entry's line, at the time they were added: of
    // the lines with a dose from that entry, the highest then, so a dose taken
    // later doesn't pull a moment down to nothing. Other recent entries' doses
    // are drawn too; with none from this entry, the first line.
    // The height is read off the line as drawn (softened knees, the dotted
    // after-effects tail, a block's flat top), not worked out again from the
    // model: the two differ, and a dot beside its line reads as a mistake.
    // Where nothing is drawn at that time (before the first dose, after the
    // line ends), the line is resting on the baseline, so the dot is too.
    const yOn = (l: (typeof lines)[number], t: number) => {
      if (l.s.kind === "marker") return y(0.5);
      const p = l.path;
      const px = x(t);
      if (!p.length) return y(heightFor(l.s, amountAt(l.s, t, t)));
      if (px < p[0][0] || px > p[p.length - 1][0]) return y(0);
      let i = 1;
      while (i < p.length - 1 && p[i][0] < px) i++;
      const [ax, ay] = p[i - 1];
      const [bx, by] = p[i];
      return bx === ax ? ay : ay + ((px - ax) / (bx - ax)) * (by - ay);
    };
    const lineFor = (mo: TimelineEvent, t: number) => {
      const own = lines.filter((l) => l.s.doses.some((d) => d.dose.experience_id === mo.experience_id));
      // Highest on screen is the smallest y.
      return own.length ? own.reduce((a, b) => (yOn(b, t) < yOn(a, t) ? b : a)) : lines[0];
    };
    const dots = lines.length
      ? moments
          .map((mo) => ({ t: Date.parse(mo.at), mo }))
          .filter(({ t }) => Number.isFinite(t) && t >= t0 && t <= t1)
          .map(({ t, mo }) => ({
            t,
            mo,
            x: x(t),
            y: yOn(lineFor(mo, t), t),
            title: `${clock(t)} ${[mo.mood, mo.note].filter(Boolean).join(" · ")}`,
          }))
      : [];

    // What a touch on the chart can land on: every dose's tick on the time axis,
    // so the exact time can be read where the hour labels are too far apart to tell.
    const marks: Mark[] = lines
      .flatMap((l) =>
        l.s.doses
          .filter((d) => d.at >= t0 && d.at <= t1)
          .map((d) => ({
            t: d.at,
            x: x(d.at),
            color: l.color,
            what: titleOf(l.s),
            detail: [d.dose.amount == null ? "" : `${+d.dose.amount.toFixed(3)} ${d.dose.unit}`.trim(), d.dose.route].filter(Boolean).join(", "),
          })),
      )
      .sort((a, b) => a.t - b.t);

    return {
      W, H, m, narrow, tiered, drinks, ticks, lines, dots, marks,
      nowX: x(minute),
      tierY: TIERS.map((t) => ({ t, y: y(TIER_HEIGHT[t]) })),
      drinkY: [2, 4, 6, 8].filter((n) => n <= DRINKS_TOP).map((n) => ({ n, y: y(n / DRINKS_TOP) })),
      base: y(0),
    };
  });

  // Touching the chart (or pointing with a mouse) reads off the nearest dose: a guide line down to its tick and its exact time above the chart.
  // Kept as a time, not a position, so it stays put as the chart redraws.
  type Mark = { t: number; x: number; color: string; what: string; detail: string };
  let pick = $state<number | null>(null);
  let pressed = false;
  /** How far from a tick (in chart pixels) a touch still counts as on it. */
  const REACH = 22;
  const picked = $derived(pick == null ? [] : chart.marks.filter((k) => Math.abs(k.t - pick!) < 60_000));
  const pickX = $derived(picked[0]?.x ?? null);
  // The readout is centred over the dose, but slid in to stay inside the chart.
  let pickW = $state(0);
  const pickLeft = $derived(
    pickX == null ? 0 : Math.max(0, Math.min(width - pickW, (pickX / chart.W) * width - pickW / 2)),
  );
  function pickAt(e: PointerEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    if (!r.width) return;
    const px = ((e.clientX - r.left) / r.width) * chart.W;
    let best: Mark | null = null;
    for (const k of chart.marks) if (!best || Math.abs(k.x - px) < Math.abs(best.x - px)) best = k;
    pick = best && Math.abs(best.x - px) <= REACH ? best.t : null;
  }
  function onDown(e: PointerEvent) {
    pressed = true;
    const before = pick;
    pickAt(e);
    // A second tap on the same dose puts it away.
    if (e.pointerType !== "mouse" && before != null && pick === before) pick = null;
  }
  function onMove(e: PointerEvent) {
    if (pressed || e.pointerType === "mouse") pickAt(e);
  }
  function onUp() {
    pressed = false;
  }
  function onLeave(e: PointerEvent) {
    pressed = false;
    if (e.pointerType === "mouse") pick = null;
  }
  const dayOf = (t: number) => new Date(t).toDateString();
  /** The time, with the day when the chart crosses midnight. */
  function whenText(t: number) {
    const marks = chart.marks;
    const days = marks.length && dayOf(marks[0].t) !== dayOf(marks[marks.length - 1].t);
    return days ? `${new Date(t).toLocaleDateString(undefined, { weekday: "short" })} ${clock(t)}` : clock(t);
  }

  /** The after-effects' height at `t`: easing up from nothing at `from` to a
   *  low lift by `full`, then easing back down to nothing by `until`. Drawing
   *  only; after-effects aren't dose. */
  function afterLift(t: number, from: number, full: number, until: number): number {
    const lift = 0.06;
    const ease = (v: number) => { const c = Math.max(0, Math.min(1, v)); return c * c * (3 - 2 * c); };
    if (t <= from || t >= until) return 0;
    if (t < full) return lift * ease((t - from) / Math.max(1, full - from));
    return lift * (1 - ease((t - full) / Math.max(1, until - full)));
  }

  const rows = $derived(
    drawn
      .map((s) => ({ s, color: colorFor(s), phase: phaseOf(s, minute) }))
      .filter((r) => r.phase),
  );
  const shown = $derived(ready && drawn.length > 0);
  const drawChart = $derived(showChart && (past || !compact || chartOpen));

  function toggle(key: string) {
    open = open === key ? null : key;
    focus = open && key !== "moments" ? key : null;
  }
  const keyId = (k: string) => `arc-key-${k.replace(/[^a-z0-9]+/gi, "-")}`;

  // The person's own timings, for a substance the reference has none (or only a
  // total) for. Saving looks every name on the line up again.
  let editing = $state<string | null>(null);
  const infoOf = (s: Series) => infos[(s.doses[0]?.dose.substance_name ?? "").trim().toLowerCase()] ?? null;
  const canAddTimings = (s: Series) => s.kind !== "drinks" && (s.kind === "marker" || s.kind === "block" || !!infoOf(s)?.mine);
  function refresh(s: Series) {
    editing = null;
    for (const n of new Set(s.doses.map((d) => d.dose.substance_name.trim()))) {
      lookup(n)
        .then((i) => (infos[n.toLowerCase()] = i ?? null))
        .catch(() => {});
    }
  }
  const titleOf = (s: Series) => nameShown(s.name);
</script>

{#if shown}
  <section class="arcs" aria-label={planned ? "Planned arcs" : past ? "Arcs" : "Likely still active"}>
    {#if drawChart}
    <div class="chart" bind:clientWidth={width}>
      {#if picked.length && pickX != null}
        <div class="pick" style="left: {pickLeft}px" bind:clientWidth={pickW} role="status">
          <span class="pick-when">{whenText(picked[0].t)}</span>
          {#each picked as k}
            <span class="pick-what">
              <span class="swatch" style="background: {k.color}" aria-hidden="true"></span>
              <strong>{k.what}</strong>{#if k.detail} <span class="muted">{k.detail}</span>{/if}
            </span>
          {/each}
        </div>
      {/if}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <svg
        viewBox="0 0 {chart.W} {chart.H}"
        width={chart.W}
        height={chart.H}
        role="img"
        aria-label="Each substance's likely effect over time, with a line for now. Touch a dose's tick to read its exact time."
        onpointerdown={onDown}
        onpointermove={onMove}
        onpointerup={onUp}
        onpointercancel={onUp}
        onpointerleave={onLeave}
      >
        <defs>
          <clipPath id={clipId}><rect x={chart.m.l} y="0" width={chart.W - chart.m.l - chart.m.r} height={chart.H} /></clipPath>
        </defs>
        {#if chart.tiered}
          {#each chart.tierY as g}
            <line class="grid" x1={chart.m.l} x2={chart.W - chart.m.r} y1={g.y} y2={g.y} />
            <text class="axis" x={chart.m.l - 6} y={g.y + 4} text-anchor="end">{g.t}</text>
          {/each}
        {/if}
        {#if chart.drinks}
          {#each chart.drinkY as g}
            {#if !chart.tiered}<line class="grid" x1={chart.m.l} x2={chart.W - chart.m.r} y1={g.y} y2={g.y} />{/if}
            <text class="axis" x={chart.W - chart.m.r + 6} y={g.y + 4}>{g.n}{g.n === DRINKS_TOP ? (chart.narrow ? "" : " drinks") : ""}</text>
          {/each}
        {/if}
        <line class="base" x1={chart.m.l} x2={chart.W - chart.m.r} y1={chart.base} y2={chart.base} />
        {#each chart.ticks as t}
          <line class="tick" x1={t.x} x2={t.x} y1={chart.base} y2={chart.base + 4} />
          <text class="axis" x={t.x} y={chart.H - 8} text-anchor="middle">{t.label}</text>
        {/each}

        <g clip-path="url(#{clipId})">
          {#each chart.lines as l (l.s.key)}
            {@const dim = focus !== null && focus !== l.s.key}
            <g style="color: {l.color}" opacity={dim ? 0.2 : 1}>
              {#if l.s.kind === "block" && l.band}
                <path d={l.band} class="block" />
              {:else if l.band && focus === l.s.key}
                <path d={l.band} class="band" />
              {/if}
              {#if l.preview}<path d={l.preview} class="preview" />{/if}
              {#if l.line}<path d={l.line} class="line" class:untiered={!l.s.tiers && l.s.kind === "shape"} />{/if}
              {#if l.tail}<path d={l.tail} class="tail" />{/if}
              {#if l.marker}
                <circle cx={l.marker.x} cy={l.marker.y} r="5" class="dot" />
                <path d="M{l.marker.x + 8},{l.marker.y}H{l.marker.to}" class="tail" />
              {/if}
              {#each l.ticks as t}
                <path d="M{t.x},{chart.base + 1}l-4,7h8z" class="dot" opacity={t.future ? 0.35 : 1} />
              {/each}
            </g>
          {/each}
          {#each chart.dots as d}
            <circle cx={d.x} cy={d.y} r="5" class="moment"><title>{d.title}</title></circle>
          {/each}
        </g>
        {#if pickX != null}
          <line class="pick-line" x1={pickX} x2={pickX} y1={chart.m.t} y2={chart.base + 9} />
          {#each picked as k}
            <path d="M{k.x},{chart.base + 1}l-6,10h12z" class="pick-tick" style="color: {k.color}" />
          {/each}
        {/if}
        {#if !past}
          <line class="now" x1={chart.nowX} x2={chart.nowX} y1={chart.m.t} y2={chart.base} />
          <text class="now-label" x={chart.nowX + (chart.nowX > chart.W - 70 ? -5 : 5)} y={chart.m.t + 10} text-anchor={chart.nowX > chart.W - 70 ? "end" : "start"}>now</text>
        {/if}
      </svg>
    </div>

    <ul class="key" aria-label="Chart key">
      {#each chart.lines as l (l.s.key)}
        <li>
          <button
            type="button"
            id={keyId(l.s.key)}
            aria-expanded={open === l.s.key}
            aria-controls="arcs-about"
            style="color: {l.color}"
            onclick={() => toggle(l.s.key)}
            onmouseenter={() => { if (!open) focus = l.s.key; }}
            onmouseleave={() => { if (!open) focus = null; }}
          >
            <svg viewBox="0 0 30 14" aria-hidden="true">
              {#if l.s.kind === "drinks"}<path d="M1 13 L6 8 L10 10 L15 4 L19 6 L29 13" class="line" />
              {:else if l.s.kind === "block"}<rect x="2" y="2" width="26" height="11" class="block" />
              {:else if l.s.kind === "marker"}<circle cx="5" cy="7" r="4" class="dot" /><path d="M11 7 H29" class="tail" />
              {:else}<path d="M1 13 C7 13 8 3 15 3 S23 3 29 13" class="line" class:untiered={!l.s.tiers} />{/if}
            </svg>
            <span class="nm">{titleOf(l.s)}</span>
            <span class="sub">{amountsText(l.s, minute, !past)}</span>
            <span class="i" aria-hidden="true">i</span>
          </button>
        </li>
      {/each}
      {#if chart.dots.length}
        <li>
          <button type="button" id={keyId("moments")} aria-expanded={open === "moments"} aria-controls="arcs-about" onclick={() => toggle("moments")}>
            <svg viewBox="0 0 30 14" aria-hidden="true"><circle cx="15" cy="7" r="4.5" class="moment" /></svg>
            <span class="nm">Moments</span>
            <span class="i" aria-hidden="true">i</span>
          </button>
        </li>
      {/if}
    </ul>

    {#if open}
      {@const l = chart.lines.find((x) => x.s.key === open)}
      <div class="about" id="arcs-about" role="status">
        {#if open === "moments"}
          <strong>Moments</strong>
          <p>Each dot is a moment you added, at the time you added it, on the highest of its entry's lines then. Point at one to read it.</p>
        {:else if l}
          <strong>{titleOf(l.s)}{l.s.roa ? `, ${l.s.roa.name.toLowerCase()}` : ""}</strong>
          {#each aboutLines(l.s, minute, !past) as line}<p>{line}</p>{/each}
          {#if infoOf(l.s)?.mine}<p>{infoOf(l.s)?.dose_note}</p>{/if}
        {/if}
      </div>
      {#if l && open !== "moments" && canAddTimings(l.s)}
        {#if editing === l.s.key}
          <MyTimings name={l.s.name} label={titleOf(l.s)} route={l.s.roa?.name ?? l.s.doses[0]?.dose.route ?? "oral"} onsaved={() => refresh(l.s)} oncancel={() => (editing = null)} />
        {:else}
          <button type="button" class="act" onclick={() => (editing = l.s.key)}>{infoOf(l.s)?.mine ? "Change how long it lasts" : "Add how long it lasts"}</button>
        {/if}
      {/if}
    {/if}
    {/if}

    {#if !past}
    <h4 class="rows-h">Likely still active</h4>
    <ul class="rows">
      {#each rows as r (r.s.key)}
        <li>
          <span class="swatch" style="background: {r.color}" aria-hidden="true"></span>
          <div class="what">
            <div><strong>{titleOf(r.s)}</strong> <span class="muted">{amountsText(r.s, minute, true)}</span> <span class="tier">{tierText(r.s, minute, true)}</span></div>
            {#if r.phase!.detail}<div class="detail">{r.phase!.detail}</div>{/if}
          </div>
          <span class="pill {r.phase!.tone}">{r.phase!.label}</span>
        </li>
      {/each}
    </ul>
    {/if}
    <div class="actions">
      {#if compact && showChart && !past}
        <button type="button" class="act" aria-expanded={chartOpen} onclick={toggleChart}>{chartOpen ? "Hide chart" : "Show chart"}</button>
      {/if}
      {#if onCheck && rows.length}
        <button type="button" class="act" onclick={() => onCheck([...new Set(rows.map((r) => r.s.name))])}>Check what's still active</button>
      {/if}
    </div>
    <p class="fine">
      {planned
        ? "From the dose reference's timings and ranges: how the planned doses would likely overlap, not a prediction."
        : past
        ? "From the dose reference's timings and ranges: how it likely went, not a measurement."
        : "From the dose reference's timings and ranges: a guide, not a measurement. A line ending isn't an all-clear."}
    </p>
  </section>
{/if}

<style>
  .arcs {
    --a-ink: var(--text, var(--ink, #eee));
    --a-muted: var(--text-2, var(--muted, #aaa));
    --a-line: var(--divider, var(--line, #444));
    --a-edge: var(--edge, var(--a-muted));
    --a-raised: var(--surface-2, #2a2a2a);
    --a-accent: var(--accent, #b9a3c9);
    --a-on-accent: var(--on-accent, var(--accent-ink, #111));
    --a-bg: var(--bg, #111);
    /* Line colours: mid tones pulled toward the page's ink, so they read on the
       dark pages and the phone's light one. */
    --arc-1: #b9a3c9;
    --arc-2: #7fc4bd;
    --arc-3: #e8a0ae;
    --arc-4: #a9c98b;
    --arc-5: #9fb7e6;
    --arc-6: #e3b98f;
    --arc-1: color-mix(in oklab, #a58cc0 78%, var(--a-ink));
    --arc-2: color-mix(in oklab, #4fa89f 78%, var(--a-ink));
    --arc-3: color-mix(in oklab, #d97f92 78%, var(--a-ink));
    --arc-4: color-mix(in oklab, #86ad5f 78%, var(--a-ink));
    --arc-5: color-mix(in oklab, #7397d6 78%, var(--a-ink));
    --arc-6: color-mix(in oklab, #cf955a 78%, var(--a-ink));
    display: grid;
    gap: 0.6rem;
    margin: 0.75rem 0;
    min-width: 0;
  }
  /* Night (red) mode: every line red, told apart by the key and by tapping. */
  :global(:root[data-theme="night"]) .arcs {
    --arc-1: #ff7a5c;
    --arc-2: #ffb199;
    --arc-3: #d9533a;
    --arc-4: #ff9a6b;
    --arc-5: #ffc4b0;
    --arc-6: #c2452f;
  }
  .chart { width: 100%; min-width: 0; position: relative; }
  .chart svg { touch-action: pan-y; cursor: crosshair; }
  .pick-line { stroke: var(--a-ink); stroke-width: 1; stroke-dasharray: 3 3; pointer-events: none; }
  .pick-tick { fill: currentColor; stroke: var(--a-ink); stroke-width: 1; pointer-events: none; }
  .pick {
    position: absolute; bottom: calc(100% + 4px); z-index: 2;
    display: grid; gap: 0.1rem; width: max-content; max-width: min(18rem, 100%); box-sizing: border-box;
    background: var(--a-raised); border: 1px solid var(--a-edge); border-radius: 8px;
    padding: 0.35rem 0.55rem; font-size: 0.85rem; line-height: 1.3; pointer-events: none;
  }
  .pick-when { font-weight: 700; color: var(--a-ink); font-variant-numeric: tabular-nums; }
  .pick-what { display: flex; align-items: baseline; gap: 0.35rem; overflow-wrap: anywhere; }
  .pick-what .swatch { width: 8px; height: 8px; margin: 0; flex: none; align-self: center; }
  svg { display: block; overflow: visible; }
  .chart svg { width: 100%; height: auto; }
  .grid { stroke: var(--a-line); stroke-width: 1; }
  .base { stroke: var(--a-line); stroke-width: 1; }
  .tick { stroke: var(--a-muted); stroke-width: 1; }
  .axis { fill: var(--a-muted); font-size: 11px; font-variant-numeric: tabular-nums; }
  .now { stroke: var(--a-ink); stroke-width: 1.5; }
  .now-label { fill: var(--a-ink); font-size: 11px; font-weight: 700; }
  .line { fill: none; stroke: currentColor; stroke-width: 2.25; stroke-linejoin: round; }
  .line.untiered { stroke-dasharray: 6 4; }
  .band { fill: currentColor; fill-opacity: 0.18; stroke: none; }
  .block { fill: currentColor; fill-opacity: 0.14; stroke: currentColor; stroke-dasharray: 3 4; }
  .preview { fill: none; stroke: currentColor; stroke-width: 1.5; stroke-opacity: 0.3; stroke-dasharray: 4 4; }
  .tail { fill: none; stroke: currentColor; stroke-width: 2; stroke-dasharray: 2 5; stroke-linecap: round; }
  .dot { fill: currentColor; }
  .moment { fill: var(--a-bg); stroke: var(--a-ink); stroke-width: 1.5; }

  .key { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .key button {
    display: inline-flex; align-items: center; gap: 0.45rem;
    font: inherit; font-size: 0.88rem; color: inherit;
    background: transparent; border: 1px solid var(--a-line); border-radius: 8px;
    padding: 0.3rem 0.6rem 0.3rem 0.45rem; min-height: 40px; cursor: pointer; text-align: left;
  }
  .key button:hover, .key button[aria-expanded="true"] { border-color: var(--a-edge); background: var(--a-raised); }
  .key button:focus-visible { outline: 2px solid var(--focus, var(--a-accent)); outline-offset: 2px; }
  .key svg { width: 30px; height: 14px; flex: none; }
  .key .nm { color: var(--a-ink); font-weight: 600; }
  .key .sub { color: var(--a-muted); font-variant-numeric: tabular-nums; }
  .key .i {
    width: 16px; height: 16px; border-radius: 50%; border: 1px solid var(--a-edge);
    display: inline-grid; place-items: center; font-size: 10px; font-weight: 700; color: var(--a-muted); flex: none;
  }
  .about {
    background: var(--a-raised); border: 1px solid var(--a-edge); border-radius: 10px;
    padding: 0.6rem 0.75rem; font-size: 0.9rem; line-height: 1.45; max-width: 66ch;
  }
  .about p { margin: 0.3rem 0 0; color: var(--a-muted); }

  .rows-h { margin: 0.4rem 0 0; font-size: 0.95rem; }
  .rows { list-style: none; margin: 0; padding: 0; }
  .rows li {
    display: grid; grid-template-columns: 10px minmax(0, 1fr) auto; gap: 0.25rem 0.6rem; align-items: start;
    padding: 0.5rem 0; border-top: 1px solid var(--a-line); font-size: 0.92rem;
  }
  .rows li:first-child { border-top: 0; }
  .swatch { width: 10px; height: 10px; border-radius: 50%; margin-top: 0.4rem; }
  .what { min-width: 0; }
  .muted { color: var(--a-muted); font-variant-numeric: tabular-nums; }
  .tier { font-size: 0.78rem; color: var(--a-muted); border: 1px solid var(--a-line); border-radius: 6px; padding: 0 0.35rem; white-space: nowrap; }
  .detail { color: var(--a-muted); font-size: 0.86rem; margin-top: 0.15rem; }
  .pill {
    font-size: 0.78rem; font-weight: 700; padding: 0.1rem 0.55rem; border-radius: 999px; white-space: nowrap;
    border: 1px solid var(--a-edge); color: var(--a-ink);
  }
  .pill.peak { background: var(--a-accent); color: var(--a-on-accent); border-color: var(--a-accent); }
  .pill.coming, .pill.down { background: var(--a-raised); }
  .pill.after { border-style: dashed; }
  .pill.unknown { border-style: dotted; }
  .pill.past, .pill.wait { color: var(--a-muted); border-color: var(--a-line); }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .actions:empty { display: none; }
  .act {
    font: inherit; font-size: 0.88rem; color: var(--a-ink); cursor: pointer;
    background: transparent; border: 1px solid var(--a-edge); border-radius: 8px;
    padding: 0.35rem 0.75rem; min-height: 40px;
  }
  .act:hover { background: var(--a-raised); }
  .act:focus-visible { outline: 2px solid var(--focus, var(--a-accent)); outline-offset: 2px; }
  .fine { margin: 0; font-size: 0.8rem; color: var(--a-muted); }
  @media (max-width: 420px) {
    .rows li { grid-template-columns: 10px minmax(0, 1fr); }
    .pill { grid-column: 2; justify-self: start; }
  }
</style>
