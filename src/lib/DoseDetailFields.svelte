<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
<!--
  Under a dose's amount and unit: what the dose was (dosedetail.ts). Shows only
  what applies, so most doses get nothing here:

  - mushrooms and truffles: dried, fresh, powdered or edible; kratom: leaf,
    extract or 7-OH; cactus: dried or fresh. Fresh mushrooms say what they are dried; an edible takes
    an estimate in grams of dried mushroom or mg of psilocybin, or none.
  - a counted unit (capsule, pill, tab, piece): how much is in each, from the
    kinds saved for this substance, a one-off amount, or "not sure".
  - mushrooms and truffles: which strain, typed or picked from the strains
    already logged for this substance and some well-known ones. A mushroom
    strain that's been measured says so, and what this dose's dried grams of
    it would hold in psilocybin and psilocin, and its microdose when that's
    under the usual 0.2 g (potency.ts). "Natalensis" also says it's probably
    P. ochraceocentrata.

  `detail` is what gets saved. With `suggest`, a new dose starts on the capsule
  kind used last for this substance; an edit (`suggest={false}`) never changes
  what a dose already says. Used by every dose form, on the computer and phone.
-->
<script lang="ts" module>
  /** Each form's strain list needs its own id: a page can hold several forms. */
  let instances = 0;
</script>

