<script lang="ts">
  /**
   * The Transparency tab's side beside the paper. At the top, the earlier runs
   * and a run going with *Stop*. Then the run shown: each of the five
   * statements with its judgement chip, explanation, data level (for data
   * availability), how it was judged (`statementNote`) and its quotes, with its
   * facts beneath it: the funders (industry marked), declared conflicts, and
   * registry IDs with those the patterns refused and those found in the text.
   * Then the industry-ties line, the steps that failed; *Continue* for an
   * incomplete run and *Re-run*; the caption. Without a run it says why none
   * can start, or why the newest cannot be read. Its run state lives in the
   * tab host, since this remounts on every tab switch.
   * `run`: the run shown, or null when there is none; `readOnly` when it is an
   *   earlier one (`oncurrent` returns to the newest).
   * `currentError`: why the newest run on the latest text cannot be read, or null.
   * `unreadable`: why the run last opened from the history cannot be read, or null.
   * `latestCanonicalId`: the paper's latest text, for the caption.
   * `current`: the citation in focus, or null; `oncite` is called when one is clicked.
   * `running` / `stopping`: a run is going / its stop was pressed.
   * `progress`: the latest event of the run going, null before one arrives.
   * `clock`: the running run's clock, for its status bar (`RunStatus`).
   * `blocked`: why nothing can be run on this text, or null.
   * `needsModel`: no model is chosen, so the tab asks for one.
   * `chosenModel`: the model chosen in Settings, for *Continue*'s label.
   * `notice`: why a run did not start, or null; `settings` when Settings can fix it.
   * `offer`: the first run is offered (no run on the latest text, none going).
   * `offerContinue`: *Continue* is offered for the run shown.
   * `earlier`: the paper's other runs; `onopen` shows one.
   * `busy`: a load is running; actions wait.
   * `navBusy`: something on the paper screen is running; leaving for Settings waits.
   * `onrun`: a new run; `oncontinue`: the shown run's remaining steps;
   *   `onstop`, `onsettings`: stop the run, open Settings.
   */
  import RunStatus from "./RunStatus.svelte";
  import EvidenceQuotes from "./EvidenceQuotes.svelte";
  import type { RunClock } from "../lib/runStatus.svelte";
  import type { TransparencyEvent, TransparencyRunSummary, TransparencyRunView } from "../lib/api";
  import { CREATED_AT_FORMAT, parseSqliteUtc } from "../lib/interrogator";
  import type { PicoNotice } from "../lib/pico";
  import {
    citeKeys,
    continueCaption,
    continueHint,
    currentErrorNote,
    dataLevelLabel,
    foundCitations,
    judgementLabel,
    registryIdNote,
    runCaption,
    runningNote,
    statementLabel,
    statementNote,
    tiesLine,
    unreadableRunNote,
    type TransparencyCite,
  } from "../lib/transparency";

  let {
    run,
    readOnly,
    currentError,
    unreadable,
    latestCanonicalId,
    current,
    oncite,
    running,
    stopping,
    progress,
    clock,
    blocked,
    needsModel,
    chosenModel,
    notice,
    offer,
    offerContinue,
    earlier,
    busy,
    navBusy,
    onrun,
    oncontinue,
    onstop,
    onopen,
    oncurrent,
    onsettings,
  }: {
    run: TransparencyRunView | null;
    readOnly: boolean;
    currentError: string | null;
    unreadable: string | null;
    latestCanonicalId: number;
    current: TransparencyCite | null;
    oncite: (cite: TransparencyCite) => void;
    running: boolean;
    stopping: boolean;
    progress: TransparencyEvent | null;
    clock: RunClock;
    blocked: string | null;
    needsModel: boolean;
    chosenModel: string | null;
    notice: PicoNotice | null;
    offer: boolean;
    offerContinue: boolean;
    earlier: TransparencyRunSummary[];
    busy: boolean;
    navBusy: boolean;
    onrun: () => void;
    oncontinue: () => void;
    onstop: () => void;
    onopen: (runId: number) => void;
    oncurrent: () => void;
    onsettings: () => void;
  } = $props();

  /** One line of the earlier-runs list: when, by which model, whether finished, and whether on an older text. */
  function earlierLabel(s: TransparencyRunSummary): string {
    const when = parseSqliteUtc(s.created_at)?.toLocaleString(undefined, CREATED_AT_FORMAT) ?? s.created_at;
    const unfinished = s.status === "complete" ? "" : " · not complete";
    const older = s.canonical_id === latestCanonicalId ? "" : " · on an earlier version of the text";
    return `${when} · ${s.model}${unfinished}${older}`;
  }

  /** Whether nothing runs or loads, so the tab's actions may start. */
  let idle = $derived(!running && !busy);
  /** Beside *Re-run*, what Continue would use (the run's own model and text), when Continue is offered. */
  let hint = $derived(run && offerContinue ? continueHint(run, chosenModel) : null);
  /** The industry-ties line of the run shown, or null until it can say. */
  let ties = $derived(run ? tiesLine(run) : null);
