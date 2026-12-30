<script lang="ts">
  /**
   * The report of the Agreement screen (design 2026-12-28, §8): what it rests
   * on, the tables of the comparison chosen, the rules followed, and all that
   * was left out.
   * `report`: the report as Rust gives it.
   */
  import type { AgreementKind, AgreementReport } from "../lib/api";
  import {
    AGREEMENT_LABELS,
    EMPTY_LABELS,
    KIND_LABELS,
    conformanceLine,
    groupsShown,
    leftOutByReason,
    outcomeName,
    ownLeftOutLine,
    paperIds,
    raterChoices,
    raterNames,
    reportLine,
    type RaterChoice,
  } from "../lib/agreement";
  import AgreementGroup from "./AgreementGroup.svelte";

  let { report }: { report: AgreementReport } = $props();

  /** Which classes of rater are compared. */
  let kind = $state<AgreementKind>("mixed");
  /** The raters the tables are narrowed to. */
  let choice = $state<RaterChoice>("all");

  let names = $derived(raterNames(report.raters));
  let choices = $derived(raterChoices(report, kind));
  let groups = $derived(groupsShown(report, kind, choice));
  let leftOut = $derived(leftOutByReason(report));
  let ownLeftOut = $derived(ownLeftOutLine(report.own_left_out));
</script>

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
{#if leftOut.length === 0 && !ownLeftOut}
  <p>{report.own_error ? AGREEMENT_LABELS.onlyOwnLeftOut : AGREEMENT_LABELS.nothingLeftOut}</p>
{/if}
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

<style>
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
  .record {
    font-size: 0.8rem;
    overflow-wrap: anywhere;
  }
  .problem {
    color: var(--err-ink);
  }
</style>
