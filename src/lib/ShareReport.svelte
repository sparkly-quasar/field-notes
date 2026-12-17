<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Share a finished trip report with one person on this server, or hand a sit's
  record to the person sat for (sharing.rs). Used by the phone and the computer.

  What it keeps (owner's decisions, 2026-12-09):
  - Only people who have let you share with them are offered, one at a time.
  - Choose what goes, as for a PDF. Doses start unticked for a report, ticked
    for a handoff.
  - Preview before sending: built by the server from your journal, exactly what
    they'll get. The line about anyone named in it is shown there, every time.
  - An expiry can be chosen for a report, and the screen says what it can't do.
  - What you sent shows what became of it, and a waiting one can be taken back.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    sharePeople,
    sharePreview,
    shareSend,
    shareSent,
    shareWithdraw,
    type ExperienceDetail,
    type SentShare,
    type SharePerson,
    type SharePicks,
    type SharedReport,
  } from "$lib/api";
  import SharedReportView from "$lib/SharedReportView.svelte";
  import {
    EXPIRY_CHOICES,
    EXPIRY_HONESTY,
    canShare,
    defaultPicks,
    expiryWords,
    namedLine,
    offered,
    pickLabel,
    sentTo,
    statusWords,
  } from "$lib/sharing";

  let {
    entry,
    variant = "desk",
    onClose,
  }: { entry: ExperienceDetail; variant?: "desk" | "phone"; onClose?: () => void } = $props();

  const kind = $derived(entry.sitting ? "handoff" : "report");
  let people = $state<SharePerson[]>([]);
  let sent = $state<SentShare[]>([]);
  let loaded = $state(false);
  let to = $state<number | null>(null);
  let picks = $state<SharePicks>(defaultPicks("report"));
  let expires = $state<number | null>(null);
  let preview = $state<SharedReport | null>(null);
  let busy = $state(false);
  let err = $state("");
  let done = $state("");

  const open = $derived(people.filter((p) => p.they_allow));
  const toName = $derived(people.find((p) => p.id === to)?.name ?? "");
  const choices = $derived(offered(entry, kind));
  const mine = $derived(sent.filter((s) => s.experience_id === entry.id));

  async function load() {
    try {
      [people, sent] = await Promise.all([sharePeople(), shareSent(entry.id)]);
      if (open.length === 1 && to == null) to = open[0].id;
    } catch (e) {
      err = msg(e);
    } finally {
      loaded = true;
    }
  }

  onMount(() => {
    picks = defaultPicks(kind);
    load();
  });

  const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function showPreview() {
    if (to == null) return;
    busy = true;
    err = "";
    try {
      // A plain copy: the phone clones what it sends, and a $state proxy can't be cloned.
      preview = await sharePreview(entry.id, kind, $state.snapshot(picks));
    } catch (e) {
      err = msg(e);
    } finally {
      busy = false;
    }
  }

  async function send() {
    if (to == null) return;
    busy = true;
    err = "";
    try {
      await shareSend(entry.id, to, kind, $state.snapshot(picks), kind === "report" ? expires : null);
      done =
        kind === "handoff"
          ? `Sent to ${toName}. It goes into their journal once they accept it.`
          : `Sent to ${toName}. You'll see here whether they accept it.`;
      preview = null;
      sent = await shareSent(entry.id);
    } catch (e) {
      err = msg(e);
    } finally {
      busy = false;
    }
  }

  async function withdraw(s: SentShare) {
    err = "";
    try {
      await shareWithdraw(s.id);
      sent = await shareSent(entry.id);
      done = `Taken back. ${s.to_name} won't see it.`;
    } catch (e) {
      err = msg(e);
      sent = await shareSent(entry.id).catch(() => sent);
    }
  }

  const fmtSent = (iso: string) =>
    new Date(iso).toLocaleDateString([], { day: "numeric", month: "short" });
</script>