</script>

<div class="head">
  {#if readOnly}
    <span class="caption">earlier run</span>
    <button onclick={oncurrent} disabled={!idle}>← Current run</button>
  {/if}
  {#if earlier.length}
    <details>
      <summary>Earlier runs ({earlier.length})</summary>
      <ul>
        {#each earlier as s (s.id)}
          <li><button class="link" onclick={() => onopen(s.id)} disabled={!idle}>{earlierLabel(s)}</button></li>
        {/each}
      </ul>
    </details>
  {/if}
</div>

<div class="body">
  {#if running}
    <RunStatus {clock} note={runningNote(progress, stopping)} {stopping} {onstop} />
  {/if}
  {#if blocked && !run}
    <p class="muted">{blocked}</p>
  {:else if needsModel && !run}
    <p>Choose a model in Settings to assess the paper's transparency.</p>
    <button onclick={onsettings} disabled={navBusy}>Settings</button>
  {:else if notice}
    <p>{notice.text}</p>
    {#if notice.settings}<button onclick={onsettings} disabled={navBusy}>Settings</button>{/if}
  {/if}
  {#if currentError && !readOnly}
    <p class="failed">{currentErrorNote(currentError)}</p>
  {/if}
  {#if unreadable}
    <p class="failed">{unreadableRunNote(unreadable)}</p>
  {/if}
  {#if offer && !blocked && !needsModel}
    <button class="primary" onclick={onrun} disabled={!idle}>Assess transparency</button>
  {/if}
  {#if run}
    <div class="run">
      {#each run.statements as s (s.statement)}
        {@const note = statementNote(s)}
        <section class="box" aria-label={statementLabel(s.statement)}>
          <h3>
            {statementLabel(s.statement)}
            <span class="prisma-chip {s.judgement ?? 'not_assessed'}">{judgementLabel(s.judgement)}</span>
          </h3>
          {#if s.data_level}<p>Data: {dataLevelLabel(s.data_level)}</p>{/if}
          {#if s.explanation}<p class="explanation">{s.explanation}</p>{/if}
          {#if note}<p class="note">{note}</p>{/if}
          <EvidenceQuotes
            citations={s.quotes.citations}
            lost={s.quotes}
            citeKey={citeKeys.statement(s.statement)}
            {current}
            {oncite}
          />
          {#if s.statement === "funding" && run.funders.length}
            <h4>Funders</h4>
            {#each run.funders as f, i (i)}
              <div class="fact">
                <p>
                  {f.name}{#if f.industry}<span class="tag">industry</span>{/if}
                  {#if f.unbacked}<span class="note"> (not found in the paper, so no tie)</span>{/if}
                </p>
                <EvidenceQuotes citations={f.quotes.citations} lost={f.quotes} citeKey={citeKeys.funder(i)} {current} {oncite} />
              </div>
            {/each}
          {:else if s.statement === "conflicts_of_interest" && run.conflicts.length}
            <h4>Declared conflicts</h4>
            {#each run.conflicts as c, i (i)}
              <div class="fact">
                <p>
                  {c.author ? `${c.author}: ` : ""}{c.declared}
                  {#if c.unbacked}<span class="note"> (not found in the paper, so no tie)</span>{/if}
                </p>
                <EvidenceQuotes citations={c.quotes.citations} lost={c.quotes} citeKey={citeKeys.conflict(i)} {current} {oncite} />
              </div>
            {/each}
          {:else if s.statement === "registration" && (run.registry_ids.length || run.refused_ids.length || run.found_ids.length)}
            <h4>Registry IDs</h4>
            {#each run.registry_ids as r, i (i)}
              {@const idNote = registryIdNote(r)}
              <div class="fact">
                <p>
                  {r.id}
                  {#if idNote}<span class="note"> ({idNote})</span>{/if}
                </p>
                <EvidenceQuotes
                  citations={r.quotes.citations}
                  lost={r.quotes}
                  citeKey={citeKeys.registryId(i)}
                  {current}
                  {oncite}
                />
              </div>
            {/each}
            {#if run.refused_ids.length}
              <p class="note">Not a registry ID any known registry uses: {run.refused_ids.join(", ")}</p>
            {/if}
            {#if run.found_ids.length}
              <p class="note">In the text, but not among the IDs taken from the model:</p>
              <EvidenceQuotes citations={foundCitations(run)} lost={null} citeKey={citeKeys.found} {current} {oncite} />
            {/if}
          {/if}
        </section>
      {/each}
      {#if ties}<p class="count">{ties}</p>{/if}
      {#each run.failed_steps as f}
        <p class="failed">{f.label} failed: {f.error_message}</p>
      {/each}
      {#if offerContinue || (!readOnly && !blocked)}
        <div class="actions">
          {#if offerContinue}
            <button class="primary" onclick={oncontinue} disabled={!idle}>{continueCaption(run, chosenModel)}</button>
          {/if}
          {#if !readOnly && !blocked}
            <button onclick={onrun} disabled={!idle}>Re-run</button>
            {#if hint}<span class="note">{hint}</span>{/if}
          {/if}
        </div>
      {/if}
      <p class="caption muted">{runCaption(run, latestCanonicalId)}</p>
    </div>
  {/if}
</div>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--rule);
    font-family: var(--sans);
  }
  .head:empty {
    display: none;
  }
  .caption {
    margin: 0;
    font-size: 0.75rem;
  }
  .head .caption {
    font-size: 0.85rem;
    font-style: italic;
  }
  details {
    font-size: 0.85rem;
  }
  .head details ul {
    margin: 0.25rem 0 0;
    padding-left: 1rem;
  }
  .link {
    border: none;
    padding: 0.15rem 0;
    text-align: left;
    text-decoration: underline;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.5rem;
    padding: 0.75rem;
    font-family: var(--sans);
    font-size: 0.9rem;
  }
  .body p {
    margin: 0;
  }
  .run {
    align-self: stretch;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .box {
    padding: 0.5rem 0.7rem;
    border: 1px solid var(--rule);
    border-radius: 10px;
  }
  h3 {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    justify-content: space-between;
    margin: 0 0 0.3rem;
    font-size: 0.8rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }
  h4 {
    margin: 0.5rem 0 0.2rem;
    font-size: 0.8rem;
  }
  .fact + .fact {
    margin-top: 0.4rem;
  }
  .tag {
    margin-left: 0.4rem;
    padding: 0 0.3rem;
    border: 1px solid var(--rule);
    border-radius: 4px;
    font-size: 0.75rem;
  }
  .explanation {
    margin-top: 0.3rem;
  }
  .note {
    font-size: 0.85rem;
    font-style: italic;
  }
  .count {
    font-weight: 700;
  }
  .failed {
    color: var(--err-ink);
    font-size: 0.85rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
</style>
