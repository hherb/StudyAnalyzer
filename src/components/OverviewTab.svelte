<script lang="ts">
  /**
   * The Overview tab (design 2026-12-07, §4): every stored assessment of the
   * paper at a glance, one radar per primary outcome of a trial and one for a
   * review, each model's newest run a coloured shape, the reviewer's own
   * appraisal drawn bold on top. Under each radar its legend and a table of the same
   * values in words; under them all, the notes on runs that draw no shape. It
   * runs nothing and cites nothing, so it has no *Paper* side. It loads on
   * mount (the tab remounts on every switch, so it is always fresh); *Show the
   * machine's verdicts* loads it again with the hidden runs shown, which Rust
   * records. Above the radars, the paper's retraction status in words (design
   * 2026-12-08, §5.5), also the last axis of every radar; when a check is due
   * it asks for it once per mount (*Checking Crossref…*), then loads again, and
   * it loads again whenever the Retraction Watch database changes. Beside
   * retraction, every radar has the transparency axis (design 2026-12-09, §6):
   * each model's shape takes its own newest transparency run's disclosure
   * completeness. Its table row adds the industry ties in words, each cell of
   * a model with a run a button that opens it; the runs of models with no shape
   * on a radar are listed under it, and on their own when the paper has no radar.
   * `paperId`: the paper.
   * `onopen(tab, runId)`: an axis, a table row or a transparency cell was
   *   clicked; opens that tab (`axisTarget`), on `runId` when it names a run.
   * `onerror`: called with every failure to show, already logged.
   * `runs`: the runs going that feed it (`overviewRuns`), each drawn as its
   *   status bar on top; when one ends, the tab loads again.
   */
  import { onMount, untrack } from "svelte";
  import * as api from "../lib/api";
  import {
    MODEL_PALETTE,
    TRANSPARENCY_KEY,
    axisLabel,
    axisTarget,
    fetchOverview,
    latestOnly,
    modelColours,
    noteLine,
    nothingToShow,
    opensTab,
    radarTitle,
    retractionLine,
    shouldCheck,
    transparencyCell,
    transparencyEntry,
    undrawnTransparency,
    valueLabel,
    withheldLine,
  } from "../lib/overview";
  import Radar from "./Radar.svelte";
  import RunStatus from "./RunStatus.svelte";
  import { anyEnded, type OverviewRun } from "../lib/runStatus.svelte";

  let {
    paperId,
    onopen,
    onerror,
    runs,
  }: {
    paperId: string;
    runs: OverviewRun[];
    onopen: (tab: api.OverviewTarget, runId: number | null) => void;
    onerror: (err: api.CommandError) => void;
  } = $props();

  /** The view; null until the first load succeeds. */
  let view = $state<api.OverviewView | null>(null);
  /** Whether a load is running, so *Show the machine's verdicts* waits. */
  let working = $state(false);
  /** Whether the last load failed (already reported), so the tab offers to try again. */
  let failed = $state(false);
  /** Whether the paper's retraction check was asked since the tab mounted, so a failing one is not asked again at once. */
  let checked = false;
  /** Whether the paper's retraction check runs now. */
  let checking = $state(false);
  /** The last `reveal` asked for, so a reload after a check or a database change keeps it. */
  let revealed = false;

  /** The reference's name in the legend and the table. */
  const REFERENCE_NAME = "Your appraisal";

  /** Each model's colour in this view, every model's different (`modelColours`): the hidden ones and every run shape's. */
  let colours = $derived(
    modelColours(
      [
        ...(view?.hidden ?? []),
        ...(view?.radars ?? []).flatMap((r) => r.shapes.flatMap((s) => (s.source.kind === "run" ? [s.source.model] : []))),
      ],
      MODEL_PALETTE,
    ),
  );
  /** A model's colour; every model drawn is in `colours`, so the fallback is never reached. */
  const colourOf = (model: string) => colours.get(model) ?? MODEL_PALETTE[0];

  /** Begins a load and tells whether it is still the latest (`latestOnly`). */
  const beginLoad = latestOnly();

  /**
   * Loads the view; `reveal` first shows a blind reviewer the machine's
   * verdicts. A failure is logged and reported. Loads may overlap (a run
   * ending, the Retraction Watch database changing, a check done): only the
   * latest one's view is kept, and only it asks for a check (#189).
   */
  async function load(reveal: boolean) {
    const latest = beginLoad();
    revealed = revealed || reveal;
    working = true;
    failed = false;
    try {
      const got = await fetchOverview(
        () => api.overview(paperId, reveal),
        (err) => {
          if (latest()) failed = true;
          api.logFailure("overview", err);
          onerror(err);
        },
      );
      if (got && latest()) view = got;
    } finally {
      if (latest()) working = false;
    }
    if (latest() && view && shouldCheck(view, checked)) await check();
  }

  /** Asks Crossref and the record sources what is due about the paper's retraction status, then loads again; a failure is logged and reported. */
  async function check() {
    checked = true;
    checking = true;
    try {
      await api.checkRetraction(paperId);
    } catch (e) {
      const err = api.toCommandError(e);
      api.logFailure("retraction check", err);
      onerror(err);
    } finally {
      checking = false;
    }
    await load(revealed);
  }

  /** Axis `key` of `radar` was clicked: opens its tab, on a run when it names one (`axisTarget`); the retraction axis opens nothing. */
  function open(radar: api.OverviewRadar, key: string) {
    const target = view && axisTarget(view, radar, key);
    if (target) onopen(target.tab, target.runId);
  }

  /** A shape's name in the legend and the table's header. */
  function shapeName(s: api.OverviewShape): string {
    return s.source.kind === "run" ? s.source.model : REFERENCE_NAME;
  }

  /** The reference first, then each model's shape, as the legend and the table list them. */
  function legendOrder(radar: api.OverviewRadar): api.OverviewShape[] {
    return [
      ...radar.shapes.filter((s) => s.source.kind === "reference"),
      ...radar.shapes.filter((s) => s.source.kind === "run"),
    ];
  }

  /** The names of the runs going at the last look, so an ended one is noticed. */
  let goingBefore: string[] = [];
  $effect(() => {
    const going = runs.map((r) => r.name);
    // A run that ended has stored what it found: show it.
    if (anyEnded(goingBefore, going)) untrack(() => load(revealed));
    goingBefore = going;
  });

  onMount(() => {
    load(false);
    const stop = api.onRetractionWatch(() => load(revealed));
    return () => {
      stop.then((f) => f()).catch((e) => api.logFailure("retraction-watch listener", api.toCommandError(e)));
    };
  });
