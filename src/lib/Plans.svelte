<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Plans: an experience laid out before it happens (ROADMAP.md, "Shipped
  in v0.40.0: Plan"). Its own section, never mixed in with trip reports, and nothing
  planned ever counts as taken (plans.rs keeps planned doses out of `doses`).

  The rule this screen keeps: inform, don't prescribe. Each substance shows the
  reference's ranges, timings and listed interactions as soon as it's added; the
  amount box starts empty, and once something is typed the screen says where it
  falls. Nothing here proposes an amount, a tier to aim for or a redose. And no
  "all clear": a plan with no combination notes says plainly that this isn't
  the same as safe.

  Used by the desktop and the phone, so the two can't drift. It styles itself
  from whichever page hosts it, falling back between the two pages' variables.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    checkCombo,
    deletePlan,
    getExperience,
    linkPlan,
    createExperience,
    listExperiences,
    listPlans,
    pwLookup,
    savePdfFile,
    savePlan,
    tagPeople,
    tagPlan,
    tagPlanAnswer,
    tagPlanInbox,
    tagPlanSent,
    type Dose,
    type ExperienceDetail,
    type ExperienceSummary,
    type IncomingPlanTag,
    type SentPlanTag,
    type Plan,
    type PlanOutcome,
    type PlanCompany,
    type PlanIn,
    type PlanPerson,
    type PlannedDose,
    type PwInfo,
    type TagPerson,
    type Warning,
  } from "$lib/api";
  import {
    OFFSETS,
    PREP,
    arcDoses,
    assumptions,
    blankDose,
    blankPlan,
    blankPrep,
    candidates,
    checkInput,
    fromLocalInput,
    fromTagged,
    planSendTo,
    planTagState,
    planTagsToSync,
    taggedDoseLines,
    taggedPrepDone,
    hasRanges,
    heavyText,
    isPast,
    isPsychedelic,
    offsetText,
    planLabel,
    rangeText,
    rangesFrom,
    readAmount,
    roaFor,
    routesOf,
    showsPrep,
    substancesOf,
    toLocalInput,
  } from "$lib/plan";
  import { clock } from "$lib/arcs";
  import { recentDoses } from "$lib/quicklog";
  import { ownLive } from "$lib/livereport";
  import { shown as nameShown } from "$lib/discreet.svelte";
  import ActiveArcs from "$lib/ActiveArcs.svelte";
  import RiskNotes from "$lib/RiskNotes.svelte";
  import SubstanceInput from "$lib/SubstanceInput.svelte";
  import DateTimeField from "$lib/DateTimeField.svelte";
  import PlanCompare from "$lib/PlanCompare.svelte";
  import { ALL_PLAN_PARTS, planPdf, planPdfFilename, type ArcInfos, type PlanPdfParts } from "$lib/pdf";
  import { lookupAll } from "$lib/arcchart";

  let {
    variant = "desk",
    onStart,
  }: {
    variant?: "desk" | "phone";
    /** "Start trip report": the page opens the new report's live view, with the
     *  first planned dose filled in to log once it's taken. Without it, no button. */
    onStart?: (started: { experienceId: number; dose: PlannedDose | null }) => void | Promise<void>;
  } = $props();

  // ---- the list
  let plans = $state<Plan[] | null>(null);
  let loadErr = $state("");
  async function load() {
    loadErr = "";
    try {
      plans = await listPlans();
    } catch (e) {
      loadErr = String(e);
      plans ??= [];
    }
  }
  const now = Date.now();
  const coming = $derived((plans ?? []).filter((p) => !isPast(p, now)));
  const passed = $derived((plans ?? []).filter((p) => isPast(p, now)).reverse());
  const groups = $derived<[string, Plan[]][]>([
    ["Happening now", (plans ?? []).filter(isLive)],
    ["Coming up", coming.filter((p) => !isLive(p))],
    ["Already past", passed.filter((p) => !isLive(p))],
  ]);

  // Doses logged lately, so what may still be active counts in a plan's check.
  let recent = $state<Dose[]>([]);
  /** The journal's entries, for picking the trip report a plan was for. */
  let entries = $state<ExperienceSummary[]>([]);
  /** Your own live trip report, if one is going. */
  const liveNow = $derived(ownLive(entries));
  /** Whether a plan's trip report is still live. */
  function isLive(p: { experience_id?: number | null }): boolean {
    return p.experience_id != null && entries.some((e) => e.id === p.experience_id && e.kind === "session" && !e.ended_at);
  }
  /** Everyone else on the server, for tagging under "Who'll be there". Empty with
   *  no server, or one that can't be reached: then there's nobody to tag. */
  let tagWho = $state<TagPerson[]>([]);
  /** Who can be tagged now: the same people dose tagging offers, those you and
   *  they have each let the other tag. */
  const partners = $derived(tagWho.filter((p) => p.you_allow && p.they_allow));
  /** Their name now if the server knows it, else the one saved with the plan. */
  const personName = (w: PlanPerson) => tagWho.find((p) => p.id === w.id)?.name || w.name;
  /** Plan tags you sent (newest first), and plans you were tagged in. */
  let planSent = $state<SentPlanTag[]>([]);
  let planIn = $state<IncomingPlanTag[]>([]);
  /** Quietly: no server, or one that can't be reached, means nobody to tag. */
  async function loadTags() {
    try {
      tagWho = (await tagPeople()).people;
      if (!tagWho.length) return;
      [planSent, planIn] = await Promise.all([tagPlanSent(), tagPlanInbox()]);
    } catch {
      /* nothing to tag with right now */
    }
  }
  onMount(() => {
    void load();
    void loadTags();
    listExperiences()
      .then((all) => {
        entries = all;
        return recentDoses(all, Date.now());
      })
      .then((d) => (recent = d))
      .catch(() => {});
  });

  // ---- one plan being edited
  let draft = $state<PlanIn | null>(null);
  /** The draft as last saved (or opened), to know whether leaving loses anything. */
  let savedAs = $state("");
  let startLocal = $state("");
  let saving = $state(false);
  let saveMsg = $state("");
  let saveErr = $state("");
  let confirmDiscard = $state(false);
  let confirmLeave = $state(false);

  /** What counts as a change: the fields a plan saves, blank rows left out. */
  const snapshot = (p: PlanIn) =>
    JSON.stringify([
      p.id ?? null,
      p.title,
      p.starts_at,
      p.intention,
      p.setting,
      p.company,
      (p.people ?? []).map((w) => w.id).sort((a, b) => a - b),
      p.limits,
      p.doses.filter((d) => d.substance_name.trim()).map(tidy),
      [...(p.prep?.done ?? [])].sort(),
      (p.prep?.own ?? []).filter((o) => o.text.trim()).map((o) => [o.text.trim(), o.done]),
    ]);

  // ---- tagging people in this plan (tagging.rs): sent when the plan is saved
  /** Who was in the plan when it was opened or last saved: they aren't sent it
   *  again on every save (planSendTo). */
  let peopleBefore = $state<number[]>([]);
  /** Declined, and the person tapped "Tag again". */
  let again = $state<number[]>([]);
  /** A send that failed, to try again on the next save. */
  let retry = $state<number[]>([]);
  /** Unsaved changes, or someone to tag again: leaving would lose them. */
  const dirty = $derived(!!draft && (snapshot(draft) !== savedAs || again.length > 0));
  let tagErr = $state("");
  /** Who the next save sends this plan to. */
  const willSend = $derived(
    draft
      ? planSendTo({
          planId: draft.id ?? -1,
          tagged: draft.people.map((w) => w.id),
          before: peopleBefore,
          partners: partners.map((p) => p.id),
          sent: planSent,
          again,
          retry,
        })
      : [],
  );
  /** What a tagged person's chip says about their tag. */
  function tagNote(id: number): string {
    if (!draft) return "";
    const st = planTagState(planSent, draft.id, id);
    if (st === "waiting") return dirty ? "gets your changes when you save" : "waiting";
    if (willSend.includes(id)) return "sent when you save";
    if (st === "accepted") return "added it";
    if (st === "declined") return "declined";
    return "";
  }
  /** Something is, or will be, sent to someone in this plan: only then is there a
   *  choice of what they get. Someone named in your copy of a plan they tagged
   *  you in isn't sent it back. */
  const sharing = $derived(
    !!draft && draft.people.some((w) => willSend.includes(w.id) || planTagState(planSent, draft?.id, w.id) !== "none"),
  );
  const anyAdded = $derived(!!draft && draft.people.some((w) => planTagState(planSent, draft?.id, w.id) === "accepted"));

  /** After a save: send to whoever should get it, take back a waiting tag from
   *  anyone untagged. A failure leaves the plan saved and says so. */
  async function syncTags(p: Plan): Promise<string> {
    const to = willSend;
    const tagged = p.people.map((w) => w.id);
    let said = "";
    if (tagWho.length && planTagsToSync(p.id, to, planSent)) {
      const fresh = to.filter((id) => planTagState(planSent, p.id, id) !== "waiting");
      const refreshed = to.filter((id) => !fresh.includes(id));
      const names = (ids: number[]) => ids.map((id) => personName(p.people.find((w) => w.id === id)!)).join(", ");
      try {
        await tagPlan(p.id, to);
        retry = [];
        if (fresh.length) said += ` Sent to ${names(fresh)}.`;
        if (refreshed.length) said += ` ${names(refreshed)} will see this version.`;
      } catch (e) {
        retry = to;
        tagErr = `Your plan is saved, but the tag didn't go: ${e} Save again to try once more.`;
      }
      planSent = await tagPlanSent().catch(() => planSent);
    }
    again = [];
    peopleBefore = tagged;
    return said;
  }

  function open(p: PlanIn) {
    draft = structuredClone($state.snapshot(p)) as PlanIn;
    draft.prep ??= blankPrep();
    draft.people ??= [];
    peopleBefore = draft.people.map((w) => w.id);
    again = [];
    retry = [];
    tagErr = "";
    newOwn = "";
    outcomeErr = "";
    changing = false;
    pickId = null;
    showAll = false;
    linked = null;
    if (draft.experience_id != null) void loadLinked(draft.experience_id);
    savedAs = p.id != null ? snapshot(draft) : "";
    startLocal = toLocalInput(draft.starts_at);
    saveMsg = saveErr = "";
    confirmDiscard = confirmLeave = false;
    warnings = null;
    for (const d of draft.doses) void ensure(d.substance_name);
  }
  function newPlan() {
    open({ ...blankPlan(), doses: [blankDose()] });
  }
  function leave(force = false) {
    if (!force && dirty && draft && (draft.id != null || draft.doses.some((d) => d.substance_name.trim()) || draft.intention.trim())) {
      confirmLeave = true;
      return;
    }
    draft = null;
    void load();
  }

  // The start field speaks "YYYY-MM-DDTHH:MM"; the plan keeps an ISO time.
  $effect(() => {
    const iso = fromLocalInput(startLocal);
    if (draft && iso && iso !== draft.starts_at) draft.starts_at = iso;
  });
  const start = $derived(draft ? Date.parse(draft.starts_at) : NaN);

  // ---- the reference, per substance
  /** Keyed by the name ranges come from (lowercased): an entry, null when the
   *  reference has none, absent while it's being looked up. */
  let infos = $state<Record<string, PwInfo | null>>({});
  const asked = new Set<string>();
  const keyOf = (name: string) => rangesFrom(name).toLowerCase();
  const infoOf = (name: string): PwInfo | null | undefined => (name.trim() ? infos[keyOf(name)] : undefined);

  async function ensure(name: string) {
    if (!name.trim()) return;
    const key = keyOf(name);
    if (!asked.has(key)) {
      asked.add(key);
      let info: PwInfo | null = null;
      try {
        info = await pwLookup(rangesFrom(name));
      } catch {
        info = null;
      }
      infos[key] = info;
    }
    fillFromRef(name);
  }
  /** A route and a unit from the reference, for rows that have neither yet.
   *  Never an amount: that's the person's to choose. */
  function fillFromRef(name: string) {
    const info = infoOf(name);
    if (!draft || !info || !info.roas.length) return;
    for (const d of draft.doses) {
      if (keyOf(d.substance_name) !== keyOf(name)) continue;
      // A route this substance doesn't have (the row was renamed) starts over.
      if (!d.route || !info.roas.some((r) => r.name.toLowerCase() === d.route.toLowerCase())) d.route = info.roas[0].name;
      const roa = roaFor(info, d.route);
      if (roa?.units && (!d.unit || d.amount == null)) d.unit = roa.units;
    }
  }
  function changeRoute(d: PlannedDose, route: string) {
    d.route = route;
    const roa = roaFor(infoOf(d.substance_name) ?? null, route);
    if (roa?.units && d.amount == null) d.unit = roa.units;
  }

  /** Whether this row is the first for its substance: only that one shows the
   *  reference, so a booster doesn't repeat the whole table. */
  function firstOf(i: number): boolean {
    if (!draft) return false;
    const k = draft.doses[i].substance_name.trim().toLowerCase();
    return !!k && draft.doses.findIndex((d) => d.substance_name.trim().toLowerCase() === k) === i;
  }

  function addDose() {
    if (!draft) return;
    const last = draft.doses.at(-1);
    draft.doses.push(blankDose("", last?.offset_min ?? 0));
  }
  function removeDose(i: number) {
    draft?.doses.splice(i, 1);
  }

  /** What's saved for one row: an amount only when it's a real number. */
  function tidy(d: PlannedDose): PlannedDose {
    const a = d.amount as unknown;
    return { ...d, amount: typeof a === "number" && Number.isFinite(a) ? a : null };
  }

  // ---- the combination check, re-run as the plan changes
  let warnings = $state<Warning[] | null>(null);
  let counted = $state<string[]>([]);
  let checking = $state(false);
  let checkErr = $state("");
  let checkSeq = 0;
  $effect(() => {
    if (!draft) return;
    const plan = { starts_at: draft.starts_at, doses: draft.doses.map(tidy) };
    const input = checkInput(plan, recent);
    const seq = ++checkSeq;
    const t = setTimeout(async () => {
      if (input.names.length < 2) {
        if (seq === checkSeq) {
          warnings = input.names.length ? [] : null;
          counted = input.counted;
          checkErr = "";
        }
        return;
      }
      checking = true;
      try {
        const w = await checkCombo(input.names, input.doses);
        if (seq === checkSeq) {
          warnings = w;
          counted = input.counted;
          checkErr = "";
        }
      } catch (e) {
        if (seq === checkSeq) checkErr = String(e);
      } finally {
        if (seq === checkSeq) checking = false;
      }
    }, 350);
    return () => clearTimeout(t);
  });

  const planned = $derived(draft ? arcDoses({ starts_at: draft.starts_at, doses: draft.doses.map(tidy) }) : []);

  // ---- saving and discarding
  async function save() {
    if (!draft) return;
    saving = true;
    saveMsg = saveErr = "";
    try {
      const p = await savePlan({ ...$state.snapshot(draft), doses: draft.doses.map(tidy) } as PlanIn);
      const keep = draft.doses.filter((d) => d.substance_name.trim()).length ? undefined : [blankDose()];
      draft.id = p.id;
      draft.doses = keep ?? p.doses;
      draft.prep = structuredClone(p.prep);
      savedAs = snapshot(p);
      tagErr = "";
      saveMsg = "Saved." + (await syncTags(p));
    } catch (e) {
      saveErr = String(e);
    } finally {
      saving = false;
    }
  }
  // ---- starting the trip report this plan is for (owner's decision, 2026-12-15)
  let starting = $state(false);
  let startErr = $state("");
  /** Save the plan if it needs it, start a live trip report now with its name,
   *  intention and setting, and set the plan beside it. The first planned dose
   *  is handed to the page to fill in, never logged: it's logged when it's taken. */
  async function startReport() {
    if (!draft || !onStart) return;
    starting = true;
    startErr = "";
    try {
      if (dirty || draft.id == null) {
        await save();
        if (saveErr || draft.id == null) return;
      }
      const id = draft.id!;
      const e = await createExperience({
        title: draft.title.trim(),
        intention: draft.intention,
        setting: draft.setting,
        started_at: new Date().toISOString(),
      });
      // Their pick: starting from this plan says which report it's for.
      await linkPlan(id, { kind: "was", experience_id: e.id }).catch(() => {});
      const first = draft.doses.find((d) => d.substance_name.trim()) ?? null;
      draft = null;
      void load();
      await onStart({ experienceId: e.id, dose: first ? tidy(first) : null });
    } catch (e) {
      startErr = String(e);
    } finally {
      starting = false;
    }
  }

  /** Go to a live report this plan is for, where its doses are ready to log.
   *  When the report was started first, this is also what says it's for it. */
  async function goToLive(id: number) {
    if (!draft || !onStart) return;
    starting = true;
    startErr = "";
    try {
      if (dirty || draft.id == null) {
        await save();
        if (saveErr || draft.id == null) return;
      }
      await linkPlan(draft.id!, { kind: "was", experience_id: id });
      await onStart({ experienceId: id, dose: null });
    } catch (e) {
      startErr = String(e);
    } finally {
      starting = false;
    }
  }

  async function discard() {
    if (!draft) return;
    if (draft.id != null) {
      try {
        await deletePlan(draft.id);
      } catch (e) {
        saveErr = String(e);
        confirmDiscard = false;
        return;
      }
    }
    draft = null;
    void load();
  }

  // ---- the prep list: a reminder, never a gate
  /** Whether anything planned is a psychedelic, by the reference's classes:
   *  some prep items are only for those. */
  const psychedelicPlanned = $derived(!!draft && draft.doses.some((d) => isPsychedelic(infoOf(d.substance_name))));
  const prepShown = $derived(PREP.filter((i) => showsPrep(i, psychedelicPlanned)));
  let newOwn = $state("");
  function toggle(key: string) {
    if (!draft) return;
    const done = draft.prep.done;
    const i = done.indexOf(key);
    if (i >= 0) done.splice(i, 1);
    else done.push(key);
  }
  function addOwn() {
    const text = newOwn.trim();
    if (!draft || !text) return;
    if (!draft.prep.own.some((o) => o.text.trim().toLowerCase() === text.toLowerCase())) draft.prep.own.push({ text, done: false });
    newOwn = "";
  }

  // ---- the plan as a PDF (pdf.ts), to print or send: what's on the screen now
  let pdfOpen = $state(false);
  let pdfParts = $state<PlanPdfParts>({ ...ALL_PLAN_PARTS });
  let pdfBusy = $state(false);
  let pdfMsg = $state("");
  let pdfErr = $state("");
  /** The dose reference's entries for the arcs, looked up as the choices open,
   *  so sharing needn't wait on them after the tap. */
  let pdfInfos: Promise<ArcInfos> | null = null;
  function openPdf() {
    pdfOpen = !pdfOpen;
    pdfParts = { ...ALL_PLAN_PARTS };
    pdfMsg = pdfErr = "";
    pdfInfos = pdfOpen && planned.length ? lookupAll(planned, pwLookup) : null;
  }
  async function pdfBytes(): Promise<Uint8Array | null> {
    if (!draft) return null;
    // The doses as they are now, which may have changed since the choices opened.
    const infos = pdfParts.arcs && planned.length ? await (pdfInfos ?? lookupAll(planned, pwLookup)) : undefined;
    const missing = infos && planned.some((d) => !(d.substance_name.trim().toLowerCase() in infos));
    const all = missing ? await lookupAll(planned, pwLookup) : infos;
    const plan = { ...$state.snapshot(draft), doses: draft.doses.map(tidy) } as PlanIn;
    const reads = plan.doses.map((d) => {
      const r = readAmount(d, roaFor(infoOf(d.substance_name) ?? null, d.route));
      return r ? r.text : null;
    });
    return planPdf(plan, pdfParts, { reads, warnings: checkErr ? null : warnings, counted, prepKeys: prepShown.map((i) => i.key), infos: all });
  }
  /** The phone's own share sheet, where it can take a file. */
  const canShareFiles = (() => {
    if (typeof navigator === "undefined" || !navigator.canShare) return false;
    try {
      return navigator.canShare({ files: [new File([""], "x.pdf", { type: "application/pdf" })] });
    } catch {
      return false;
    }
  })();
  async function exportPdf(how: "save" | "share" | "download") {
    if (!draft) return;
    pdfMsg = pdfErr = "";
    pdfBusy = true;
    try {
      const bytes = await pdfBytes();
      if (!bytes) return;
      const name = planPdfFilename(draft);
      if (how === "save") {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const path = await save({ title: "Save this plan as a PDF", defaultPath: name, filters: [{ name: "PDF", extensions: ["pdf"] }] });
        if (!path) return;
        await savePdfFile(path.toLowerCase().endsWith(".pdf") ? path : `${path}.pdf`, bytes);
        pdfMsg = "Saved as a PDF.";
      } else {
        const file = new File([bytes as BlobPart], name, { type: "application/pdf" });
        if (how === "share") {
          try {
            await navigator.share({ files: [file], title: planLabel(draft) });
          } catch (e) {
            // Closing the share sheet isn't a failure.
            if (e instanceof DOMException && e.name === "AbortError") return;
            throw e;
          }
        } else {
          const url = URL.createObjectURL(file);
          const a = document.createElement("a");
          a.href = url;
          a.download = name;
          a.style.display = "none";
          document.body.appendChild(a);
          a.click();
          a.remove();
          setTimeout(() => URL.revokeObjectURL(url), 10_000);
        }
      }
      pdfOpen = false;
    } catch (e) {
      pdfErr = typeof e === "string" ? e : String(e);
    } finally {
      pdfBusy = false;
    }
  }

  // ---- what became of it: the person says which trip report it was for
  let linked = $state<ExperienceDetail | null>(null);
  let linkedErr = $state("");
  let changing = $state(false);
  let pickId = $state<number | null>(null);
  let showAll = $state(false);
  let outcomeBusy = $state(false);
  let outcomeErr = $state("");
  async function loadLinked(id: number) {
    linkedErr = "";
    try {
      linked = await getExperience(id);
    } catch (e) {
      linked = null;
      linkedErr = String(e);
    }
  }
  const choices = $derived(draft ? candidates(draft, entries, !showAll) : []);
  const pickable = $derived(!!draft && draft.id != null && (isPast(draft) || draft.experience_id != null || !!draft.not_happened));
  async function setOutcome(o: PlanOutcome) {
    if (!draft || draft.id == null) return;
    outcomeBusy = true;
    outcomeErr = "";
    try {
      const p = await linkPlan(draft.id, o);
      draft.experience_id = p.experience_id;
      draft.not_happened = p.not_happened;
      changing = false;
      pickId = null;
      linked = null;
      if (p.experience_id != null) await loadLinked(p.experience_id);
    } catch (e) {
      outcomeErr = String(e);
    } finally {
      outcomeBusy = false;
    }
  }
  const entryLabel = (e: Pick<ExperienceSummary, "title" | "started_at"> & { substances?: string[] }) =>
    `${e.title.trim() || (e.substances?.length ? e.substances.map(nameShown).join(" + ") : "Untitled")} · ${when(e.started_at)}`;

  /** On your own means nobody else to tag: picking it clears whoever was. */
  function pickCompany(k: PlanCompany) {
    if (!draft) return;
    draft.company = draft.company === k ? "" : k;
    if (draft.company === "solo") draft.people = [];
  }
  function tag(p: TagPerson) {
    if (draft && !draft.people.some((w) => w.id === p.id)) draft.people = [...draft.people, { id: p.id, name: p.name }];
  }
  function untag(id: number) {
    if (draft) draft.people = draft.people.filter((w) => w.id !== id);
    again = again.filter((x) => x !== id);
  }

  // ---- plans you were tagged in
  let inErr = $state("");
  let inBusy = $state(false);
  /** Save your own copy first, then say yes: if saying yes fails (they took it
   *  back meanwhile), your copy is still yours. */
  async function acceptTag(t: IncomingPlanTag) {
    inErr = "";
    inBusy = true;
    try {
      const p = await savePlan(fromTagged(t));
      await tagPlanAnswer(t.id, true).catch(() => {});
      planIn = planIn.filter((x) => x.id !== t.id);
      await load();
      open(p);
    } catch (e) {
      inErr = String(e);
    } finally {
      inBusy = false;
    }
  }
  async function declineTag(t: IncomingPlanTag) {
    inErr = "";
    await tagPlanAnswer(t.id, false).catch(() => {});
    planIn = planIn.filter((x) => x.id !== t.id);
  }

  const COMPANY: [PlanCompany, string][] = [
    ["solo", "On my own"],
    ["sitter", "With a sitter"],
    ["others", "With others"],
  ];
  const when = (iso: string) =>
    new Date(iso).toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" }) + " · " + clock(Date.parse(iso));
  const stamp = (offset: number) => (Number.isFinite(start) ? ` · ${clock(start + offset * 60_000)}` : "");
