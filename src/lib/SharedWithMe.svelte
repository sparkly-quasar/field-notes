<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Shared with me (sharing.rs): what's waiting for you to accept, the trip
  reports you've kept, and who may share with you. Used by the phone and the
  computer.

  - An offered report shows whether it will disappear, and when, before you
    accept it: an expiry is never hidden.
  - A kept report lives apart from your entries. It's never in Stats, Today or
    the combination checks, and you can delete it whenever you like.
  - A sitter's record is reviewed first: untick anything you don't want, name
    it, and it becomes a finished trip report of your own, to edit like any other.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    shareAllow,
    shareAnswer,
    shareInbox,
    sharePeople,
    sharedReportDelete,
    sharedReports,
    type IncomingShare,
    type SharePerson,
    type SharePicks,
    type SharedReport,
    type SharedReportRow,
  } from "$lib/api";
  import SharedReportView from "$lib/SharedReportView.svelte";
  import { expiryWords, untilWords } from "$lib/sharing";

  let {
    variant = "desk",
    onOpenEntry,
    onChange,
  }: {
    variant?: "desk" | "phone";
    /** A handoff was added: open it, as an entry of the journal. */
    onOpenEntry?: (id: number) => void;
    /** Something was answered, so a page's own count of waiting offers can refresh. */
    onChange?: () => void;
  } = $props();

  let inbox = $state<IncomingShare[]>([]);
  let kept = $state<SharedReportRow[]>([]);
  let people = $state<SharePerson[]>([]);
  let loaded = $state(false);
  let reading = $state<number | null>(null);
  let reviewing = $state<number | null>(null);
  let keep = $state<SharePicks>({ intention: true, moments: true, writeup: true, rating: false, doses: true });
  let title = $state("");
  let confirmDelete = $state<number | null>(null);
  let busy = $state(false);
  let err = $state("");

  const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function load() {
    try {
      [inbox, kept, people] = await Promise.all([shareInbox(), sharedReports(), sharePeople()]);
    } catch (e) {
      err = msg(e);
    } finally {
      loaded = true;
    }
  }
  onMount(load);

  const day = (iso: string) => new Date(iso).toLocaleDateString([], { day: "numeric", month: "short", year: "numeric" });

  function review(o: IncomingShare) {
    reviewing = o.id;
    keep = { intention: true, moments: true, writeup: true, rating: false, doses: true };
    title = o.report.title;
  }

  /** What a handoff holds, for the review's ticks. */
  function parts(r: SharedReport): { k: keyof SharePicks; label: string }[] {
    const out: { k: keyof SharePicks; label: string }[] = [];
    if (r.doses?.length) out.push({ k: "doses", label: `Doses (${r.doses.length})` });
    if (r.moments?.length) out.push({ k: "moments", label: `Moments (${r.moments.length})` });
    if (r.intention || r.setting) out.push({ k: "intention", label: "Intention and setting" });
    if (r.writeup) out.push({ k: "writeup", label: "Their notes, marked as theirs" });
    return out;
  }

  async function answer(o: IncomingShare, accept: boolean) {
    busy = true;
    err = "";
    try {
      const r = await shareAnswer(o.id, accept, o.kind === "handoff" ? $state.snapshot(keep) : null, o.kind === "handoff" ? title : null);
      reviewing = null;
      reading = null;
      await load();
      onChange?.();
      if (r.kind === "handoff") onOpenEntry?.(r.experience_id);
      else if (r.kind === "report") reading = r.report.id;
    } catch (e) {
      err = msg(e);
      await load();
    } finally {
      busy = false;
    }
  }

  async function remove(id: number) {
    err = "";
    try {
      await sharedReportDelete(id);
      confirmDelete = null;
      reading = null;
      kept = await sharedReports();
    } catch (e) {
      err = msg(e);
    }
  }

  async function setAllow(p: SharePerson, allow: boolean) {
    err = "";
    try {
      people = await shareAllow(p.id, allow);
      if (!allow) {
        inbox = await shareInbox();
        onChange?.();
      }
    } catch (e) {
      err = msg(e);
    }
  }

  const open = $derived(kept.find((k) => k.id === reading) ?? null);
