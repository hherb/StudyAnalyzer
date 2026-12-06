<script lang="ts">
  /**
   * The export of the appraisals of the reviewer appraising now, under
   * Settings' reviewers (design 2026-12-04, §5 and §7): their consent (its
   * date, the tick that their name may be in the file, *Withdraw consent*)
   * and the two exports, *Export my appraisals* (what changed since the last
   * one) and *Export all*. Without a consent to the current text a button
   * first shows the text with the tick, off, and *I agree* / *Not now*;
   * agreeing stores the consent and goes on to the export, *Not now* exports
   * nothing. Rust shows the save dialog and writes the file; this never
   * holds a path. While the view asks who is appraising it shows only a line
   * saying to choose, so nobody exports the last person's appraisals.
   * `view`: the reviewers as Rust reads them.
   * `onchange`: called with the view after a consent given or withdrawn.
   * `onerror`: called with each failure to show, already logged.
   */
  import * as api from "../lib/api";
  import { EXPORT_LABELS, consentLine, currentReviewer, exportNotice } from "../lib/reviewers";

  let {
    view,
    onchange,
    onerror,
  }: {
    view: api.ReviewersView;
    onchange: (v: api.ReviewersView) => void;
    onerror: (err: api.CommandError) => void;
  } = $props();

  /** The reviewer appraising now, once this launch's choice is made. */
  const who = $derived(view.ask ? null : currentReviewer(view));
  /** Whether a command of this component runs. */
  let calling = $state(false);
  /** The export waiting for consent (true: *Export all*), or null when the consent text is not shown. */
  let asking = $state<boolean | null>(null);
  /** The tick of the consent prompt: off each time it opens. */
  let tick = $state(false);
  /** What the last export came to, in words. */
  let notice = $state<string | null>(null);
  /** The id of the reviewer appraising now, or null. */
  const whoId = $derived(who?.id ?? null);

  // A change of who is appraising closes the consent prompt and drops the last export's notice: both were the other reviewer's.
  $effect(() => {
    void whoId;
    asking = null;
    notice = null;
  });

  /** Runs one command; logs and shows its failure. Returns what it returned, or null when it failed. */
  async function run<T>(where: string, fn: () => Promise<T>): Promise<T | null> {
    calling = true;
    try {
      return await fn();
    } catch (e) {
      const err = api.toCommandError(e);
      console.error(where, err);
      api.logFailure(where, err);
      onerror(err);
      return null;
    } finally {
      calling = false;
    }
  }

  /** The settled consent's name tick changed: stores it, and puts the box back to what is stored when that fails. */
  async function retick(box: HTMLInputElement) {
    if (!(await consent(box.checked))) box.checked = who?.name_in_export ?? false;
  }

  /** Stores the consent with the name tick `named`. Returns whether it is stored. */
  async function consent(named: boolean): Promise<boolean> {
    const v = await run("give consent", () => api.giveConsent(named));
    if (v) onchange(v);
    return v !== null;
  }

  /** Exports (everything with `full`), asking for consent first when there is none. */
  async function exportNow(full: boolean) {
    notice = null;
    if (!who?.consented_at) {
      tick = false;
      asking = full;
      return;
    }
    await send(full);
  }

  /** Runs the export and shows what it came to, unless who is appraising changed meanwhile. */
  async function send(full: boolean) {
    const id = whoId;
    const outcome = await run("export appraisals", () => api.exportAppraisals(full));
    if (outcome && whoId === id) notice = exportNotice(outcome);
  }

  /** *I agree*: stores the consent, then goes on to the export that asked for it. */
  async function agree() {
    const full = asking;
    if (full === null || !(await consent(tick))) return;
    asking = null;
    await send(full);
  }

  /** Withdraws the consent. */
  async function withdraw() {
    notice = null;
    const v = await run("withdraw consent", () => api.withdrawConsent());
    if (v) onchange(v);
  }
</script>

<h4>{EXPORT_LABELS.heading}</h4>
{#if !who}
  <p class="muted">{EXPORT_LABELS.choose}</p>
{:else if asking !== null}
  <p>{view.consent_text}</p>
  <label><input type="checkbox" bind:checked={tick} /> {EXPORT_LABELS.nameTick}</label>
  <div class="row">
    <button type="button" class="primary" disabled={calling} onclick={agree}>{EXPORT_LABELS.agree}</button>
    <button type="button" disabled={calling} onclick={() => (asking = null)}>{EXPORT_LABELS.notNow}</button>
  </div>
{:else}
  {#if who.consented_at}
    <p class="muted">{consentLine(who.name, who.consented_at)}</p>
    <label>
      <input type="checkbox" checked={who.name_in_export} disabled={calling} onchange={(e) => retick(e.currentTarget)} />
      {EXPORT_LABELS.nameTick}
    </label>
  {:else}
    <p class="muted">{who.consent_outdated ? EXPORT_LABELS.consentChanged : EXPORT_LABELS.noConsent}</p>
  {/if}
  <div class="row">
    <button type="button" class="primary" disabled={calling} onclick={() => exportNow(false)}>{EXPORT_LABELS.incremental}</button>
    <button type="button" disabled={calling} onclick={() => exportNow(true)}>{EXPORT_LABELS.full}</button>
    {#if who.consented_at}
      <button type="button" disabled={calling} onclick={withdraw}>{EXPORT_LABELS.withdraw}</button>
    {/if}
  </div>
  {#if notice}<p role="status">{notice}</p>{/if}
{/if}

<style>
  h4 {
    margin: 0.75rem 0 0.25rem;
    font-family: var(--sans);
  }
  p,
  label {
    font-family: var(--sans);
  }
  label {
    display: block;
    margin: 0.35rem 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0.5rem 0;
  }
  .muted {
    color: var(--muted, inherit);
    opacity: 0.8;
  }
</style>