</script>

<div class="plans {variant}">
  {#if !draft}
    <!-- ============ the list ============ -->
    <section class="intro">
      <p>
        Lay out an experience before it happens: what, how much, when, and why. Each substance shows its dose ranges as you
        add it, and the combination notes come up while there's still time to change the plan.
      </p>
      <p class="muted small">Plans are kept apart from your journal. Nothing planned counts as taken.</p>
      <button type="button" class="primary" onclick={newPlan}>New plan</button>
    </section>

    {#if planIn.length}
      <!-- Plans someone else here tagged you in: add your own copy, or decline. -->
      <section class="inbox" aria-label="Plans you were tagged in">
        {#each planIn as t (t.id)}
          {@const company = COMPANY.find(([k]) => k === t.plan.company)?.[1]}
          {@const ready = taggedPrepDone(t.plan.prep)}
          <div class="tagged-plan">
            <p class="small"><strong>{t.from_name}</strong> tagged you in a plan</p>
            <p class="row-title">{t.plan.title.trim() || "Untitled plan"}</p>
            <p class="row-when">{when(t.plan.starts_at)}</p>
            <dl class="tagged-whole">
              {#if t.plan.intention.trim()}<div><dt>Why</dt><dd>{t.plan.intention}</dd></div>{/if}
              {#if t.plan.setting.trim()}<div><dt>Where</dt><dd>{t.plan.setting}</dd></div>{/if}
              {#if company}<div><dt>Who'll be there</dt><dd>{company}</dd></div>{/if}
              {#if t.plan.doses.length}
                <div>
                  <dt>What, how much, and when</dt>
                  <dd><ul class="tagged-doses">{#each taggedDoseLines(t.plan, nameShown) as line}<li>{line}</li>{/each}</ul></dd>
                </div>
              {/if}
              {#if t.plan.limits.trim()}<div><dt>Limits</dt><dd>{t.plan.limits}</dd></div>{/if}
              {#if ready.length}<div><dt>Ready so far</dt><dd>{ready.join(" · ")}</dd></div>{/if}
            </dl>
            <div class="actions">
              <button type="button" class="primary" disabled={inBusy} onclick={() => acceptTag(t)}>Add to my plans</button>
              <button type="button" class="ghost" disabled={inBusy} onclick={() => declineTag(t)}>Decline</button>
            </div>
          </div>
        {/each}
        <p class="muted small">
          Adding it makes a plan of your own, with the same time, place, doses and limits, that you can change. Your
          intention and prep list start blank. {planIn.length === 1 ? "They'll" : "Each will"} see whether you added it or
          declined, nothing more.
        </p>
        {#if inErr}<p class="err" role="alert">{inErr}</p>{/if}
      </section>
    {/if}

    {#if loadErr}<p class="err" role="alert">{loadErr}</p>{/if}
    {#if plans === null}
      <p class="muted">Loading…</p>
    {:else if !plans.length}
      <p class="muted empty">No plans yet.</p>
    {:else}
      {#each groups as [label, list]}
        {#if list.length}
          <h3 class="list-h">{label}</h3>
          <ul class="list">
            {#each list as p (p.id)}
              <li>
                <button type="button" class="row" onclick={() => open(p)}>
                  <span class="row-title">{planLabel(p, nameShown)}</span>
                  <span class="row-when">{when(p.starts_at)}</span>
                  {#if p.title.trim() && substancesOf(p).length}
                    <span class="row-subs">{substancesOf(p).map(nameShown).join(" + ")}</span>
                  {/if}
                  {#if p.people?.length}
                    <span class="row-subs">With {p.people.map(personName).join(", ")}</span>
                  {/if}
                  {#if isLive(p)}
                    <span class="row-out">Its trip report is live</span>
                  {:else if p.experience_id != null}
                    <span class="row-out">Set beside its trip report</span>
                  {:else if p.not_happened}
                    <span class="row-out">Didn't happen</span>
                  {/if}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      {/each}
    {/if}
  {:else}
    <!-- ============ one plan ============ -->
    <div class="bar">
      <button type="button" class="back" onclick={() => leave()}>‹ Plans</button>
      {#if dirty}<span class="muted small">Not saved yet</span>{/if}
    </div>
    {#if confirmLeave}
      <div class="confirm" role="alertdialog" aria-label="Leave without saving?">
        <p>Leave without saving? The changes since you last saved will be lost.</p>
        <div class="actions">
          <button type="button" class="ghost" onclick={() => (confirmLeave = false)}>Keep editing</button>
          <button type="button" class="ghost" onclick={() => leave(true)}>Leave</button>
        </div>
      </div>
    {/if}

    {#if onStart && isLive(draft) && !confirmLeave}
      <div class="live-now">
        <p>This plan's trip report is live. Log each dose there as you take it.</p>
        <button type="button" class="primary" disabled={starting || saving} onclick={() => draft?.experience_id != null && goToLive(draft.experience_id)}>Go to live trip report</button>
        {#if dirty}<p class="muted small">Your changes are saved first.</p>{/if}
        {#if startErr}<p class="err" role="alert">{startErr}</p>{/if}
      </div>
    {/if}

    <section class="block">
      <label class="field">
        <span>Name it (optional)</span>
        <input bind:value={draft.title} placeholder="e.g. Saturday at the cabin" autocomplete="off" />
      </label>
      <div class="field">
        <label for="plan-start">When it starts</label>
        <DateTimeField id="plan-start" bind:value={startLocal} variant={variant === "phone" ? "phone" : "desk"} />
      </div>
    </section>

    <section class="block">
      <h3>Why</h3>
      <label class="field">
        <span>What's your intention?</span>
        <textarea rows="3" bind:value={draft.intention} placeholder="What you hope for, or want to look at"></textarea>
      </label>
    </section>

    <section class="block">
      <h3>Where, and who's there</h3>
      <label class="field">
        <span>Setting</span>
        <textarea rows="2" bind:value={draft.setting} placeholder="Where you'll be, and what's around you"></textarea>
      </label>
      <div class="field">
        <span id="plan-company">Who'll be there</span>
        <div class="choices" role="radiogroup" aria-labelledby="plan-company">
          {#each COMPANY as [k, label]}
            <button
              type="button"
              role="radio"
              aria-checked={draft.company === k}
              class:on={draft.company === k}
              onclick={() => pickCompany(k)}>{label}</button>
          {/each}
        </div>
      </div>
      {#if draft.company !== "solo" && (draft.people.length || tagWho.length)}
        {@const untagged = partners.filter((p) => !draft?.people.some((w) => w.id === p.id))}
        <div class="field">
          <span id="plan-people">Tag someone who shares the server</span>
          {#if draft.people.length || untagged.length}
            <div class="choices" role="group" aria-labelledby="plan-people">
              {#each draft.people as w (w.id)}
                {@const note = tagNote(w.id)}
                <button type="button" class="on" aria-pressed="true" title="Untag {personName(w)}" onclick={() => untag(w.id)}>
                  ✓ {personName(w)}{#if note}<span class="tag-note">&nbsp;· {note}</span>{/if}
                </button>
                {#if planTagState(planSent, draft.id, w.id) === "declined" && !again.includes(w.id) && partners.some((p) => p.id === w.id)}
                  <button type="button" class="link" onclick={() => (again = [...again, w.id])}>Tag {personName(w)} again</button>
                {/if}
              {/each}
              {#each untagged as p (p.id)}
                <button type="button" aria-pressed="false" onclick={() => tag(p)}>Tag {p.name}</button>
              {/each}
            </div>
            {#if sharing}
              <p class="muted small share">
                They'll see the whole plan: what's planned and how much, and your intention, setting, limits and prep list,
                but not who else is tagged. They can add it to their own plans or decline, and you'll see which.{anyAdded
                  ? " Anyone who added it already keeps the version they have."
                  : ""}
              </p>
            {:else}
              <p class="muted small">Named in your plan only. Nothing is sent to {draft.people.length === 1 ? "them" : "anyone"}.</p>
            {/if}
            {#if tagErr}<p class="err" role="alert">{tagErr}</p>{/if}
          {:else}
            <p class="muted small">
              Someone shows up here once you've each let the other tag you. That's under Tagging.
            </p>
          {/if}
        </div>
      {/if}
    </section>

    <section class="block">
      <h3>What, how much, and when</h3>
      <p class="muted small">
        Name a substance and you'll see its usual dose ranges. Enter a planned dose amount, and the plan shows you what the
        expected intensity might be.
      </p>
      <ol class="doses">
        {#each draft.doses as d, i}
          {@const info = infoOf(d.substance_name)}
          {@const roa = roaFor(info ?? null, d.route)}
          {@const read = readAmount(tidy(d), roa)}
          <li class="dose">
            <div class="dose-head">
              <span class="dose-n">{i + 1}</span>
              <div class="sub">
                <SubstanceInput
                  bind:value={d.substance_name}
                  placeholder="Substance"
                  onpick={(n) => ensure(n)}
                  onblur={() => ensure(d.substance_name)} />
              </div>
              <button type="button" class="link" onclick={() => removeDose(i)} aria-label="Remove this dose">Remove</button>
            </div>

            {#if d.substance_name.trim()}
              <div class="dose-fields">
                <label class="mini">
                  <span>Amount</span>
                  <input type="number" inputmode="decimal" min="0" step="any" bind:value={d.amount} placeholder="—" />
                </label>
                <label class="mini unit">
                  <span>Unit</span>
                  <input bind:value={d.unit} placeholder="mg" autocomplete="off" autocapitalize="none" />
                </label>
                <label class="mini">
                  <span>Route</span>
                  {#if info && routesOf(info).length}
                    <select value={d.route} onchange={(e) => changeRoute(d, (e.currentTarget as HTMLSelectElement).value)}>
                      {#each routesOf(info) as r}<option value={r}>{r}</option>{/each}
                      {#if d.route && !routesOf(info).some((r) => r.toLowerCase() === d.route.toLowerCase())}
                        <option value={d.route}>{d.route}</option>
                      {/if}
                    </select>
                  {:else}
                    <input bind:value={d.route} placeholder="oral" autocomplete="off" autocapitalize="none" />
                  {/if}
                </label>
                <label class="mini">
                  <span>When</span>
                  <select bind:value={d.offset_min}>
                    {#each OFFSETS as o}<option value={o}>{offsetText(o)}{stamp(o)}</option>{/each}
                  </select>
                </label>
              </div>
              {#if read}
                <p class="read {read.kind === 'tier' ? read.level : 'muted'}" role="status">{read.text}</p>
              {/if}
              <label class="mini note">
                <span>Note (optional)</span>
                <input bind:value={d.note} placeholder="e.g. only if the first is gentle" autocomplete="off" />
              </label>

              {#if firstOf(i)}
                {#if info === undefined}
                  <p class="muted small">Looking it up…</p>
                {:else if info === null}
                  <p class="ref unknown">
                    The dose reference doesn't know {nameShown(d.substance_name)}, so there are no ranges or timings to show.
                    The combination check only knows it by any classes you've given it in your catalogue.
                  </p>
                {:else}
                  <div class="ref">
                    <div class="ref-head">
                      <strong>{nameShown(info.name)}</strong>
                      {#if roa}<span class="muted">{roa.name}{roa.units ? `, in ${roa.units}` : ""}</span>{/if}
                    </div>
                    {#if roa && hasRanges(roa)}
                      <dl class="ranges">
                        <div><dt>Threshold</dt><dd>{roa.threshold ?? "—"}</dd></div>
                        <div><dt>Light</dt><dd>{rangeText(roa.light)}</dd></div>
                        <div><dt>Common</dt><dd>{rangeText(roa.common)}</dd></div>
                        <div><dt>Strong</dt><dd>{rangeText(roa.strong)}</dd></div>
                        <div><dt>Heavy</dt><dd>{heavyText(roa)}</dd></div>
                      </dl>
                    {:else if roa}
                      <p class="muted small">No dose ranges for this route in the reference.</p>
                    {:else}
                      <p class="muted small">The reference has no figures for taking it this way.</p>
                    {/if}
                    {#if roa && (roa.onset || roa.come_up || roa.peak || roa.offset || roa.total || roa.after_effects)}
                      <dl class="timings">
                        {#if roa.onset}<div><dt>Onset</dt><dd>{roa.onset}</dd></div>{/if}
                        {#if roa.come_up}<div><dt>Come-up</dt><dd>{roa.come_up}</dd></div>{/if}
                        {#if roa.peak}<div><dt>Peak</dt><dd>{roa.peak}</dd></div>{/if}
                        {#if roa.offset}<div><dt>Offset</dt><dd>{roa.offset}</dd></div>{/if}
                        {#if roa.total}<div><dt>Total</dt><dd>{roa.total}</dd></div>{/if}
                        {#if roa.after_effects}<div><dt>After-effects</dt><dd>{roa.after_effects}</dd></div>{/if}
                      </dl>
                    {/if}
                    {#if info.mine}<p class="muted small">Some of these timings are ones you entered yourself.</p>{/if}
                    {#if info.dose_note}<p class="muted small">{info.dose_note}</p>{/if}
                    {#each assumptions(d.substance_name) as line}<p class="assume">{line}</p>{/each}
                    {#if info.interactions.length}
                      <details class="listed">
                        <summary><span>What the reference lists it interacting with ({info.interactions.length})</span></summary>
                        <ul>
                          {#each info.interactions as x}
                            <li class={x.severity}>
                              <strong>{x.severity === "danger" ? "Higher risk" : x.severity === "caution" ? "Use care" : "Good to know"}</strong>
                              · {nameShown(x.name)}{x.reason ? `: ${x.reason}` : ""}
                            </li>
                          {/each}
                        </ul>
                      </details>
                    {/if}
                  </div>
                {/if}
              {/if}
            {/if}
          </li>
        {/each}
      </ol>
      <button type="button" class="ghost" onclick={addDose}>+ Add a substance</button>
    </section>

    {#if planned.length}
      <section class="block">
        <h3>How it would likely overlap</h3>
        <ActiveArcs doses={planned} now={start} past planned />
      </section>
    {/if}

    {#if planned.length}
      <section class="block" aria-live="polite">
        <h3>Combination notes</h3>
        {#if counted.length}
          <p class="muted small">
            Also counted: {counted.map(nameShown).join(", ")}, logged in your journal recently and maybe still active when
            this starts.
          </p>
        {/if}
        {#if checkErr}
          <p class="err">The combination check didn't answer: {checkErr}</p>
        {:else if warnings === null || checking}
          <p class="muted small">Checking…</p>
        {:else if warnings.length}
          <RiskNotes {warnings} />
        {:else if substancesOf({ doses: draft.doses }).length + counted.length < 2}
          <p class="muted small">With one substance there's no combination to check. Its own listed interactions are above.</p>
        {:else}
          <p class="plain-note">
            No combination notes for what's planned. That isn't the same as safe: the checker only knows some
            well-documented combinations.
          </p>
        {/if}
      </section>
    {/if}

    <section class="block">
      <h3>Limits</h3>
      <label class="field">
        <span>Limits you're setting for yourself (optional)</span>
        <textarea rows="2" bind:value={draft.limits} placeholder="e.g. no redose after T+2:00, nothing that isn't on this plan"></textarea>
      </label>
    </section>

    <section class="block">
      <h3>Getting ready</h3>
      <p class="muted small">A reminder, not a list you have to finish. Nothing waits on it.</p>
      <ul class="prep">
        {#each prepShown as item (item.key)}
          <li>
            <label class="tick">
              <input type="checkbox" checked={draft.prep.done.includes(item.key)} onchange={() => toggle(item.key)} />
              <span>
                <span class="tick-label">{item.label}</span>
                <span class="tick-hint">{item.hint}</span>
                {#if item.solo && draft.company === "solo"}<span class="tick-hint solo">{item.solo}</span>{/if}
              </span>
            </label>
          </li>
        {/each}
        {#each draft.prep.own as o, i}
          <li>
            <div class="tick">
              <input type="checkbox" bind:checked={o.done} aria-label={o.text} />
              <span class="tick-label own">{o.text}</span>
              <button type="button" class="link" onclick={() => draft?.prep.own.splice(i, 1)} aria-label="Remove {o.text}">Remove</button>
            </div>
          </li>
        {/each}
      </ul>
      <form class="add-own" onsubmit={(e) => { e.preventDefault(); addOwn(); }}>
        <input bind:value={newOwn} placeholder="Add one of your own" maxlength="200" autocomplete="off" />
        <button type="submit" class="ghost" disabled={!newOwn.trim()}>Add</button>
      </form>
    </section>

    {#if pickable}
      <section class="block" aria-live="polite">
        <h3>How it went</h3>
        {#if draft.experience_id != null && !changing}
          {#if linked}
            <p class="muted small">Set beside <strong>{entryLabel({ ...linked, substances: [...new Set(linked.doses.map((d) => d.substance_name))] })}</strong>, the trip report you picked.</p>
            <PlanCompare plan={{ ...draft, doses: draft.doses.map(tidy) }} doses={linked.doses} />
          {:else if linkedErr}
            <p class="err">That trip report couldn't be opened: {linkedErr}</p>
          {:else}
            <p class="muted small">Loading…</p>
          {/if}
          <div class="actions">
            <button type="button" class="link" onclick={() => (changing = true)}>Pick a different trip report</button>
            <button type="button" class="link" disabled={outcomeBusy} onclick={() => setOutcome({ kind: "unsaid" })}>Unlink</button>
          </div>
        {:else if draft.not_happened && !changing}
          <p>You said this one didn't happen.</p>
          <button type="button" class="link" onclick={() => (changing = true)}>Change that</button>
        {:else}
          <p class="muted small">
            If it happened, pick the trip report it was for, and the plan is set beside what you logged. It's only ever
            linked by you.
          </p>
          {#if choices.length}
            <ul class="picks" role="radiogroup" aria-label="Trip reports">
              {#each choices as e (e.id)}
                <li>
                  <label class="tick">
                    <input type="radio" name="plan-pick" value={e.id} checked={pickId === e.id} onchange={() => (pickId = e.id)} />
                    <span class="tick-label">{entryLabel(e)}</span>
                  </label>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="muted small">{showAll ? "No trip reports in your journal yet." : "No trip reports within two days of this plan."}</p>
          {/if}
          <button type="button" class="link" onclick={() => (showAll = !showAll)}>{showAll ? "Only those near this plan" : "Show all trip reports"}</button>
          <div class="actions">
            <button type="button" class="primary" disabled={pickId == null || outcomeBusy} onclick={() => pickId != null && setOutcome({ kind: "was", experience_id: pickId })}>This was the one</button>
            <button type="button" class="ghost" disabled={outcomeBusy} onclick={() => setOutcome({ kind: "not_happened" })}>It didn't happen</button>
            {#if changing}<button type="button" class="link" onclick={() => (changing = false)}>Cancel</button>{/if}
          </div>
        {/if}
        {#if outcomeErr}<p class="err" role="alert">{outcomeErr}</p>{/if}
      </section>
    {/if}

    <div class="save-row">
      <button type="button" class="primary" disabled={saving || !dirty} onclick={save}>{saving ? "Saving…" : "Save plan"}</button>
      {#if saveMsg && !dirty}<span class="muted small" role="status">{saveMsg}</span>{/if}
      <button type="button" class="ghost" onclick={openPdf}>Save as PDF…</button>
      {#if pdfMsg && !pdfOpen}<span class="muted small" role="status">{pdfMsg}</span>{/if}
      <button type="button" class="link danger-link" onclick={() => (confirmDiscard = true)}>Discard plan</button>
    </div>
    {#if saveErr}<p class="err" role="alert">{saveErr}</p>{/if}
    {#if pdfOpen}
      <div class="pdf-choices">
        <p class="muted small">
          The plan as it is on screen, laid out to print or send. Its name, time and doses are always in it; choose what
          else. It uses real names, even in discreet mode.
        </p>
        <label class="tick"><input type="checkbox" bind:checked={pdfParts.intention} /> <span class="tick-label">Intention, setting and who'll be there</span></label>
        {#if planned.length}
          <label class="tick"><input type="checkbox" bind:checked={pdfParts.arcs} /> <span class="tick-label">How it would likely overlap (the arcs)</span></label>
        {/if}
        <label class="tick"><input type="checkbox" bind:checked={pdfParts.notes} /> <span class="tick-label">Combination notes</span></label>
        <label class="tick"><input type="checkbox" bind:checked={pdfParts.limits} /> <span class="tick-label">Limits</span></label>
        <label class="tick"><input type="checkbox" bind:checked={pdfParts.prep} /> <span class="tick-label">Getting ready, with what's ticked</span></label>
        <div class="actions">
          {#if variant === "desk"}
            <button type="button" class="primary" disabled={pdfBusy} onclick={() => exportPdf("save")}>Save PDF…</button>
          {:else}
            {#if canShareFiles}<button type="button" class="primary" disabled={pdfBusy} onclick={() => exportPdf("share")}>Share PDF…</button>{/if}
            <button type="button" class={canShareFiles ? "ghost" : "primary"} disabled={pdfBusy} onclick={() => exportPdf("download")}>Download PDF</button>
          {/if}
          <button type="button" class="link" onclick={() => (pdfOpen = false)}>Cancel</button>
        </div>
        {#if pdfErr}<p class="err" role="alert">{pdfErr}</p>{/if}
      </div>
    {/if}
    {#if onStart && draft.experience_id == null && !draft.not_happened}
      {@const first = draft.doses.find((d) => d.substance_name.trim())}
      <div class="start">
        {#if liveNow}
          <button type="button" class="primary" disabled={starting || saving} onclick={() => liveNow && goToLive(liveNow.id)}>
            Use it with the live trip report
          </button>
          <p class="muted small">
            You have one going: {entryLabel(liveNow)}. This plan's doses show up in it, ready to log as you take them{dirty ? ". Saves the plan first" : ""}.
          </p>
        {/if}
        <button type="button" class={liveNow ? "ghost" : "primary"} disabled={starting || saving} onclick={startReport}>
          {starting ? "Starting…" : liveNow ? "Start a separate trip report" : "Start trip report"}
        </button>
        <p class="muted small">
          Starts a live trip report now, with this plan's name, intention and setting{dirty ? ", and saves the plan first" : ""}.
          {#if first}
            {nameShown(first.substance_name)}{first.amount != null ? `, ${first.amount}${first.unit ? ` ${first.unit}` : ""}` : ""} is
            filled in, ready to log when you take it. The rest of the plan is there too, for as you go.
          {/if}
        </p>
        {#if startErr}<p class="err" role="alert">{startErr}</p>{/if}
      </div>
    {/if}
    {#if confirmDiscard}
      <div class="confirm" role="alertdialog" aria-label="Discard this plan?">
        <p>
          Discard this plan? It's removed from your journal for good, with nothing of it left in the file. A backup you made
          earlier still has it.
        </p>
        <div class="actions">
          <button type="button" class="ghost" onclick={() => (confirmDiscard = false)}>Keep it</button>
          <button type="button" class="ghost danger" onclick={discard}>Discard</button>
        </div>
      </div>
    {/if}

    <p class="fine">
      A plan is for thinking it through ahead of time. The ranges and notes come from the dose reference: a reference, not
      medical advice, and possibly wrong. The combination checker flags only some well-known combinations, so no note
      doesn't mean safe. In an emergency, call your local emergency number.
    </p>
  {/if}
</div>

<style>
  .plans {
    --p-ink: var(--text, var(--ink, #eee));
    --p-muted: var(--text-2, var(--muted, #aaa));
    --p-line: var(--field-border, var(--line, #555));
    --p-divider: var(--divider, var(--line, #444));
    --p-field: var(--field, var(--bg, #111));
    --p-card: var(--surface, var(--card, #1c1916));
    --p-raised: var(--surface-2, #27231e);
    --p-accent: var(--accent, #b9a3c9);
    --p-on-accent: var(--on-accent, var(--accent-ink, #111));
    --p-edge: var(--edge, var(--p-muted));
    --p-caution: var(--caution, #e6b062);
    --p-danger: var(--danger, #f2897a);
    --p-tap: var(--tap-min, 40px);
    color: var(--p-ink);
    line-height: 1.45;
  }
  .plans.desk { max-width: 760px; }
  h3 { font-size: 1.02em; margin: 0 0 0.5rem; }
  p { margin: 0.3rem 0; }
  .muted { color: var(--p-muted); }
  .small { font-size: 0.88em; }
  .err { color: var(--p-danger); }

  /* buttons: pills do things, as on both pages */
  button { font: inherit; cursor: pointer; }
  .primary {
    background: var(--p-accent); color: var(--p-on-accent); border: 1px solid transparent; font-weight: 600;
    padding: 0.55rem 1.15rem; border-radius: 999px; min-height: var(--p-tap);
  }
  .primary:disabled { opacity: 0.55; cursor: default; }
  .ghost {
    background: transparent; color: var(--p-ink); border: 1.5px solid var(--p-edge); font-weight: 600;
    padding: 0.5rem 1.05rem; border-radius: 999px; min-height: var(--p-tap);
  }
  .ghost.danger { border-color: var(--p-danger); color: var(--p-danger); }
  .link { background: none; border: none; color: var(--p-accent); padding: 0.2rem 0; font-weight: 600; min-height: var(--p-tap); }
  .danger-link { color: var(--p-danger); margin-left: auto; }

  /* fields */
  input, textarea, select {
    font: inherit; color: var(--p-ink); background: var(--p-field); border: 1px solid var(--p-line);
    border-radius: 8px; padding: 0.5rem 0.65rem; box-sizing: border-box; width: 100%; min-width: 0;
    min-height: var(--p-tap);
  }
  textarea { resize: vertical; line-height: 1.5; }
  .field { display: grid; gap: 0.3rem; margin-bottom: 0.75rem; }
  .field > span, .field > label, .mini > span { font-size: 0.9em; color: var(--p-muted); }
  .plans :global(.sub-suggest input) {
    font: inherit; color: var(--p-ink); background: var(--p-field); border: 1px solid var(--p-line);
    border-radius: 8px; padding: 0.5rem 0.65rem; box-sizing: border-box; width: 100%; min-height: var(--p-tap);
  }

  /* the list */
  .intro { margin-bottom: 1rem; }
  .intro .primary { margin-top: 0.6rem; }
  .list-h { margin-top: 1.1rem; font-size: 0.92em; color: var(--p-muted); font-weight: 600; text-transform: none; }
  .list { list-style: none; margin: 0; padding: 0; }
  .row {
    width: 100%; text-align: left; background: transparent; color: inherit; border: none;
    border-bottom: 1px solid var(--p-divider); padding: 0.65rem 0.2rem; display: grid;
    grid-template-columns: 1fr auto; gap: 0.15rem 0.8rem; min-height: var(--p-tap);
  }
  .row-title { font-weight: 600; }
  .row-when { color: var(--p-muted); font-size: 0.9em; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .row-subs { grid-column: 1 / -1; color: var(--p-muted); font-size: 0.88em; }
  .row-out { grid-column: 1 / -1; color: var(--p-muted); font-size: 0.82em; font-style: italic; }

  /* the prep list and the trip report picker */
  .prep, .picks { list-style: none; padding: 0; margin: 0.5rem 0; display: flex; flex-direction: column; gap: 0.15rem; }
  .tick { display: flex; align-items: flex-start; gap: 0.6rem; padding: 0.35rem 0; min-height: var(--p-tap); cursor: pointer; }
  .tick input[type="checkbox"], .tick input[type="radio"] {
    width: 1.2rem; height: 1.2rem; min-height: 0; flex: none; margin: 0.15rem 0 0; padding: 0; accent-color: var(--p-accent);
  }
  .tick > span { display: grid; gap: 0.1rem; }
  .tick-label { font-weight: 600; }
  .tick-label.own { flex: 1; }
  .tick-hint { font-size: 0.86em; color: var(--p-muted); }
  .tick-hint.solo { color: var(--p-ink); }
  .add-own { display: flex; gap: 0.5rem; align-items: center; }
  .add-own .ghost { flex: none; }
  .empty { margin-top: 0.8rem; }

  /* one plan */
  .bar { display: flex; align-items: center; gap: 0.8rem; margin-bottom: 0.6rem; }
  .back { background: none; border: none; color: var(--p-accent); font-weight: 600; padding: 0.3rem 0; min-height: var(--p-tap); }
  .block { border-top: 1px solid var(--p-divider); padding: 0.9rem 0 0.4rem; }
  .block:first-of-type { border-top: none; padding-top: 0.2rem; }
  .choices { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .choices button {
    border: 1px solid var(--p-line); background: transparent; color: inherit; border-radius: 999px;
    padding: 0.35rem 0.85rem; min-height: var(--p-tap);
  }
  .choices button.on { border-color: var(--p-accent); color: var(--p-accent); font-weight: 600; }
  .choices button.link {
    border: none; padding-left: 0.2rem; color: var(--p-accent); font-weight: 600; text-decoration: underline; text-underline-offset: 0.2em;
  }
  .tag-note { font-weight: 400; color: var(--p-muted); }
  .share { margin-top: 0.6rem; }
  .tagged-whole { margin: 0.3rem 0 0; display: grid; gap: 0.3rem; }
  .tagged-whole dt { font-size: 0.82em; color: var(--p-muted); }
  .tagged-whole dd { margin: 0; white-space: pre-line; font-weight: 400; }
  .live-now { border: 1px solid var(--p-divider); border-radius: 12px; padding: 0.7rem 0.9rem; margin: 0.6rem 0; }
  .live-now p { margin: 0 0 0.5rem; }
  .start { border-top: 1px solid var(--p-divider); margin-top: 0.9rem; padding-top: 0.9rem; display: grid; gap: 0.3rem; justify-items: start; }
  .start p { margin: 0; }
  .inbox { display: grid; gap: 0.6rem; margin: 0.4rem 0 1rem; }
  .tagged-plan { border: 1px solid var(--p-accent); border-radius: 12px; padding: 0.7rem 0.8rem; display: grid; gap: 0.15rem; }
  .tagged-plan p { margin: 0; }
  .tagged-doses { margin: 0.2rem 0; padding-left: 1.1rem; }

  .doses { list-style: none; padding: 0; margin: 0.6rem 0; display: flex; flex-direction: column; gap: 0.7rem; }
  .dose { border: 1px solid var(--p-line); border-radius: 12px; padding: 0.65rem 0.75rem; }
  .dose-head { display: flex; align-items: center; gap: 0.6rem; }
  .dose-n {
    flex: none; width: 1.6rem; height: 1.6rem; border-radius: 999px; display: grid; place-items: center;
    background: var(--p-raised); color: var(--p-muted); font-size: 0.85em; font-variant-numeric: tabular-nums;
  }
  .sub { flex: 1; min-width: 0; }
  .dose-fields { display: grid; grid-template-columns: 1fr 0.7fr 1fr 1.4fr; gap: 0.5rem; margin-top: 0.6rem; }
  .phone .dose-fields { grid-template-columns: 1fr 1fr; }
  /* "T+1:30 · 9:30 PM" needs the whole row at phone width. */
  .phone .dose-fields .mini:last-child { grid-column: 1 / -1; }
  .mini { display: grid; gap: 0.2rem; min-width: 0; }
  .note { margin-top: 0.5rem; }
  .read { font-weight: 600; margin-top: 0.45rem; }
  .read.care { color: var(--p-caution); }
  .read.muted { font-weight: 400; }

  .ref { margin-top: 0.7rem; padding: 0.6rem 0.7rem; border-radius: 10px; background: var(--p-raised); font-size: 0.93em; }
  .ref.unknown { color: var(--p-muted); }
  .ref-head { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: baseline; margin-bottom: 0.4rem; }
  dl { margin: 0.3rem 0; }
  .ranges { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 0.3rem; }
  .phone .ranges { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .ranges div, .timings div { min-width: 0; }
  dt { font-size: 0.8em; color: var(--p-muted); }
  dd { margin: 0; font-variant-numeric: tabular-nums; font-weight: 600; }
  .timings { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.3rem 0.6rem; margin-top: 0.5rem; }
  .timings dd { font-weight: 400; }
  .phone .timings { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .assume { font-size: 0.88em; color: var(--p-muted); border-left: 2px solid var(--p-accent); padding-left: 0.55rem; margin-top: 0.5rem; }
  .listed { margin-top: 0.5rem; }
  /* Reads as a link, so it's plain there's more behind it. */
  .listed summary {
    cursor: pointer; min-height: var(--p-tap); display: flex; align-items: center; gap: 0.35rem; list-style: none;
    color: var(--p-accent); font-weight: 600;
  }
  .listed summary span { text-decoration: underline; text-underline-offset: 0.2em; }
  .listed summary::-webkit-details-marker { display: none; }
  .listed summary::before { content: "▸"; flex: none; transition: transform 0.15s; }
  .listed[open] summary::before { transform: rotate(90deg); }
  .listed summary:hover span { text-decoration-thickness: 2px; }
  .listed summary:focus-visible { outline: 2px solid var(--p-accent); outline-offset: 2px; border-radius: 4px; }
  .listed ul { margin: 0.2rem 0 0; padding-left: 1.1rem; }
  .listed li { margin: 0.2rem 0; }
  .listed li.danger strong { color: var(--p-danger); }
  .listed li.caution strong { color: var(--p-caution); }

  .plain-note { border: 1px solid var(--p-line); border-radius: 10px; padding: 0.55rem 0.7rem; font-size: 0.93em; }
  .pdf-choices { border: 1px solid var(--p-divider); border-radius: 10px; padding: 0.7rem 0.9rem; margin: 0.6rem 0; display: grid; gap: 0.1rem; }
  .pdf-choices .actions { margin-top: 0.4rem; }
  .save-row { display: flex; align-items: center; flex-wrap: wrap; gap: 0.8rem; border-top: 1px solid var(--p-divider); padding-top: 0.9rem; margin-top: 0.4rem; }
  .confirm { border: 1px solid var(--p-caution); border-radius: 10px; padding: 0.6rem 0.75rem; margin: 0.7rem 0; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.4rem; }
  .fine { font-size: 0.82em; color: var(--p-muted); margin-top: 1rem; }
  @media (max-width: 560px) {
    .dose-fields { grid-template-columns: 1fr 1fr; }
    .dose-fields .mini:last-child { grid-column: 1 / -1; }
    .ranges { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
</style>
