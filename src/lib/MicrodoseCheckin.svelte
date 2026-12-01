<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  A microdose program's daily check-in (mdprogram.ts): a few 1-to-5 ratings,
  the person's own items, the WHO-5 every two weeks, and a note. On the journal
  home it asks only while a program is in its baseline or program days, only
  until answered or skipped, like the morning sleep question: no streaks, no
  reminders, nothing owed. Offline on a phone it says nothing.

  Given a `view`, it's the form inside the program card instead, and asks
  whatever day it's given.
-->
<script lang="ts">
  import { mdLogCheckin, mdProgram, mdPrograms, type MdProgramView } from "$lib/api";
  import { checkinDue, currentProgram, itemsOf, localDay, statusOf, WHO5_ANSWERS, WHO5_ITEMS, who5Due } from "$lib/mdprogram";

  let {
    view: given = null,
    day = localDay(Date.now()),
    onSaved,
  }: { view?: MdProgramView | null; day?: string; onSaved?: () => void } = $props();

  const SKIP = "fn.mdCheckinSkipped";
  let view = $state<MdProgramView | null>(null);
  let ask = $state(false);
  let thanks = $state(false);
  let err = $state("");
  let ratings = $state<Record<string, number>>({});
  let who5 = $state<(number | null)[]>([null, null, null, null, null]);
  let note = $state("");
  let saving = $state(false);

  $effect(() => {
    if (given) {
      view = given;
      const had = given.checkins.find((c) => c.day === day);
      ratings = { ...(had?.ratings ?? {}) };
      note = had?.note ?? "";
      who5 = [null, null, null, null, null];
      ask = true;
      return;
    }
    let skipped = "";
    try { skipped = localStorage.getItem(SKIP) ?? ""; } catch {}
    if (skipped === day) return;
    mdPrograms()
      .then(async (ps) => {
        const p = currentProgram(ps, day);
        const v = p ? await mdProgram(p.id) : null;
        if (v && checkinDue(v, day)) {
          view = v;
          ask = true;
        }
      })
      .catch(() => {});
  });

  const items = $derived(view ? itemsOf(view.program) : []);
  const askWho5 = $derived(!!view && who5Due(view, day));
  const who5Done = $derived(who5.every((a) => a != null));

  async function save() {
    if (!view) return;
    err = "";
    saving = true;
    try {
      // A tap on the chosen rating takes it back (0): not sent.
      const given5 = Object.fromEntries(Object.entries(ratings).filter(([, v]) => v >= 1 && v <= 5));
      await mdLogCheckin(view.program.id, day, given5, askWho5 && who5Done ? (who5 as number[]) : null, note);
      if (!given) ask = false;
      thanks = true;
      setTimeout(() => (thanks = false), 4000);
      onSaved?.();
    } catch (e) {
      err = typeof e === "string" ? e : String(e);
    } finally {
      saving = false;
    }
  }
  function skip() {
    ask = false;
    try { localStorage.setItem(SKIP, day); } catch {}
  }
  const rate = (key: string, n: number) => (ratings = { ...ratings, [key]: ratings[key] === n ? 0 : n });
  const any = $derived(Object.values(ratings).some((v) => v > 0) || who5Done || note.trim() !== "");
</script>

