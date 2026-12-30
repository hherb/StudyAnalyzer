<script lang="ts">
  /**
   * The Agreement screen (design 2026-12-28, §8 and §9): how far the raters of
   * the imported appraisal files and the reviewer appraising now agree. It
   * asks *Who is appraising?* first when Rust says to, since opening it marks
   * the imported papers as seen by that reviewer. Papers not yet marked are
   * said before anything is shown (*Open* or *Back*); an open blind appraisal
   * of one withholds the screen. The report is read on each opening.
   * `onerror`: called with each failure to show, already logged.
   * `onback`: leaves for the Papers screen.
   */
  import { onMount } from "svelte";
  import * as api from "../lib/api";
  import {
    AGREEMENT_LABELS,
    EMPTY_LABELS,
    KIND_LABELS,
    conformanceLine,
    groupsShown,
    leftOutByReason,
    noticeText,
    outcomeName,
    ownLeftOutLine,
    paperIds,
    raterChoices,
    raterNames,
    reportLine,
    type RaterChoice,
  } from "../lib/agreement";
  import { appraisalWritesSettled } from "../lib/appraisalTab.svelte";
  import { REVIEWER_LABELS, canSwitch, currentReviewer } from "../lib/reviewers";
  import AgreementGroup from "./AgreementGroup.svelte";
  import Reviewers from "./Reviewers.svelte";

  let { onerror, onback }: { onerror: (err: api.CommandError) => void; onback: () => void } = $props();

  /** The reviewers, or null until read. */
  let reviewers = $state<api.ReviewersView | null>(null);
  /** Whether *Switch* shows the reviewer prompt. */
  let choosing = $state(false);
  /** What Rust gave for the reviewer appraising, or null while it is read (or could not be). */
  let view = $state<api.AgreementView | null>(null);
  /** Whether a read runs. */
  let loading = $state(false);
  /** Which classes of rater are compared. */
  let kind = $state<api.AgreementKind>("mixed");
  /** The raters the tables are narrowed to. */
  let choice = $state<RaterChoice>("all");

  let report = $derived(view?.status === "report" ? view.report : null);
  let names = $derived(report ? raterNames(report.raters) : []);
  let choices = $derived(report ? raterChoices(report, kind) : null);
  let groups = $derived(report ? groupsShown(report, kind, choice) : []);
  let leftOut = $derived(report ? leftOutByReason(report) : []);
  let ownLeftOut = $derived(report ? ownLeftOutLine(report.own_left_out) : null);

  /** Runs one read, logging and showing its failure. */
  async function read(where: string, fn: () => Promise<void>) {
    loading = true;
    try {
      await fn();
    } catch (e) {
      const err = api.toCommandError(e);
      console.error(where, err);
      api.logFailure(where, err);
      onerror(err);
    } finally {
      loading = false;
    }
  }

  /** Reads the view of the reviewer appraising; `open` is their *Open* after the notice. */
  const load = (open: boolean) =>
    read("agreement", async () => {
      view = null;
      // A note still being stored as its tab closed belongs in the report.
      await appraisalWritesSettled();
      view = await api.agreement(open);
    });

  /** Takes who is appraising; once that is settled, reads their view from the start. */
  function chosen(v: api.ReviewersView) {
    reviewers = v;
    choosing = false;
    choice = "all";
    view = null;
    if (!v.ask) load(false);
  }

  onMount(() => read("reviewers", async () => chosen(await api.reviewers())));
</script>