</script>

<div class="swm" class:phone={variant === "phone"}>
  {#if err}<p class="err" role="alert">{err}</p>{/if}

  {#if open}
    <!-- One kept report. -->
    <button class="back" onclick={() => { reading = null; confirmDelete = null; }}>‹ Shared with me</button>
    <p class="muted small">
      From {open.from_name} · received {day(open.received_at)}
      {#if open.expires_at}· <strong>{untilWords(open.expires_at)}</strong>{/if}
    </p>
    <div class="card"><SharedReportView report={open.report} /></div>
    <p class="muted small">Kept apart from your own entries: it isn't in your Stats or your combination checks.</p>
    {#if confirmDelete === open.id}
      <div class="actions">
        <button class="ghost danger" onclick={() => remove(open.id)}>Delete it now</button>
        <button class="ghost" onclick={() => (confirmDelete = null)}>Keep it</button>
      </div>
    {:else}
      <button class="link danger" onclick={() => (confirmDelete = open.id)}>Delete</button>
    {/if}
  {:else}
    {#if inbox.length}
      <h3>Waiting for you</h3>
      {#each inbox as o (o.id)}
        <section class="card offer">
          {#if o.kind === "handoff"}
            <p><strong>{o.from_name} sat for you</strong> and sent you the record of it, {day(o.report.started_at)}.</p>
            {#if reviewing === o.id}
              <div class="inner"><SharedReportView report={o.report} notesLabel={`${o.from_name}'s notes`} /></div>
              <label class="field">
                <span>Title</span>
                <input bind:value={title} maxlength="120" placeholder="Trip report" />
              </label>
              <p class="label">Keep</p>
              {#each parts(o.report) as p (p.k)}
                <label class="tick"><input type="checkbox" bind:checked={keep[p.k]} /> {p.label}</label>
              {/each}
              <p class="muted small">
                It becomes a finished trip report in your journal, yours to change like any other, and its doses count as
                yours. {o.from_name} learns only that you added it.
              </p>
              <div class="actions">
                <button class="primary" disabled={busy} onclick={() => answer(o, true)}>{busy ? "Adding…" : "Add to my journal"}</button>
                <button class="ghost" disabled={busy} onclick={() => answer(o, false)}>Decline</button>
              </div>
            {:else}
              <div class="actions">
                <button class="primary" onclick={() => review(o)}>Review…</button>
                <button class="ghost" disabled={busy} onclick={() => answer(o, false)}>Decline</button>
              </div>
            {/if}
          {:else}
            <p><strong>{o.from_name} shared a trip report with you</strong>{o.report.title ? `: ${o.report.title}` : ""}.</p>
            {#if o.expires_days != null}
              <p class="expiry">If you accept it, it disappears from your Field Notes {expiryWords(o.expires_days)} later.</p>
            {/if}
            {#if reviewing === o.id}
              <div class="inner"><SharedReportView report={o.report} /></div>
            {/if}
            <p class="muted small">Accepted, it's kept apart from your own entries and never counts in your Stats or checks. Declining keeps nothing.</p>
            <div class="actions">
              <button class="primary" disabled={busy} onclick={() => answer(o, true)}>Accept</button>
              {#if reviewing !== o.id}<button class="ghost" onclick={() => (reviewing = o.id)}>Read first</button>{/if}
              <button class="ghost" disabled={busy} onclick={() => answer(o, false)}>Decline</button>
            </div>
          {/if}
        </section>
      {/each}
    {/if}

    <h3>Trip reports shared with you</h3>
    {#if !loaded}
      <p class="muted">Loading…</p>
    {:else if kept.length}
      <ul class="list">
        {#each kept as k (k.id)}
          <li>
            <button class="row" onclick={() => (reading = k.id)}>
              <span class="row-title">{k.report.title || "Trip report"}</span>
              <span class="muted small">from {k.from_name} · {day(k.report.started_at)}{k.expires_at ? ` · ${untilWords(k.expires_at).toLowerCase()}` : ""}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted">None yet. When someone shares one with you and you accept it, it's kept here.</p>
    {/if}

    {#if people.length}
      <h3>Who can share with me</h3>
      <p class="muted small">
        Separate from tagging. Someone you allow can send you a trip report they chose to share, or the record of a time
        they sat for you. You accept or decline each one. Nobody can see your journal.
      </p>
      {#each people as p (p.id)}
        <label class="tick">
          <input type="checkbox" checked={p.you_allow} onchange={(e) => setAllow(p, e.currentTarget.checked)} />
          Let {p.name} share trip reports with me
        </label>
        {#if p.they_allow}<p class="muted small sub">{p.name} lets you share with them too.</p>{/if}
      {/each}
    {/if}
  {/if}
</div>

<style>
  .swm {
    --s-muted: var(--text-2, var(--muted, #999));
    --s-accent: var(--accent, #b9a3c9);
    --s-line: var(--field-border, var(--line, #555));
    --s-tap: var(--tap-min, 2.4rem);
    line-height: 1.45;
  }
  h3 { font-size: 1em; margin: 1.1rem 0 0.4rem; }
  p { margin: 0.3rem 0; }
  .muted { color: var(--s-muted); }
  .small { font-size: 0.88em; }
  .sub { margin: -0.2rem 0 0.3rem 1.8rem; }
  .err { color: var(--danger, #f2897a); }
  .expiry { font-weight: 600; color: var(--caution, inherit); }
  .label { margin: 0.7rem 0 0.2rem; font-size: 0.9em; color: var(--s-muted); font-weight: 600; }
  .card { border: 1px solid var(--s-line); border-radius: 12px; padding: 0.8rem 0.9rem; margin: 0.4rem 0; }
  .offer { border-color: var(--s-accent); }
  .inner { border-top: 1px solid var(--s-line); margin-top: 0.6rem; padding-top: 0.6rem; }
  .field { display: grid; gap: 0.25rem; margin: 0.7rem 0 0; }
  .field span { font-size: 0.9em; color: var(--s-muted); }
  input:not([type]) {
    font: inherit; color: inherit; background: var(--field, var(--bg, transparent)); border: 1px solid var(--s-line);
    border-radius: 8px; padding: 0.45rem 0.6rem; min-height: var(--s-tap); box-sizing: border-box; width: 100%;
  }
  .tick { display: flex; align-items: center; gap: 0.6rem; padding: 0.25rem 0; cursor: pointer; }
  .phone .tick { min-height: var(--s-tap); }
  .tick input { width: 1.15rem; height: 1.15rem; margin: 0; accent-color: var(--s-accent); flex: none; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.7rem; }
  button { font: inherit; cursor: pointer; }
  .primary {
    background: var(--s-accent); color: var(--on-accent, var(--accent-ink, #111)); border: 1px solid transparent; font-weight: 600;
    padding: 0.45rem 1.05rem; border-radius: 999px; min-height: var(--s-tap); width: auto;
  }
  .primary:disabled { opacity: 0.55; cursor: default; }
  .ghost {
    background: transparent; color: inherit; border: 1.5px solid var(--edge, var(--s-muted)); font-weight: 600;
    padding: 0.4rem 0.95rem; border-radius: 999px; min-height: var(--s-tap); width: auto;
  }
  .ghost.danger, .link.danger { border-color: var(--danger, #f2897a); color: var(--danger, #f2897a); }
  .link, .back { background: none; border: none; color: var(--s-accent); font-weight: 600; padding: 0.2rem 0; width: auto; min-height: var(--s-tap); }
  .list { list-style: none; padding: 0; margin: 0; }
  .row {
    width: 100%; text-align: left; background: transparent; color: inherit; border: none; border-bottom: 1px solid var(--divider, var(--s-line));
    padding: 0.6rem 0.1rem; display: grid; gap: 0.1rem; min-height: var(--s-tap);
  }
  .row-title { font-weight: 600; }
</style>
