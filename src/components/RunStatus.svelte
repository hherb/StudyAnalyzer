<script lang="ts">
  /**
   * A running run's status bar (design 2026-12-08, run progress): a bar with
   * its steps settled (done or failed) of those planned (indeterminate until
   * a total is known), the tab's own note on what it does now, then when it
   * started, how long it has run and, once a step has finished in this call
   * and the total is known, about how long is left; instead of that, that the
   * run takes longer than expected (`RunClock.overrunning`, estimate or not).
   * Draws nothing while the clock is not running.
   * `clock`: the run's clock, kept by its tab controller.
   * `heading`: the run's name, on the Overview; left out in its own tab.
   * `note`: the tab's running note (`runningNote`); for the blinded
   *   appraisal, whose bar shows counts and times only, just that its counts
   *   could not be read (`appraisalNote`).
   * `stopping`: whether the stop was pressed, so *Stop* waits.
   * `onstop`: *Stop*; left out where a run is not stopped (the Overview).
   */
  import { RunClock, TICK_MS, countLine, fraction, timeLine } from "../lib/runStatus.svelte";

  let {
    clock,
    heading,
    note = null,
    stopping = false,
    onstop,
  }: {
    clock: RunClock;
    heading?: string;
    note?: string | null;
    stopping?: boolean;
    onstop?: () => void;
  } = $props();

  /** The time the times are told at, moved every `TICK_MS`. */
  let now = $state(Date.now());
  $effect(() => {
    const tick = setInterval(() => (now = Date.now()), TICK_MS);
    return () => clearInterval(tick);
  });

  let bar = $derived(fraction(clock.count));
  let count = $derived(countLine(clock.count));
</script>

{#if clock.startedAt !== null}
  <div class="run-status" role="status" aria-live="polite">
    {#if heading}<p class="heading">{heading}</p>{/if}
    <div class="bar">
      {#if bar}
        <progress max={bar.max} value={bar.value} aria-label={heading ?? "Progress"}></progress>
      {:else}
        <!-- no value: an indeterminate bar -->
        <progress aria-label={heading ?? "Progress"}></progress>
      {/if}
      {#if count}<span>{count}</span>{/if}
    </div>
    {#if note}<p>{note}</p>{/if}
    <div class="times">
      <span>{timeLine(clock.startedAt, now, clock.remaining(), clock.overrunning(now))}</span>
      {#if onstop}<button onclick={onstop} disabled={stopping}>Stop</button>{/if}
    </div>
  </div>
{/if}

<style>
  .run-status {
    font-family: var(--sans);
    font-size: 0.9rem;
    margin-bottom: 0.75rem;
  }
  .run-status p {
    margin: 0.25rem 0;
  }
  .heading {
    font-variant: small-caps;
    color: var(--accent);
  }
  .bar,
  .times {
    display: flex;
    gap: 0.75rem;
    align-items: center;
  }
  progress {
    flex: 1;
    min-width: 8rem;
  }
  .times span {
    flex: 1;
  }
</style>
