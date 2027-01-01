// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// The active-arcs chart's drawing, worked out once: where each line, band,
// tail, tick and moment goes, in chart pixels, with the axes. ActiveArcs.svelte
// draws it as SVG, and the PDFs (pdf.ts) draw the same lines on paper, so the
// two can't drift. arcs.ts has the model; this only lays it out.

import type { Dose, PwInfo, TimelineEvent } from "./api";
import {
  DRINKS_TOP,
  TIERS,
  TIER_HEIGHT,
  amountAt,
  bounds,
  buildSeries,
  clock,
  clockHour,
  combined,
  drinksClearAt,
  drinksTrack,
  feltUpTo,
  heightFor,
  isActive,
  nowWindow,
  soonDoses,
  windowOf,
  type Series,
} from "./arcs.ts";
import { CACTUS_RANGES_FROM, isCactus } from "./dosedetail.ts";

/** A dose's tick on the time axis, for reading off its exact time. */
export type Mark = { t: number; x: number; color: string; what: string; detail: string };

/** The after-effects' height at `t`: easing up from nothing at `from` to a
 *  low lift by `full`, then easing back down to nothing by `until`. Drawing
 *  only; after-effects aren't dose. */
export function afterLift(t: number, from: number, full: number, until: number): number {
  const lift = 0.06;
  const ease = (v: number) => { const c = Math.max(0, Math.min(1, v)); return c * c * (3 - 2 * c); };
  if (t <= from || t >= until) return 0;
  if (t < full) return lift * ease((t - from) / Math.max(1, full - from));
  return lift * (1 - ease((t - full) / Math.max(1, until - full)));
}

/** The names whose reference entries the chart needs: each dose's, and
 *  Mescaline's when there's cactus, whose ranges a cactus dose's mescaline
 *  estimate is read against. */
export function namesFor(doses: Dose[]): string[] {
  return [
    ...doses.map((d) => d.substance_name.trim()),
    ...(doses.some((d) => isCactus(d.substance_name)) ? [CACTUS_RANGES_FROM] : []),
  ];
}

/** Every reference entry the chart needs, looked up, keyed by lowercase name;
 *  null for one there's none for or whose lookup failed. */
export async function lookupAll(doses: Dose[], lookup: (name: string) => Promise<PwInfo | null>): Promise<Record<string, PwInfo | null>> {
  const out: Record<string, PwInfo | null> = {};
  const names = [...new Set(namesFor(doses).filter(Boolean).map((n) => n.toLowerCase()))];
  await Promise.all(
    names.map((k) =>
      lookup(k)
        .then((i) => (out[k] = i ?? null))
        .catch(() => (out[k] = null)),
    ),
  );
  return out;
}

/** The time the chart is drawn as of. Whole minutes, so it isn't redrawn every
 *  second, but never before a dose already taken: one logged just now shows at
 *  once rather than at the next minute. `clock` is the actual time, for a `now`
 *  that ticks slowly. A finished report is drawn as of its last dose at the
 *  earliest, so every arc is whole. */
export function minuteFor(doses: Dose[], now: number, past: boolean, clock = now): number {
  const upTo = past ? Infinity : Math.max(now, clock);
  const at = doses.map((d) => Date.parse(d.taken_at)).filter((t) => Number.isFinite(t) && t <= upTo);
  return Math.max(Math.floor(now / 60_000) * 60_000, ...at);
}

/** What a live chart draws: what's active now, and what's logged but not felt yet. */
export const isShown = (s: Series, now: number) => isActive(s, now) || soonDoses(s, now).length > 0;

/** What the chart draws and as of when, as ActiveArcs works it out: a finished
 *  trip report (`past`) is drawn whole; a live one only what's active now or
 *  soon. Colours follow `series`, the full list. */
export function arcModel(doses: Dose[], infos: Record<string, PwInfo | null | undefined>, now: number, past: boolean) {
  const minute = minuteFor(doses, now, past);
  const series = buildSeries(doses, (n) => infos[n.trim().toLowerCase()]);
  const drawn = past ? series : series.filter((s) => isShown(s, minute));
  return { minute, series, drawn };
}

export interface ChartIn {
  /** Every series, for the window of a finished report. */
  series: Series[];
  /** The ones to draw. */
  drawn: Series[];
  minute: number;
  past: boolean;
  /** Chart width in pixels (at least 280); under 520 is drawn narrow. */
  width: number;
  moments: TimelineEvent[];
  colorFor: (s: Series) => string;
  titleOf: (s: Series) => string;
}

