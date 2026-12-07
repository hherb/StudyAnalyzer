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
   * records.
   * `paperId`: the paper.
   * `onopen(tab, runId)`: an axis or a table row was clicked; opens the radar's
   *   tab, on `runId` when one model's run is the radar's only run shape.
   * `onerror`: called with every failure to show, already logged.
   */
  import { onMount } from "svelte";
  import * as api from "../lib/api";
  import {
    MODEL_PALETTE,
    axisLabel,
    modelColours,
    noteLine,
    radarTitle,
    runToOpen,
    valueLabel,
    withheldLine,
  } from "../lib/overview";
  import Radar from "./Radar.svelte";

  let {
    paperId,
    onopen,
    onerror,
  }: {
    paperId: string;
    onopen: (tab: "evidence" | "prisma", runId: number | null) => void;
    onerror: (err: api.CommandError) => void;
  } = $props();

  /** The view; null until the first load succeeds. */
  let view = $state<api.OverviewView | null>(null);
  /** Whether a load is running, so *Show the machine's verdicts* waits. */
  let working = $state(false);
  /** Whether the last load failed (already reported), so the tab offers to try again. */
  let failed = $state(false);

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

  /** Loads the view; `reveal` first shows a blind reviewer the machine's verdicts. A failure is logged and reported. */
  async function load(reveal: boolean) {
    working = true;
    failed = false;
    try {
      view = await api.overview(paperId, reveal);
    } catch (e) {
      failed = true;
      const err = api.toCommandError(e);
      api.logFailure("overview", err);
      onerror(err);
    } finally {
      working = false;
    }
  }

  /** Opens the tab holding `radar`'s runs, on its only run when it has one. */
  function open(radar: api.OverviewRadar) {
    onopen(radar.tab.kind, runToOpen(radar));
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

  /** Whether there is nothing to show: no radar, note, hidden run or withheld run. */
  let empty = $derived(
    view !== null && view.radars.length === 0 && view.notes.length === 0 && view.hidden.length === 0 && !view.withheld,
  );

  onMount(() => {
    load(false);
  });
</script>

{#snippet swatch(s: api.OverviewShape)}
  <span
    class="swatch"
    class:reference={s.source.kind === "reference"}
    style:color={s.source.kind === "run" ? colourOf(s.source.model) : undefined}
    aria-hidden="true"
  ></span>
{/snippet}

<section class="overview" aria-label="Overview" aria-busy={working}>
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
            <Radar {radar} {colourOf} onaxis={() => open(radar)} />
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
                      <button type="button" class="row" onclick={() => open(radar)}>{axisLabel(axis.key)}</button>
                    </th>
                    {#each shapes as s, k (k)}
                      <td>{valueLabel(axis, s.values[i])}</td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      </article>
    {/each}
    {#if view.notes.length > 0}
      <ul class="notes">
        {#each view.notes as note, k (k)}
          <li>{noteLine(note)}</li>
        {/each}
      </ul>
    {/if}
    {#if empty}
      <p class="muted">No assessment of this paper yet. Run one in the Evidence or PRISMA tab.</p>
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
  .row {
    padding: 0;
    border: none;
    text-align: left;
    font-weight: 600;
    color: var(--accent);
  }
  .notes {
    padding-left: 1.2rem;
  }
</style>