<script lang="ts">
  import { listStrains, listUnitKinds, saveUnitKind, type DoseDetail, type UnitKind } from "$lib/api";
  import { MICRO_G, MICRO_MG, handlingNote, identityNote, potencyEstimate, potencyNote, strainMicroCutoff } from "$lib/potency";
  import { CACTUS_ESTIMATE, COUNTED_UNITS, ESTIMATE_UNITS, assumedRange, formsFor, hasStrain, inUnit, isCactus, isMushroom, isPeyote, isTruffle, measure, strainSuggestions } from "$lib/dosedetail";

  let {
    substance,
    unit,
    amount = "",
    detail = $bindable({}),
    suggest = true,
  }: { substance: string; unit: string; amount?: string | number | null; detail?: DoseDetail; suggest?: boolean } =
    $props();

  const MASS = ["mg", "g", "µg"];
  const LAST_KIND = "fn.capsuleKind.";
  const EDIBLE_NOTE = "fn.edibleNoteSeen";

  const forms = $derived(formsFor(substance));
  const cactus = $derived(isCactus(substance));
  const truffle = $derived(isTruffle(substance));
  const counted = $derived(COUNTED_UNITS.includes(unit.trim().toLowerCase()));
  const form = $derived(detail.form ?? "");
  /** Not said reads as the first form: dried, or leaf. */
  const shownForm = $derived(form || forms[0]?.value || "");

  // A form or capsule amount that no longer applies (the substance or unit
  // changed) isn't saved with the dose.
  $effect(() => {
    if (form && !forms.some((f) => f.value === form)) {
      detail = { ...detail, form: "", estimate: null, estimate_unit: "" };
    }
  });
  // A mescaline estimate belongs to cactus only.
  $effect(() => {
    if (!cactus && detail.estimate_unit === CACTUS_ESTIMATE) {
      detail = { ...detail, estimate: null, estimate_unit: "" };
    }
  });
  // A strain belongs to mushrooms and truffles only.
  $effect(() => {
    if (!hasStrain(substance) && detail.strain) {
      detail = { ...detail, strain: "" };
    }
  });
  $effect(() => {
    if (!counted && (detail.per_unit != null || detail.unit_label)) {
      detail = { ...detail, per_unit: null, per_unit_unit: "", unit_label: "" };
    }
  });

  function pickForm(value: string) {
    // A cactus's mescaline estimate stays whatever its form.
    detail = cactus
      ? { ...detail, form: value }
      : value === "edible"
        ? { ...detail, form: value, estimate_unit: detail.estimate_unit || "g" }
        : { ...detail, form: value, estimate: null, estimate_unit: "" };
  }

  // ---- how much is in each ----
  let kinds = $state<UnitKind[]>([]);
  /** Once someone picks here, a suggestion never overrides them. */
  let touched = $state(false);
  let custom = $state(false);
  let saveMsg = $state("");
  const lastKey = $derived(LAST_KIND + substance.trim().toLowerCase());

  $effect(() => {
    const s = substance.trim();
    touched = false;
    if (!counted || !s) {
      kinds = [];
      return;
    }
    const t = setTimeout(async () => {
      const got = await listUnitKinds(s).catch(() => [] as UnitKind[]);
      if (substance.trim() !== s) return;
      kinds = got;
      if (suggest && !touched && detail.per_unit == null && !detail.unit_label) {
        let last = "";
        try { last = localStorage.getItem(LAST_KIND + s.toLowerCase()) ?? ""; } catch {}
        const k = got.find((x) => x.label === last);
        if (k) useKind(k, false);
      }
    }, 250);
    return () => clearTimeout(t);
  });

  // The form was cleared (a dose was just logged): close "another amount".
  $effect(() => {
    if (detail.per_unit == null && !detail.unit_label && !detail.per_unit_unit) {
      custom = false;
      saveMsg = "";
    }
  });

  const pick = $derived.by(() => {
    if (custom) return "custom";
    const k = kinds.find((x) => x.label === detail.unit_label);
    if (k) return `k${k.id}`;
    return detail.per_unit != null ? "custom" : "none";
  });

  function useKind(k: UnitKind, byHand = true) {
    detail = { ...detail, per_unit: k.per_unit, per_unit_unit: k.per_unit_unit, unit_label: k.label };
    custom = false;
    if (byHand) {
      touched = true;
      try { localStorage.setItem(lastKey, k.label); } catch {}
    }
  }

  function onPick(v: string) {
    touched = true;
    saveMsg = "";
    if (v === "none") {
      custom = false;
      detail = { ...detail, per_unit: null, per_unit_unit: "", unit_label: "" };
      try { localStorage.removeItem(lastKey); } catch {}
    } else if (v === "custom") {
      custom = true;
      detail = { ...detail, per_unit_unit: detail.per_unit_unit || "g", unit_label: kinds.some((k) => k.label === detail.unit_label) ? "" : (detail.unit_label ?? "") };
    } else {
      const k = kinds.find((x) => `k${x.id}` === v);
      if (k) useKind(k);
    }
  }

  async function saveKind() {
    const label = (detail.unit_label ?? "").trim();
    if (!label || detail.per_unit == null) {
      saveMsg = "Give it a name and an amount to save it.";
      return;
    }
    try {
      const k = await saveUnitKind(substance.trim(), { label, per_unit: detail.per_unit, per_unit_unit: detail.per_unit_unit || "g" });
      kinds = await listUnitKinds(substance.trim()).catch(() => kinds);
      useKind(k);
      saveMsg = `Saved “${k.label}”.`;
    } catch (e) {
      // Offline on a phone: this dose still keeps the amount.
      saveMsg = `Couldn't save it for next time (${String(e).replace(/^Error: /, "")}). This dose still keeps the amount.`;
    }
  }

  // ---- strain ----
  const strainId = `dd-strain-${++instances}`;
  const showStrain = $derived(hasStrain(substance));
  /** Strains already in the journal for this substance, newest first. */
  let myStrains = $state<string[]>([]);
  $effect(() => {
    const s = substance.trim();
    if (!hasStrain(s)) {
      myStrains = [];
      return;
    }
    const t = setTimeout(async () => {
      const got = await listStrains(s).catch(() => [] as string[]);
      if (substance.trim() === s) myStrains = got;
    }, 250);
    return () => clearTimeout(t);
  });
  const strains = $derived(strainSuggestions(substance, myStrains));
  /** What this strain has been measured at, when it has been (potency.ts).
   *  Mushrooms only: truffle strains share names with mushroom species
   *  ("Mexicana") but not their potency. */
  const measured = $derived(isMushroom(substance) ? potencyNote(detail.strain ?? "") : "");
  /** What the name may not say ("natalensis" is mostly ochraceocentrata). */
  const identity = $derived(isMushroom(substance) ? identityNote(detail.strain ?? "") : "");
  /** A lower microdose cutoff for a strain measured stronger than usual. */
  const microCut = $derived(isMushroom(substance) ? strainMicroCutoff(detail.strain ?? "") : null);

  // ---- what it works out to ----
  const amountNum = $derived(amount === "" || amount == null ? null : Number(amount));
  const freshAs = $derived(
    form === "fresh" && amountNum != null && Number.isFinite(amountNum) ? measure(substance, amountNum, unit, detail) : null,
  );
  /** A cactus or truffle dose worked out at a typical potency, with its range. */
  const assumed = $derived.by(() => {
    if (amountNum == null || !Number.isFinite(amountNum)) return null;
    const m = measure(substance, amountNum, unit, detail);
    const r = m ? assumedRange(m) : null;
    return m?.assumed && r ? { m, lo: r[0], hi: r[1] } : null;
  });
  const n = (v: number) => +v.toFixed(v < 10 ? 1 : 0);
  /** What this dose's dried grams of a measured strain would hold: fresh at a
   *  tenth, a count at its weight each, an edible at its estimate in grams. */
  const estimate = $derived.by(() => {
    if (!measured) return "";
    const m = measure(substance, amountNum != null && Number.isFinite(amountNum) ? amountNum : null, unit, detail);
    return m ? potencyEstimate(detail.strain ?? "", inUnit(m.amount, m.unit, "g")) : "";
  });

  // ---- cactus: about how much mescaline ----
  /** The batch's strength, as a percentage of its dried weight: only a way to
   *  work out the estimate, never saved. */
  let pct = $state<number | null>(null);
  const grams = $derived(amountNum != null && Number.isFinite(amountNum) ? inUnit(amountNum, unit, "g") : null);
  function setMescaline(v: number | null) {
    detail = v == null || !Number.isFinite(v)
      ? { ...detail, estimate: null, estimate_unit: "" }
      : { ...detail, estimate: v, estimate_unit: CACTUS_ESTIMATE };
  }
  function fromStrength(p: number | null) {
    pct = p;
    if (p != null && Number.isFinite(p) && grams != null) setMescaline(Math.round(grams * p * 10));
  }

  // ---- mushrooms: how this dose was prepared ----
  /** Powder evens doses but weakens; a small whole dose can be mostly stem. */
  const handling = $derived.by(() => {
    if (!isMushroom(substance)) return null;
    const m = form === "" || form === "dried"
      ? measure(substance, amountNum != null && Number.isFinite(amountNum) ? amountNum : null, unit, detail)
      : null;
    return handlingNote(form, m ? inUnit(m.amount, m.unit, "g") : null);
  });
  /** Notes dismissed with "Got it", here and (remembered) in earlier forms. */
  let dismissed = $state<string[]>([]);
  const seen = (k: string) => {
    try { return localStorage.getItem(k) === "1"; } catch { return false; }
  };
  const handlingShown = $derived(handling && !dismissed.includes(handling.key) && !seen(handling.key) ? handling : null);
  function dismissHandling(k: string) {
    dismissed = [...dismissed, k];
    try { localStorage.setItem(k, "1"); } catch {}
  }

  let edibleNoteSeen = $state(false);
  try { edibleNoteSeen = localStorage.getItem(EDIBLE_NOTE) === "1"; } catch {}
  function dismissEdibleNote() {
    edibleNoteSeen = true;
    try { localStorage.setItem(EDIBLE_NOTE, "1"); } catch {}
  }
