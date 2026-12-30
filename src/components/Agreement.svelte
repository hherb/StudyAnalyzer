<script lang="ts">
  /**
   * The Agreement screen (design 2026-12-28, §8 and §9): how far the raters of
   * the imported appraisal files and the reviewer appraising now agree. It
   * asks *Who is appraising?* first when Rust says to, since opening it marks
   * the imported papers as seen by that reviewer. Papers not yet marked are
   * said before anything is shown (*Open* or *Back*); an open blind appraisal
   * of one withholds the screen. The report is read on each opening
   * (`AgreementScreen`) and drawn by `AgreementReport`.
   * `onread`: called as each read starts, so the host clears an earlier message.
   * `onerror`: called with each failure to show, already logged.
   * `onback`: leaves for the Papers screen.
   */
  import { onMount, untrack } from "svelte";
  import type { CommandError } from "../lib/api";
  import { AGREEMENT_LABELS, noticeText, paperIds } from "../lib/agreement";
  import { AgreementScreen } from "../lib/agreementScreen.svelte";
  import { REVIEWER_LABELS, canSwitch, currentReviewer } from "../lib/reviewers";
  import AgreementReport from "./AgreementReport.svelte";
  import Reviewers from "./Reviewers.svelte";

  let {
    onread,
    onerror,
    onback,
  }: { onread: () => void; onerror: (err: CommandError) => void; onback: () => void } = $props();

  const screen = new AgreementScreen(untrack(() => ({ onread, onerror })));
  let reviewers = $derived(screen.reviewers);
  let view = $derived(screen.view);

  onMount(() => void screen.start());
</script>

<div class="screen agreement">
  <h2>{AGREEMENT_LABELS.heading}</h2>
  {#if reviewers && screen.asking}
    <h3>{reviewers.reviewers.length === 0 ? REVIEWER_LABELS.first : REVIEWER_LABELS.who}</h3>
    <Reviewers
      view={reviewers}
      edit={false}
      busy={screen.loading}
      onchange={(v) => screen.chosen(v)}
      {onerror}
      oncancel={reviewers.ask ? undefined : () => (screen.choosing = false)}
    />
  {:else if reviewers}
    <p>
      {REVIEWER_LABELS.appraising} <strong><bdi>{currentReviewer(reviewers)?.name}</bdi></strong>
      {#if canSwitch(reviewers)}
        <button type="button" disabled={screen.loading} onclick={() => (screen.choosing = true)}>{REVIEWER_LABELS.switch}</button>
      {/if}
    </p>
    {#if view?.status === "withheld"}
      <p>{AGREEMENT_LABELS.withheld}</p>
      <ul>
        {#each view.papers as paper, i (i)}
          <li>{#if paper.title}<bdi>{paper.title}</bdi>{" · "}{/if}{paperIds(paper)}</li>
        {/each}
      </ul>
      <p>{AGREEMENT_LABELS.withheldHelp}</p>
      <button type="button" onclick={onback}>{AGREEMENT_LABELS.back}</button>
    {:else if view?.status === "notice"}
      <div class="notice" role="alertdialog" aria-label={AGREEMENT_LABELS.heading}>
        <p>{noticeText(view.papers)}</p>
        <button type="button" class="primary" disabled={screen.loading} onclick={() => screen.load(true)}>{AGREEMENT_LABELS.open}</button>
        <button type="button" onclick={onback}>{AGREEMENT_LABELS.back}</button>
      </div>
    {:else if view?.status === "report"}
      <AgreementReport report={view.report} />
    {/if}
  {/if}
  {#if screen.loading}<p role="status">Loading…</p>{/if}
  {#if screen.failed}
    <p>{AGREEMENT_LABELS.failed}</p>
    <button type="button" onclick={() => screen.retry()}>{AGREEMENT_LABELS.retry}</button>
  {/if}
</div>

<style>
  .agreement {
    font-family: var(--sans);
  }
  h2,
  h3 {
    font-size: 1rem;
    color: var(--accent);
  }
  .notice {
    border: 1px solid currentColor;
    padding: 0.5em 1em;
    max-width: 40rem;
  }
</style>