</script>

{#snippet undrawn(lines: string[])}
  {#if lines.length > 0}
    <ul class="notes">
      {#each lines as line (line)}
        <li>{line}</li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#snippet swatch(s: api.OverviewShape)}
  <span
    class="swatch"
    class:reference={s.source.kind === "reference"}
    style:color={s.source.kind === "run" ? colourOf(s.source.model) : undefined}
    aria-hidden="true"
  ></span>
{/snippet}

<section class="overview" aria-label="Overview" aria-busy={working}>
  {#each runs as run (run.name)}
    <RunStatus clock={run.clock} heading={run.name} note={run.note} />
  {/each}
  {#if failed}
    <p class="notice">
      The Overview could not be loaded.
      <button type="button" disabled={working} onclick={() => load(false)}>Try again</button>
    </p>
  {/if}
  {#if view}
    {@const withheld = withheldLine(view)}
    {#if withheld}
      <p class="notice">{withheld}</p>
    {/if}
    <p class="retraction" role="status">
      <strong>Retraction:</strong>
      {checking ? "Checking the retraction sources…" : retractionLine(view.retraction)}
    </p>
    {#if view.hidden.length > 0}
      <div class="notice">
        <ul class="legend">
          {#each view.hidden as model (model)}
            <li>
              <span class="swatch" style:color={colourOf(model)} aria-hidden="true"></span>
              {model} <em>hidden while you appraise</em>
            </li>
          {/each}
        </ul>
        <button type="button" disabled={working} onclick={() => load(true)}>Show the machine's verdicts</button>
      </div>
    {/if}
    {#each view.radars as radar, r (r)}
      {@const shapes = legendOrder(radar)}
      <article class="radar-block">
        <h3>{radarTitle(radar)}</h3>
        <ul class="legend">
          {#each shapes as s, k (k)}
            <li>
              {@render swatch(s)}
              {shapeName(s)}
              {#if s.source.kind === "run" && s.source.earlier_rules}<em>earlier rules</em>{/if}
              {#if s.source.kind === "run" && !s.source.complete}<em>incomplete</em>{/if}
            </li>
          {/each}
        </ul>
        <div class="figure">
          <div class="drawing">
            <Radar {radar} {colourOf} onaxis={(key) => open(radar, key)} />
          </div>
          <div class="values">
            <table>
              <thead>
                <tr>
                  <th scope="col">Axis</th>
                  {#each shapes as s, k (k)}
                    <th scope="col">{@render swatch(s)} {shapeName(s)}</th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each radar.axes as axis, i (axis.key)}
                  <tr>
                    <th scope="row">
                      {#if opensTab(axis.key)}
                        <button type="button" class="row" onclick={() => open(radar, axis.key)}>{axisLabel(axis.key)}</button>
                      {:else}
                        {axisLabel(axis.key)}
                      {/if}
                    </th>
                    {#each shapes as s, k (k)}
                      {@const entry = axis.key === TRANSPARENCY_KEY ? transparencyEntry(view, s) : null}
                      <td>
                        {#if entry}
                          <button type="button" class="cell" onclick={() => onopen("transparency", entry.run.id)}
                            >{transparencyCell(view, s)}</button
                          >
                        {:else if axis.key === TRANSPARENCY_KEY}
                          {transparencyCell(view, s)}
                        {:else}
                          {valueLabel(axis, s.values[i])}
                        {/if}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
        {@render undrawn(undrawnTransparency(view, radar))}
      </article>
    {/each}
    {#if view.radars.length === 0}
      {@render undrawn(undrawnTransparency(view, null))}
    {/if}
    {#if view.notes.length > 0}
      <ul class="notes">
        {#each view.notes as note, k (k)}
          <li>{noteLine(note)}</li>
        {/each}
      </ul>
    {/if}
    {#if nothingToShow(view)}
      <p class="muted">No assessment of this paper yet. Run one in the Evidence, PRISMA or Transparency tab.</p>
    {/if}
  {/if}
</section>

<style>
  .overview {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0.75rem 1rem;
    font-family: var(--sans);
  }
  .notice {
    padding: 0.5rem 0.75rem;
    background: var(--warn-bg);
    border-radius: 4px;
  }
  .retraction {
    margin: 0 0 1rem;
  }
  .radar-block {
    margin-bottom: 2rem;
  }
  h3 {
    margin: 0 0 0.5rem;
    font-family: var(--serif);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1rem;
    margin: 0 0 0.5rem;
    padding: 0;
    list-style: none;
    font-size: 0.85rem;
  }
  .legend em {
    opacity: 0.75;
  }
  .swatch {
    display: inline-block;
    width: 1.1em;
    height: 0;
    margin-right: 0.3em;
    vertical-align: middle;
    border-top: 3px solid currentColor;
  }
  .swatch.reference {
    border-top-width: 4px;
  }
  /* Side by side when the pane is wide; on a phone the table follows the radar. */
  .figure {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 1rem;
  }
  .drawing {
    flex: 1 1 22rem;
    max-width: 36rem;
  }
  .values {
    flex: 1 1 16rem;
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th,
  td {
    padding: 0.25rem 0.5rem;
    border-bottom: 1px solid var(--rule);
    text-align: left;
    vertical-align: top;
  }
  thead th {
    font-weight: 600;
  }
  .row,
  .cell {
    padding: 0;
    border: none;
    text-align: left;
    color: var(--accent);
  }
  .row {
    font-weight: 600;
  }
  .cell {
    font: inherit;
  }
  .notes {
    padding-left: 1.2rem;
  }
</style>
