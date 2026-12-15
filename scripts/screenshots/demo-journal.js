// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// The web demo's journal: the recorded one (record-demo.mjs), plus whatever a
// visitor adds, kept in this page's memory and nowhere else. Reloading starts
// over. It answers the journal commands static-ipc.js is asked, the way
// src-tauri/src/db.rs does.
//
// What it must not do is judge a dose. Warnings, what an amount means and what
// a name means all come from the app's own checker (`engine`, the WebAssembly
// one phones use). With no checker, a dose says it wasn't checked.
//
// A plain script, like static-ipc.js, so it can load before the app; demo-journal
// .test.mjs runs it in Node.
globalThis.FNDemoJournal = (snapshot, engine, now = () => Date.now()) => {
  const entries = new Map(Object.values(snapshot.experiences).map((e) => [e.id, e]));
  const recorded = new Map(snapshot.fixed.list_experiences.map((e) => [e.id, e]));
  let plans = snapshot.fixed.list_plans ?? [];
  let unitKinds = [];

  const top = (xs) => Math.max(0, ...xs.map((x) => x.id));
  const all = [...entries.values()];
  let last = { entry: top(all), dose: top(all.flatMap((e) => e.doses)), moment: top(all.flatMap((e) => e.timeline)), plan: top(plans), unit: 0 };
  const nextId = (k) => ++last[k];

  const text = (v) => (v == null ? "" : String(v));
  const low = (v) => text(v).trim().toLowerCase();
  const stamp = () => new Date(now()).toISOString().slice(0, 19).replace("T", " ");
  const minutes = (iso) => {
    const t = Date.parse(iso);
    return Number.isFinite(t) ? Math.floor(t / 1000) / 60 : null;
  };
  const by = (k) => (a, b) => (a[k] < b[k] ? -1 : a[k] > b[k] ? 1 : 0);

  // ---- the checker ----
  const UNCHECKED = "The checker couldn't load in this browser, so this dose wasn't checked against anything. That doesn't mean it's safe.";
  const checked = (d) => ({
    substance_name: d.substance_name,
    amount: d.amount ?? null,
    unit: text(d.unit),
    route: text(d.route),
    form: text(d.form),
    per_unit: d.per_unit ?? null,
    per_unit_unit: text(d.per_unit_unit),
    at_min: minutes(d.taken_at),
  });
  const profiled = (d) => ({ ...d, profile: engine ? engine("dose_profile", { dose: checked(d) }) : null });
  const meaning = new Map();
  /** The substance a name means, lowercased: "shrooms" and "Psilocybin Mushrooms" are one. */
  const key = (name) => {
    const n = low(name);
    if (!meaning.has(n)) meaning.set(n, low((engine && engine("canonical_name", { name: text(name).trim() })) || name));
    return meaning.get(n);
  };
  function warningsFor(entry, dose) {
    if (!engine) return [{ severity: "caution", a: dose.substance_name, b: "", message: UNCHECKED, advice: [] }];
    // A day's total counts your own entries together; someone you sat for is
    // counted on their own.
    const at = Date.parse(dose.taken_at);
    const day = (entry.sitting ? [entry] : [...entries.values()].filter((e) => !e.sitting))
      .flatMap((e) => e.doses)
      .filter((d) => Math.abs(Date.parse(d.taken_at) - at) <= 24 * 3_600_000);
    return engine("dose_warnings", { new: checked(dose), doses: entry.doses.map(checked), day: day.map(checked) });
  }

  // ---- entries ----
  const GONE = "That entry isn't in the demo journal.";
  function entry(id) {
    const e = entries.get(id);
    if (!e) throw GONE;
    return e;
  }
  function session(id, what) {
    const e = entry(id);
    if (e.kind === "note") throw `This entry is a plain note, not an experience — it can't have ${what}.`;
    return e;
  }
  const row = ({ doses, timeline, ...e }) => e;
  function holding(list, id) {
    for (const e of entries.values()) {
      const i = e[list].findIndex((x) => x.id === id);
      if (i >= 0) return { e, i };
    }
    throw "That isn't in the demo journal any more.";
  }

  // Whether an ended entry asks for a write-up: one with a psychedelic, an
  // entactogen, a dissociative or something unfamiliar, or with no doses. Only
  // sorts the journal list (ASKS_FOR_WRITEUP in stats.rs).
  const asks = new Map();
  for (const e of recorded.values()) if (e.substances.length === 1) asks.set(low(e.substances[0]), e.writeup_expected);
  function asksForWriteup(name) {
    const n = low(name);
    if (!asks.has(n)) {
      const labels = ((engine && engine("pw_lookup", { name })) || {}).psychoactive ?? [];
      const everyday = /^(stimulant|depressant|sedative|hypnotic|gabaergic|opioid|cannabinoid)$/i;
      asks.set(n, !labels.some((l) => everyday.test(l)) || labels.some((l) => /^(psychedelic|entheogen|entactogen|empathogen|dissociative)$/i.test(l)));
    }
    return asks.get(n);
  }
  function summary(e) {
    const substances = [...new Set(e.doses.map((d) => d.substance_name))].sort();
    return { ...row(e), substances, dose_count: e.doses.length, writeup_expected: !substances.length || substances.some(asksForWriteup) };
  }

  const detailOf = (d) => ({
    form: text(d.form),
    per_unit: d.per_unit ?? null,
    per_unit_unit: text(d.per_unit_unit),
    unit_label: text(d.unit_label),
    estimate: d.estimate ?? null,
    estimate_unit: text(d.estimate_unit),
    strain: text(d.strain).trim(),
  });

  const commands = {
    list_experiences: () => [...entries.values()].map(summary).sort((a, b) => by("started_at")(b, a)),
    get_experience: ({ id }) => {
      const e = entry(id);
      return { ...e, doses: [...e.doses].sort(by("taken_at")), timeline: [...e.timeline].sort(by("at")) };
    },
    create_experience: ({ input }) => {
      const kind = input.kind === "note" ? "note" : "session";
      const e = {
        id: nextId("entry"),
        kind,
        title: text(input.title),
        intention: text(input.intention),
        setting: text(input.setting),
        notes: "",
        rating: null,
        started_at: input.started_at,
        ended_at: null,
        created_at: stamp(),
        writeup_skipped: false,
        sitting: kind === "session" && !!input.sitting,
        doses: [],
        timeline: [],
      };
      entries.set(e.id, e);
      return row(e);
    },
    update_experience: ({ id, update: u }) => {
      const e = entry(id);
      for (const k of ["title", "intention", "setting", "notes"]) e[k] = text(u[k]);
      e.rating = u.rating ?? null;
      e.started_at = u.started_at;
      e.ended_at = u.ended_at ?? null;
      if (u.sitting != null && e.kind === "session") e.sitting = !!u.sitting;
      return row(e);
    },
    end_experience: ({ id, endedAt, rating, notes }) => {
      const e = session(id, "an end time or rating");
      Object.assign(e, { ended_at: endedAt, rating: rating ?? null, notes: text(notes) });
      return row(e);
    },
    set_writeup_skipped: ({ id, skipped }) => row(Object.assign(entry(id), { writeup_skipped: !!skipped })),
    delete_experience: ({ id }) => {
      entries.delete(id);
      for (const p of plans) if (p.experience_id === id) p.experience_id = null;
      return null;
    },

    log_dose: ({ input }) => {
      const e = session(input.experience_id, "doses");
      const dose = profiled({
        id: nextId("dose"),
        experience_id: e.id,
        substance_id: null,
        substance_name: input.substance_name,
        amount: input.amount ?? null,
        unit: input.unit ?? "mg",
        route: text(input.route),
        taken_at: input.taken_at,
        note: text(input.note),
        ...detailOf(input),
      });
      e.doses.push(dose);
      // Named after its first dose, if it has no name.
      if (e.doses.length === 1 && !e.title.trim()) e.title = dose.substance_name.trim();
      return { dose, warnings: warningsFor(e, dose) };
    },
    update_dose: ({ id, update: u }) => {
      const { e, i } = holding("doses", id);
      const d = { ...e.doses[i], substance_name: u.substance_name, amount: u.amount ?? null, unit: text(u.unit), route: text(u.route), taken_at: u.taken_at, note: text(u.note) };
      if (u.detail) Object.assign(d, detailOf(u.detail));
      return (e.doses[i] = profiled(d));
    },
    delete_dose: ({ id }) => {
      const { e, i } = holding("doses", id);
      e.doses.splice(i, 1);
      return null;
    },

    add_timeline_event: ({ input }) => {
      const e = session(input.experience_id, "timeline events");
      const t = { id: nextId("moment"), experience_id: e.id, at: input.at, note: text(input.note), mood: text(input.mood), intensity: input.intensity ?? null };
      e.timeline.push(t);
      return t;
    },
    update_timeline_event: ({ id, update: u }) => {
      const { e, i } = holding("timeline", id);
      return Object.assign(e.timeline[i], { at: u.at, note: text(u.note), mood: text(u.mood), intensity: u.intensity ?? null });
    },
    delete_timeline_event: ({ id }) => {
      const { e, i } = holding("timeline", id);
      e.timeline.splice(i, 1);
      return null;
    },

    // ---- plans (plans.rs) ----
    list_plans: () => [...plans].sort((a, b) => by("starts_at")(a, b) || a.id - b.id),
    save_plan: ({ plan: p }) => {
      if (!text(p.starts_at).trim()) throw "When is it meant to start? Give a date and time.";
      const old = p.id != null ? plans.find((x) => x.id === p.id) : null;
      if (p.id != null && !old) throw "That plan has been discarded, so it can't be saved. Start a new one.";
      const saved = {
        id: old?.id ?? nextId("plan"),
        title: text(p.title).trim(),
        starts_at: p.starts_at.trim(),
        intention: text(p.intention),
        setting: text(p.setting),
        company: text(p.company),
        people:
          p.company === "solo"
            ? []
            : (p.people ?? [])
                .map((w) => ({ id: w.id, name: text(w.name).trim() }))
                .filter((w, i, all) => w.name && all.findIndex((x) => x.id === w.id) === i),
        share: { copy: !!p.share?.copy, amounts: !!p.share?.copy && !!p.share?.amounts },
        limits: text(p.limits),
        doses: (p.doses ?? [])
          .filter((d) => low(d.substance_name))
          .map((d) => ({
            substance_name: d.substance_name.trim(),
            amount: d.amount ?? null,
            unit: text(d.unit).trim(),
            route: text(d.route).trim(),
            offset_min: d.offset_min ?? 0,
            note: text(d.note).trim(),
          }))
          .sort((a, b) => a.offset_min - b.offset_min),
        prep: {
          done: [...new Set(p.prep?.done ?? [])],
          own: (p.prep?.own ?? []).map((o) => ({ text: text(o.text).trim(), done: !!o.done })).filter((o) => o.text),
        },
        experience_id: old?.experience_id ?? null,
        not_happened: old?.not_happened ?? false,
        created_at: old?.created_at ?? stamp(),
        updated_at: stamp(),
      };
      plans = [...plans.filter((x) => x !== old), saved];
      return saved;
    },
    link_plan: ({ id, outcome }) => {
      const p = plans.find((x) => x.id === id);
      if (!p) throw "That plan has been discarded.";
      if (outcome.kind === "was") {
        const e = entries.get(outcome.experience_id);
        if (!e) throw "That trip report isn't in your journal any more.";
        if (e.kind !== "session") throw "That's a note, not a trip report.";
        if (e.sitting) throw "That trip report was kept as a sitter: its doses are someone else's.";
      }
      p.experience_id = outcome.kind === "was" ? outcome.experience_id : null;
      p.not_happened = outcome.kind === "not_happened";
      return p;
    },
    delete_plan: ({ id }) => {
      plans = plans.filter((x) => x.id !== id);
      return null;
    },

    // ---- what a dose form suggests ----
    list_strains: ({ substance }) => {
      const k = key(substance);
      const out = [];
      const doses = [...entries.values()].flatMap((e) => e.doses).filter((d) => low(d.strain) && key(d.substance_name) === k);
      for (const d of doses.sort((a, b) => by("taken_at")(b, a) || b.id - a.id)) if (!out.some((s) => low(s) === low(d.strain))) out.push(d.strain.trim());
      return out;
    },
    list_unit_kinds: ({ substance }) => unitKinds.filter((u) => u.substance === key(substance)).sort((a, b) => low(a.label).localeCompare(low(b.label))),
    save_unit_kind: ({ substance, kind }) => {
      if (!low(kind.label) || !low(substance)) throw "Give it a name.";
      if (!(kind.per_unit > 0)) throw "Give the amount in each.";
      const old = unitKinds.find((u) => u.substance === key(substance) && low(u.label) === low(kind.label));
      const u = { id: old?.id ?? nextId("unit"), substance: key(substance), label: kind.label.trim(), per_unit: kind.per_unit, per_unit_unit: text(kind.per_unit_unit) };
      unitKinds = [...unitKinds.filter((x) => x !== old), u];
      return u;
    },
    delete_unit_kind: ({ id }) => {
      unitKinds = unitKinds.filter((u) => u.id !== id);
      return null;
    },

    // ---- the checker ----
    check_combo: ({ names, doses }) => {
      if (!engine) throw "The checker couldn't load in this browser, so nothing was checked. That doesn't mean it's safe.";
      return doses?.length ? engine("timed_warnings", { doses }) : engine("check_combo", { names });
    },
    canonical_name: ({ name }) => (engine ? engine("canonical_name", { name }) : null),
    pw_lookup: ({ name }) => {
      const n = text(name).toLowerCase();
      if (n in snapshot.pw) return snapshot.pw[n];
      return engine ? engine("pw_lookup", { name: text(name) }) : null;
    },
  };
  const WRITES = /^(create|update|end|set|delete|log|add|save|link)_/;

  return {
    has: (cmd) => Object.hasOwn(commands, cmd),
    writes: (cmd) => WRITES.test(cmd),
    // Copies in and out: the page must never hold the journal's own objects.
    call: (cmd, args = {}) => structuredClone(commands[cmd](structuredClone(args)) ?? null),
  };
};