{#if ask && view}
  <section class="mdq" aria-label="Microdose program check-in">
    {#if !given}
      <p class="head">Microdose check-in <span class="status">· {statusOf(view.program, day)}</span></p>
    {/if}
    <div class="items">
    {#each items as it}
      <div class="item" role="group" aria-label={`${it.label}, 1 ${it.low.toLowerCase()} to 5 ${it.high.toLowerCase()}`}>
        <span class="lbl">{it.label}</span>
        <div class="row">
          {#each [1, 2, 3, 4, 5] as n}
            <button type="button" class:on={ratings[it.key] === n} aria-pressed={ratings[it.key] === n} onclick={() => rate(it.key, n)}>{n}</button>
          {/each}
        </div>
        <span class="ends"><span>{it.low}</span><span>{it.high}</span></span>
      </div>
    {/each}
    </div>
    {#if askWho5}
      <fieldset class="who5">
        <legend>Over the last two weeks… <span class="muted">(WHO-5, every two weeks)</span></legend>
        {#each WHO5_ITEMS as q, i}
          <label class="wq">
            <span>{q}</span>
            <select bind:value={who5[i]} aria-label={q}>
              <option value={null}>Choose</option>
              {#each WHO5_ANSWERS as a}<option value={a.value}>{a.label}</option>{/each}
            </select>
          </label>
        {/each}
      </fieldset>
    {/if}
    <input class="note" placeholder="A note, if you like" bind:value={note} />
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    <div class="actions">
      <button type="button" class="save" disabled={!any || saving} onclick={save}>{saving ? "Saving…" : "Save"}</button>
      {#if !given}<button type="button" class="skip" onclick={skip}>Skip today</button>{/if}
    </div>
  </section>
{/if}
{#if thanks}<p class="thanks" role="status">Noted.</p>{/if}

<style>
  .mdq {
    margin: 0 0 0.8rem; padding: 0.7rem 0.9rem; border-radius: var(--radius, 10px);
    border: 1px solid var(--line, var(--divider, currentColor)); background: var(--surface, var(--card, transparent));
  }
  .head { margin: 0 0 0.5rem; font-weight: 600; }
  .status, .muted { font-weight: 400; color: var(--muted, var(--text-2)); }
  .items { display: grid; grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr)); gap: 0.2rem 1.4rem; }
  .item { display: grid; grid-template-columns: 7.5rem minmax(0, 13rem); gap: 0.1rem 0.6rem; align-items: center; margin: 0.25rem 0; }
  .lbl { font-size: 0.9rem; }
  .row { display: grid; grid-template-columns: repeat(5, 1fr); gap: 0.3rem; }
  .row button {
    margin: 0; min-height: 2rem; padding: 0; border-radius: 8px; border: 1px solid var(--accent);
    background: transparent; color: var(--accent); font: inherit; font-weight: 600; cursor: pointer;
  }
  .row button.on { background: var(--accent); color: var(--on-accent, var(--accent-ink, #0c0e12)); }
  .ends { grid-column: 2; display: flex; justify-content: space-between; font-size: 0.72rem; color: var(--muted, var(--text-2)); }
  .who5 { border: 0; padding: 0; margin: 0.7rem 0 0.3rem; }
  .who5 legend { font-weight: 600; padding: 0; margin-bottom: 0.3rem; }
  .wq { display: grid; grid-template-columns: 1fr auto; gap: 0.5rem; align-items: center; margin: 0.3rem 0; font-size: 0.9rem; }
  .wq select { max-width: 13rem; font: inherit; font-size: 0.85rem; background: var(--bg, var(--surface, transparent)); color: var(--ink, var(--text, inherit)); border: 1px solid var(--line, var(--divider, currentColor)); border-radius: 8px; padding: 0.5rem 0.65rem; }
  .note { width: 100%; box-sizing: border-box; margin: 0.5rem 0 0; font: inherit; background: var(--bg, var(--surface, transparent)); color: var(--ink, var(--text, inherit)); border: 1px solid var(--line, var(--divider, currentColor)); border-radius: 8px; padding: 0.5rem 0.65rem; }
  .actions { display: flex; gap: 0.8rem; align-items: center; margin-top: 0.5rem; }
  .save {
    margin: 0; min-height: 2.4rem; padding: 0.3rem 1rem; border-radius: 10px; border: 0;
    background: var(--accent); color: var(--on-accent, var(--accent-ink, #0c0e12)); font: inherit; font-weight: 600; cursor: pointer;
  }
  .save:disabled { opacity: 0.5; cursor: default; }
  .skip {
    width: auto; min-height: 0; margin: 0; padding: 0.2rem 0; border: 0; background: none;
    color: var(--muted, var(--text-2)); font: inherit; font-size: 0.85rem; text-decoration: underline; cursor: pointer;
  }
  .err { color: var(--danger, #d66); font-size: 0.85rem; margin: 0.4rem 0 0; }
  .thanks { margin: 0 0 0.8rem; color: var(--muted, var(--text-2)); font-size: 0.9rem; }
  @media (max-width: 480px) {
    .items { grid-template-columns: 1fr; }
    .item { grid-template-columns: 1fr; }
    .ends { grid-column: 1; }
    .wq { grid-template-columns: 1fr; }
    .wq select { max-width: none; }
  }
</style>