</script>

{#if forms.length}
  <div class="dd-row" role="group" aria-label="Form">
    <span class="dd-label">Form</span>
    {#each forms as f}
      <button type="button" class="dd-chip" class:on={shownForm === f.value} aria-pressed={shownForm === f.value} onclick={() => pickForm(f.value)}>{f.label}</button>
    {/each}
  </div>
  {#if cactus}
    <!-- cactus says its own, below -->
  {:else if truffle && form !== "edible"}
    {#if assumed}
      <p class="dd-note">About <strong>{n(assumed.m.amount)} mg psilocybin</strong>, at a typical {assumed.m.assumed?.typical}% for {form === "dried" || form === "powdered" ? "dried" : "fresh"} truffles. Batches measured {assumed.m.assumed?.low}–{assumed.m.assumed?.high}%, so this could be {n(assumed.lo)} to {n(assumed.hi)} mg.</p>
    {:else}
      <p class="dd-note">Truffles are read as mg of psilocybin at a typical strength: {form === "dried" || form === "powdered" ? "0.5% dried" : "0.1% fresh"}.</p>
    {/if}
  {:else if form === "fresh"}
    {#if !isMushroom(substance)}
      <p class="dd-note">Fresh weights are turned into dried ones only for mushrooms.</p>
    {:else if freshAs}
      <p class="dd-note">About <strong>{+freshAs.amount.toFixed(3)} g dried</strong>. Dose ranges are for dried mushrooms, and fresh ones are mostly water, so this is an estimate.</p>
    {:else}
      <p class="dd-note">Dose ranges are for dried mushrooms. Fresh ones are about ten times lighter once dried.</p>
    {/if}
  {:else if form === "edible"}
    <div class="dd-row">
      <label class="dd-label" for="dd-est">How much is in it?</label>
      <input id="dd-est" class="dd-num" type="number" step="any" min="0" placeholder="If you know" bind:value={detail.estimate} />
      <select aria-label="Estimate in" bind:value={detail.estimate_unit}>
        {#each ESTIMATE_UNITS as u}<option value={u.value}>{u.label}</option>{/each}
      </select>
    </div>
    <p class="dd-note">For the whole dose. Leave it blank if you don't know; a weight of chocolate or gummies isn't compared with mushroom ranges.</p>
    {#if !edibleNoteSeen}
      <p class="dd-note">
        Shop-bought “mushroom” edibles often aren't what the label says. Some contain Amanita muscaria (muscimol, a different drug with different interactions) or unlisted compounds; in 2024 one brand was recalled after people became ill and were hospitalized.
        <button type="button" class="dd-link" onclick={dismissEdibleNote}>Got it</button>
      </p>
    {/if}
  {:else if form === "7-oh"}
    <p class="dd-note">7-OH products are far stronger than kratom leaf and act like an opioid at any amount, so they aren't compared with leaf's ranges.</p>
  {:else if form === "extract"}
    <p class="dd-note">Extracts are stronger than leaf by weight, so they aren't compared with leaf's ranges.</p>
  {/if}
  {#if handlingShown}
    <p class="dd-note">
      {handlingShown.text}
      <button type="button" class="dd-link" onclick={() => dismissHandling(handlingShown.key)}>Got it</button>
    </p>
  {/if}
{/if}

{#if showStrain}
  <div class="dd-row">
    <label class="dd-label" for={strainId}>Strain</label>
    <input id={strainId} class="dd-name" list={`${strainId}-list`} autocomplete="off" placeholder="If you know, e.g. Golden Teacher"
      bind:value={detail.strain} />
    <datalist id={`${strainId}-list`}>
      {#each strains as s}<option value={s}></option>{/each}
    </datalist>
  </div>
  {#if identity}
    <p class="dd-note">{identity}</p>
  {/if}
  {#if measured}
    <p class="dd-note">
      {measured}
      {#if estimate}
        <strong>{estimate}</strong>
        {#if form === "fresh"}{" "}Fresh weight is read as a tenth of it dried, so this is rougher.{:else if form === "edible"}{" "}That's from your estimate of the dried mushroom in it.{/if}
      {/if}
      Batches vary a lot, so yours could be well above or below this.
      {#if microCut != null}{" "}For this strain, a microdose is up to {microCut} g dried (about {MICRO_MG} mg psilocybin, counting psilocin), not the usual {MICRO_G} g.{/if}
    </p>
  {/if}
{/if}

{#if cactus}
  <div class="dd-row">
    <label class="dd-label" for="dd-mesc">About how much mescaline?</label>
    <input id="dd-mesc" class="dd-num" type="number" step="any" min="0" placeholder="If you know"
      value={detail.estimate_unit === CACTUS_ESTIMATE ? detail.estimate : null}
      oninput={(e) => setMescaline(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))} />
    <span>mg</span>
  </div>
  {#if grams != null}
    <div class="dd-row">
      <label class="dd-label" for="dd-pct">Or this batch's strength</label>
      <input id="dd-pct" class="dd-num" type="number" step="any" min="0" max="10" placeholder="%" value={pct}
        oninput={(e) => fromStrength(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))} />
      <span>% mescaline</span>
    </div>
  {/if}
  {#if form === "fresh"}
    <p class="dd-note">Fresh cactus is mostly water, and how much varies, so no strength is assumed: without an estimate, the chart shows the timing, without a height.</p>
  {:else if assumed}
    <p class="dd-note">
      Left blank, it's read as about <strong>{n(assumed.m.amount)} mg mescaline</strong>, at a typical {assumed.m.assumed?.typical}% for dried {isPeyote(substance) ? "peyote" : "San Pedro"}.
      Cactus has measured {assumed.m.assumed?.low}% to {assumed.m.assumed?.high}%, so this could be {n(assumed.lo)} to {n(assumed.hi)} mg. Your own estimate, or the batch's strength, replaces it.
    </p>
  {:else}
    <p class="dd-note">Cactus varies a lot in strength. Leave this blank if you don't know, and a typical strength is assumed.</p>
  {/if}
{/if}

{#if counted && form !== "edible"}
  <div class="dd-row">
    <label class="dd-label" for="dd-each">In each {unit}</label>
    <select id="dd-each" value={pick} onchange={(e) => onPick(e.currentTarget.value)}>
      <option value="none">Not sure</option>
      {#each kinds as k}<option value={`k${k.id}`}>{k.label}: {k.per_unit} {k.per_unit_unit}</option>{/each}
      <option value="custom">Another amount…</option>
    </select>
  </div>
  {#if pick === "custom"}
    <div class="dd-row">
      <input class="dd-num" type="number" step="any" min="0" placeholder="Amount" aria-label="Amount in each" bind:value={detail.per_unit} />
      <select aria-label="Unit" bind:value={detail.per_unit_unit}>
        {#each MASS as u}<option>{u}</option>{/each}
      </select>
      <input class="dd-name" placeholder="Name, e.g. 00 caps" aria-label="Name these" bind:value={detail.unit_label} />
      <button type="button" class="dd-link" onclick={saveKind}>Save for next time</button>
    </div>
  {/if}
  {#if saveMsg}<p class="dd-note">{saveMsg}</p>{/if}
  {#if unit.trim().toLowerCase() === "pill"}
    <p class="dd-note">What a pressed pill claims and what it holds can differ, so its amount is “logged as”.</p>
  {/if}
{/if}

<style>
  .dd-row { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; margin: 0.35rem 0; }
  .dd-label { font-size: var(--fs-sm, 0.85rem); color: var(--muted, var(--text-2)); margin-right: 0.2rem; }
  .dd-chip {
    width: auto; min-height: var(--tap-min, 0); margin: 0; padding: 0.25rem 0.7rem; border-radius: 999px;
    border: 1px solid var(--line, var(--field-border, currentColor)); background: transparent;
    color: var(--muted, var(--text-2)); font: inherit; font-size: var(--fs-sm, 0.85rem); cursor: pointer;
  }
  .dd-chip.on {
    background: color-mix(in srgb, var(--accent) 22%, transparent); color: var(--accent);
    border-color: var(--accent); font-weight: 600;
  }
  /* Each screen styles its own fields, and those styles don't reach in here:
     match them from the shared colour tokens (phone first, then desktop). */
  .dd-row select, .dd-row input {
    width: auto; margin: 0; font: inherit; font-size: var(--fs-sm, 0.9rem);
    min-height: var(--tap-min, 2rem); padding: 0.3rem 0.6rem;
    border: 1px solid var(--field-border, var(--line, currentColor)); border-radius: var(--radius, 6px);
    background: var(--field, var(--card, transparent)); color: var(--text, var(--ink, inherit));
  }
  .dd-num { width: 6.5rem; flex: none; }
  .dd-name { width: 10rem; flex: 1 1 8rem; }
  .dd-row select { width: auto; flex: none; }
  .dd-note { margin: 0.2rem 0 0.5rem; font-size: var(--fs-sm, 0.85rem); color: var(--muted, var(--text-2)); }
  .dd-link {
    display: inline; width: auto; min-height: 0; margin: 0 0 0 0.25rem; padding: 0; border: 0; background: none;
    color: var(--accent); font: inherit; text-decoration: underline; cursor: pointer;
  }
</style>