/** The chart laid out: path strings use only M, L and Z, in chart pixels. */
export function arcChart(o: ChartIn) {
  const { series, drawn, minute, past, moments, colorFor, titleOf } = o;
  const W = Math.max(280, o.width);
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
    // The solid line is the doses that may be felt by now. Any newer ones are
    // added in `preview`, the dotted line, from where it leaves the solid one.
    const upTo = past ? minute : feltUpTo(s, minute);
    const lastNow = past || isActive(s, minute) ? s.doses.filter((d) => d.at <= upTo).at(-1) : undefined;
    // `path` is every point of the line as drawn (solid and dotted tail), so a
    // moment can be put on the line itself rather than on a second reckoning of it.
    const base = { s, color: colorFor(s), line: "", band: "", tail: "", preview: "", path: [] as [number, number][], marker: null as null | { x: number; y: number; to: number } };
    const tick = s.doses.map((d) => ({ x: x(d.at), future: d.at > minute }));
    const soon = past ? [] : soonDoses(s, minute);
    const lastSoon = soon.at(-1);
    const dotted = (list: [number, number][]) => {
      const solid = base.path;
      const i = list.findIndex(([, b], j) => !solid[j] || Math.abs(solid[j][1] - b) > 0.75);
      if (i < 0) return;
      base.preview = live(list.slice(Math.max(0, i - 1)));
      // Moments sit on the dotted line when it's the only one.
      if (!solid.length) base.path = list;
    };
    if (s.kind === "drinks") {
      if (lastNow) {
        const clear = drinksClearAt(s, upTo);
        const track: [number, number][] = drinksTrack(s, clear ? Math.min(t1, clear) : t1, upTo, step).map(([t, v]) => [x(t), y(heightFor(s, v))]);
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
      if (lastSoon) dotted(drinksTrack(s, t1, lastSoon.at, step).map(([t, v]) => [x(t), y(heightFor(s, v))]));
    } else if (s.kind === "shape") {
      const start = s.doses[0].at;
      const slow = bounds(s.stages, 1);
      const mid = bounds(s.stages, 0.5);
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
            const a = combined(s, t, 0, upTo);
            const b = combined(s, t, 1, upTo);
            up.push([x(t), y(heightFor(s, Math.max(a, b)))]);
            dn.push([x(t), y(heightFor(s, Math.min(a, b)))]);
          }
          const h = heightFor(s, combined(s, t, 0.5, upTo));
          middle.push([x(t), y(tailUntil ? Math.max(h, afterLift(t, peakEnd, solidEnd, tailUntil)) : h)]);
          if (t <= solidEnd) solid++;
        }
        // Softened whole, then cut, so the solid line ends where it would have
        // and the dotted tail picks up from its last point.
        const taken = s.doses.filter((d) => d.at <= upTo).map((d) => d.at);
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
      if (lastSoon) {
        const end = Math.min(t1, lastSoon.at + slow.off * 3_600_000);
        const p: [number, number][] = [];
        for (let t = start; t <= end; t += step) p.push([x(t), y(heightFor(s, combined(s, t, 0.5, lastSoon.at)))]);
        dotted(soft(p, s, s.doses.filter((d) => d.at <= lastSoon.at).map((d) => d.at)));
      }
    } else if (s.kind === "block") {
      const on = s.stages.onset ? ((s.stages.onset[0] + s.stages.onset[1]) / 2) * 3_600_000 : 0;
      if (lastSoon) {
        const top = y(heightFor(s, amountAt(s, Math.max(minute, lastSoon.at), lastSoon.at)));
        const from = x(lastSoon.at + on);
        const to = x(lastSoon.at + s.stages.total![1] * 3_600_000);
        base.preview = `M${from},${y(0)}L${from},${top}L${to},${top}L${to},${y(0)}`;
        base.path = [[from, top], [to, top]];
      }
      if (!lastNow) return { ...base, ticks: tick };
      const h = heightFor(s, amountAt(s, minute, upTo));
      const a = x(lastNow.at + on);
      const b = x(lastNow.at + s.stages.total![0] * 3_600_000);
      const c = x(lastNow.at + s.stages.total![1] * 3_600_000);
      base.band = `M${a},${y(0)}L${a},${y(h)}L${c},${y(h)}L${c},${y(0)}Z`;
      base.line = `M${a},${y(0)}L${a},${y(h)}L${b},${y(h)}`;
      // Flat across the block's top, out to the end of its band.
      base.path = [[a, y(h)], [c, y(h)]];
    } else if (s.kind === "marker" && (lastNow ?? lastSoon)) {
      const at = (lastNow ?? lastSoon)!.at;
      base.marker = { x: x(at), y: y(0.5), to: x(Math.max(minute, at + 1_800_000)) };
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
}