<div class="share" class:phone={variant === "phone"}>
  {#if !canShare(entry, kind)}
    <p class="muted">End the trip report first. Only a finished one can be {kind === "handoff" ? "sent" : "shared"}.</p>
  {:else if !loaded}
    <p class="muted">Loading…</p>
  {:else if preview}
    <!-- The last step: exactly what they'll get, and what it means. -->
    <p class="lead">This is exactly what {toName} will see:</p>
    <div class="preview">
      <SharedReportView report={preview} notesLabel={kind === "handoff" ? "Your notes" : "Write-up"} />
    </div>
    <p class="note"><strong>{namedLine(toName)}</strong></p>
    {#if kind === "handoff"}
      <p class="muted small">
        Once they accept, it's a finished trip report in their own journal, theirs to change. Your notes are marked as
        yours. Nothing in your journal changes.
      </p>
    {:else if expires != null}
      <p class="muted small">
        They'll see before accepting that it disappears {expiryWords(expires)} after they accept it. {EXPIRY_HONESTY}
      </p>
    {:else}
      <p class="muted small">They keep it until they delete it. It never counts in their Stats or checks.</p>
    {/if}
    <div class="actions">
      <button class="primary" disabled={busy} onclick={send}>{busy ? "Sending…" : `Send to ${toName}`}</button>
      <button class="ghost" disabled={busy} onclick={() => (preview = null)}>Back</button>
    </div>
  {:else}
    {#if !open.length}
      <p class="muted">
        {#if !people.length}
          Nobody else is on this server.
        {:else if kind === "handoff"}
          The person you sat for hasn't let you share with them. If they're on this server, they can turn it on in
          their Journal, under Shared. Otherwise, Save as PDF gives them a copy.
        {:else}
          Nobody here has let you share with them yet. Each person turns it on for the people they choose, in their
          Journal, under Shared.
        {/if}
      </p>
    {:else}
      <p class="label">{kind === "handoff" ? "Who you sat for" : "Share with"}</p>
      <div class="chips" role="radiogroup" aria-label={kind === "handoff" ? "Who you sat for" : "Share with"}>
        {#each open as p (p.id)}
          <button type="button" role="radio" class="chip" class:on={to === p.id} aria-checked={to === p.id} onclick={() => (to = p.id)}>{p.name}</button>
        {/each}
      </div>
      {#if to != null}
        {@const last = sentTo(sent, entry.id, to, kind)}
        {#if last}<p class="muted small">Already sent: {statusWords(last).toLowerCase()}.{last.status === "waiting" ? " Sending again replaces it." : ""}</p>{/if}
      {/if}

      <p class="label">What goes</p>
      <p class="muted small">The title and times always go.</p>
      {#each choices as k (k)}
        <label class="tick"><input type="checkbox" bind:checked={picks[k]} /> {pickLabel(k, entry, kind)}</label>
      {/each}
      {#if kind === "report" && choices.includes("doses")}
        <p class="muted small">Doses are left out unless you tick them.</p>
      {:else if kind === "handoff"}
        <p class="muted small">Their doses go to them as theirs. Your rating stays with you: how it went is theirs to say.</p>
      {/if}

      {#if kind === "report"}
        <p class="label">Disappears from their Field Notes</p>
        <div class="chips" role="radiogroup" aria-label="Disappears from their Field Notes">
          {#each EXPIRY_CHOICES as c (c.label)}
            <button type="button" role="radio" class="chip" class:on={expires === c.days} aria-checked={expires === c.days} onclick={() => (expires = c.days)}>
              {c.days == null ? c.label : `After ${c.label}`}
            </button>
          {/each}
        </div>
        {#if expires != null}
          <p class="muted small">Counted from when they accept. {EXPIRY_HONESTY}</p>
        {/if}
      {/if}

      <div class="actions">
        <button class="primary" disabled={busy || to == null} onclick={showPreview}>{busy ? "Preparing…" : "Preview"}</button>
        {#if onClose}<button class="ghost" onclick={onClose}>Cancel</button>{/if}
      </div>
    {/if}
  {/if}

  {#if done}<p class="ok" role="status">{done}</p>{/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}

  {#if mine.length && !preview}
    <p class="label">Sent from this entry</p>
    <ul class="sent">
      {#each mine as s (s.id)}
        <li>
          <span>
            {s.to_name} · {fmtSent(s.sent_at)}{s.expires_days != null ? ` · disappears after ${expiryWords(s.expires_days)}` : ""}<br />
            <span class="muted small">{statusWords(s)}</span>
          </span>
          {#if s.status === "waiting"}
            <button class="link" onclick={() => withdraw(s)}>Take back</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .share {
    --s-muted: var(--text-2, var(--muted, #999));
    --s-accent: var(--accent, #b9a3c9);
    --s-line: var(--field-border, var(--line, #555));
    --s-tap: var(--tap-min, 2.4rem);
    line-height: 1.45;
  }
  p { margin: 0.3rem 0; }
  .muted { color: var(--s-muted); }
  .small { font-size: 0.88em; }
  .lead { font-weight: 600; }
  .label { margin: 0.9rem 0 0.3rem; font-size: 0.9em; color: var(--s-muted); font-weight: 600; }
  .note { margin-top: 0.8rem; }
  .err { color: var(--danger, #f2897a); }
  .ok { color: var(--accent, inherit); font-weight: 600; }
  .preview { border: 1px solid var(--s-line); border-radius: 12px; padding: 0.8rem 0.9rem; margin: 0.4rem 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .chip {
    font: inherit; font-size: 0.9em; border: 1px solid var(--s-line); border-radius: 999px; padding: 0.25rem 0.85rem;
    background: transparent; color: inherit; cursor: pointer; width: auto; margin: 0;
  }
  .chip.on { border-color: var(--s-accent); color: var(--s-accent); font-weight: 600; }
  .phone .chip { min-height: var(--s-tap); }
  .tick { display: flex; align-items: center; gap: 0.6rem; padding: 0.25rem 0; cursor: pointer; }
  .phone .tick { min-height: var(--s-tap); }
  .tick input { width: 1.15rem; height: 1.15rem; margin: 0; accent-color: var(--s-accent); flex: none; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.9rem; }
  button { font: inherit; cursor: pointer; }
  .primary {
    background: var(--s-accent); color: var(--on-accent, var(--accent-ink, #111)); border: 1px solid transparent; font-weight: 600;
    padding: 0.5rem 1.1rem; border-radius: 999px; min-height: var(--s-tap); width: auto;
  }
  .primary:disabled { opacity: 0.55; cursor: default; }
  .ghost {
    background: transparent; color: inherit; border: 1.5px solid var(--edge, var(--s-muted)); font-weight: 600;
    padding: 0.45rem 1rem; border-radius: 999px; min-height: var(--s-tap); width: auto;
  }
  .link { background: none; border: none; color: var(--s-accent); font-weight: 600; padding: 0.2rem 0; width: auto; }
  .sent { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.5rem; }
  .sent li { display: flex; justify-content: space-between; align-items: center; gap: 0.8rem; }
</style>