<div class="screen agreement">
  <h2>{AGREEMENT_LABELS.heading}</h2>
  {#if reviewers && (reviewers.ask || choosing)}
    <h3>{reviewers.reviewers.length === 0 ? REVIEWER_LABELS.first : REVIEWER_LABELS.who}</h3>
    <Reviewers
      view={reviewers}
      edit={false}
      busy={loading}
      onchange={chosen}
      {onerror}
      oncancel={reviewers.ask ? undefined : () => (choosing = false)}
    />
  {:else if reviewers}
    <p>
      {REVIEWER_LABELS.appraising} <strong><bdi>{currentReviewer(reviewers)?.name}</bdi></strong>
      {#if canSwitch(reviewers)}
        <button type="button" disabled={loading} onclick={() => (choosing = true)}>{REVIEWER_LABELS.switch}</button>
      {/if}
    </p>
    {#if view?.status === "withheld"}
      <p>{AGREEMENT_LABELS.withheld}</p>
      <ul>
        {#each view.papers as title, i (i)}<li><bdi>{title}</bdi></li>{/each}
      </ul>
      <p>{AGREEMENT_LABELS.withheldHelp}</p>
      <button type="button" onclick={onback}>{AGREEMENT_LABELS.back}</button>
    {:else if view?.status === "notice"}
      <div class="notice" role="alertdialog" aria-label={AGREEMENT_LABELS.heading}>
        <p>{noticeText(view.papers)}</p>
        <button type="button" class="primary" disabled={loading} onclick={() => load(true)}>{AGREEMENT_LABELS.open}</button>
        <button type="button" onclick={onback}>{AGREEMENT_LABELS.back}</button>
      </div>
    {:else if report && choices}
      <p class="muted">{reportLine(report)}</p>
      <p>{AGREEMENT_LABELS.intro}</p>
      {#if report.files === 0}<p>{AGREEMENT_LABELS.sources}</p>{/if}
      {#if report.own_error}
        <p class="problem">{AGREEMENT_LABELS.ownError} <bdi>{report.own_error}</bdi></p>
      {/if}
      <div class="controls">
        <fieldset>
          <legend>{AGREEMENT_LABELS.compare}</legend>
          {#each Object.entries(KIND_LABELS) as [value, label] (value)}
            <label>
              <input type="radio" name="agreement-kind" {value} bind:group={kind} onchange={() => (choice = "all")} />
              {label}
            </label>
          {/each}
        </fieldset>
        {#if choices.pairs.length > 1}
          <label>
            {AGREEMENT_LABELS.raters}
            <select bind:value={choice}>
              <option value="all">{AGREEMENT_LABELS.all}</option>
              <optgroup label={AGREEMENT_LABELS.oneRater}>
                {#each choices.raters as [value, label] (value)}<option {value}>{label}</option>{/each}
              </optgroup>
              <optgroup label={AGREEMENT_LABELS.onePair}>
                {#each choices.pairs as [value, label] (value)}<option {value}>{label}</option>{/each}
              </optgroup>
            </select>
          </label>
        {/if}
      </div>
      {#if groups.length === 0}
        <p>{EMPTY_LABELS[kind]}</p>
      {:else}
        {#if groups.some((g) => g.directed)}<p class="muted">{AGREEMENT_LABELS.stricterHelp}</p>{/if}
        {#each groups as group (report.groups.indexOf(group))}
          <AgreementGroup {group} items={report.items} {names} />
        {/each}
      {/if}
      {#if report.conformance.length}
        <h3>{AGREEMENT_LABELS.rules}</h3>
        <ul>
          {#each report.conformance as c (c.rater)}<li><bdi>{names[c.rater]}</bdi>: {conformanceLine(c)}</li>{/each}
        </ul>
      {/if}
      <h3>{AGREEMENT_LABELS.leftOut}</h3>
      {#if leftOut.length === 0 && !ownLeftOut}<p>{AGREEMENT_LABELS.nothingLeftOut}</p>{/if}
      {#each leftOut as { label, entries } (label)}
        <details>
          <summary>{label}: {entries.length}</summary>
          <ul>
            {#each entries as x, i (i)}
              {@const paper = report.papers[x.paper]}
              <li>
                {#if paper.title}<bdi>{paper.title}</bdi>{" · "}{/if}{paperIds(paper)}
                {#if x.outcome}<div>Outcome: <bdi>{outcomeName(x.outcome)}</bdi></div>{/if}
                <div>
                  {#each x.raters as r, j (j)}{j ? " and " : ""}<bdi>{names[r]}</bdi>{/each}
                </div>
                <div class="muted record">Records: {x.records.join(", ")}</div>
              </li>
            {/each}
          </ul>
        </details>
      {/each}
      {#if ownLeftOut}<p>{ownLeftOut}</p>{/if}
    {/if}
  {/if}
  {#if loading}<p role="status">Loading…</p>{/if}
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
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1rem;
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    border: 1px solid var(--rule);
  }
  select {
    font: 1rem var(--sans);
    max-width: 100%;
    padding: 0.4rem;
    background: transparent;
    color: var(--ink);
    border: 1px solid var(--rule);
    border-radius: 4px;
  }
  .notice {
    border: 1px solid currentColor;
    padding: 0.5em 1em;
    max-width: 40rem;
  }
  .record {
    font-size: 0.8rem;
    overflow-wrap: anywhere;
  }
  .problem {
    color: var(--err-ink);
  }
</style>
