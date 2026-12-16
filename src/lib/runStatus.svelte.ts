// A running run's status (design 2026-12-08, run progress): how many steps it
// has done (and failed) of those planned, when it started, and about how long
// is left. The timing is the frontend's: each tab controller keeps a
// `RunClock`, and `RunStatus.svelte` draws it with the words made here.
import type { AppraisalEvent, EvidenceEvent, PrismaEvent, TransparencyEvent } from "./api";
import { MACHINE, PROGRESS_UNREAD } from "./appraisal";
import { runningNote as evidenceNote } from "./evidence";
import { runningNote as prismaNote } from "./prisma";
import { runningNote as transparencyNote } from "./transparency";

/**
 * A run's steps done, of `total` planned; a null total is not known yet.
 * `failed` steps are settled, as the done ones, but not counted among them
 * (#192); left out for PRISMA and transparency, where no failed part is ever
 * counted: its failure ends the call, and a PRISMA part the store adds already
 * failed (items left out twice) is not begun in that call (#202).
 */
export type RunCount = { done: number; failed?: number; total: number | null };

/** The steps of `count` settled: done or failed. */
function settled(count: RunCount): number {
  return count.done + (count.failed ?? 0);
}

/** How often a status bar's times move, in milliseconds. */
export const TICK_MS = 1000;

/** One minute in milliseconds. */
const MINUTE_MS = 60_000;

/** How many times the average step the running one may take before it reads *taking longer than expected* (#202). */
const OVERRUN_STEPS = 5;

/**
 * The least time the running step may take before it reads *taking longer
 * than expected* by `OVERRUN_STEPS` (#204, #206): a normal step takes 1 to 3
 * minutes, so after a few short ones it is not flagged while healthy.
 */
const MIN_OVERRUN_MS = 3 * MINUTE_MS;

/**
 * A step settled sooner than this asked no model (an RoB 2 escalation not
 * needed), so it says nothing of how long the others take and is left out of
 * the average (#206). Measured between the events that move the count: steps
 * settled together in one event are timed, or left out, together.
 */
const MIN_TIMED_STEP_MS = 1000;

/**
 * How long a run with no estimate may send no event before it reads *taking
 * longer than expected* (#202): the 600 s bmlib waits for one answer, so one
 * slow answer is not flagged early. A step that asks for several answers sends
 * no event between them, so it can pass this while healthy.
 */
const SILENCE_MS = 10 * MINUTE_MS;

/** About how long run `count` has left, in milliseconds: the time per step times the steps left; null without a count, a total or a time per step. */
export function remainingMs(count: RunCount | null, perStepMs: number | null): number | null {
  if (count === null || count.total === null || perStepMs === null) return null;
  return perStepMs * Math.max(0, count.total - settled(count));
}

/**
 * The count in words: "5 of 17 steps", or "Step 2" (the step begun) while
 * the total is not known, either with ", 1 failed" once a step failed; null
 * without a count.
 */
export function countLine(count: RunCount | null): string | null {
  if (count === null) return null;
  const failed = count.failed ? `, ${count.failed} failed` : "";
  if (count.total === null) return `Step ${settled(count) + 1}${failed}`;
  return `${count.done} of ${count.total} steps${failed}`;
}

/** The bar's value (the steps settled) and max, never past full; null (an indeterminate bar) without a count or a total. */
export function fraction(count: RunCount | null): { value: number; max: number } | null {
  if (count === null || count.total === null) return null;
  return { value: Math.min(settled(count), count.total), max: count.total };
}

/** Clock time `ms` as local `HH:MM`. */
function clockTime(ms: number): string {
  const d = new Date(ms);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** A duration in whole minutes ("7 min"), or "under a minute" below one. */
function minutes(ms: number): string {
  return ms < MINUTE_MS ? "under a minute" : `${Math.round(ms / MINUTE_MS)} min`;
}

/**
 * The status bar's times: "Started 14:02 · 7 min so far", and once an
 * estimate is known " · about 16 min left" (below a minute, "under a minute
 * left", with no *about*), or " · taking longer than expected" while
 * `overrunning` (`RunClock.overrunning`).
 */
export function timeLine(startedAt: number, now: number, remaining: number | null, overrunning = false): string {
  const so = `Started ${clockTime(startedAt)} · ${minutes(now - startedAt)} so far`;
  if (overrunning) return `${so} · taking longer than expected`;
  if (remaining === null) return so;
  return remaining < MINUTE_MS ? `${so} · under a minute left` : `${so} · about ${minutes(remaining)} left`;
}

/** The count an evidence weight event carries: a step begun's; none for any other. */
export function evidenceCount(e: EvidenceEvent): RunCount | null {
  return e.kind === "step" ? { done: e.done, failed: e.failed, total: e.total } : null;
}

/** The count a PRISMA event carries: a part begun counts the parts before it; none for any other. */
export function prismaCount(e: PrismaEvent): RunCount | null {
  return e.kind === "part" ? { done: e.index - 1, total: e.of } : null;
}

/** The count of a transparency run: the steps before the one begun, of those known now (re-checks add some). */
export function transparencyCount(e: TransparencyEvent): RunCount | null {
  return e.kind === "step" ? { done: e.index - 1, total: e.of } : null;
}

/** The count of the blinded appraisal's paired run; none (the last one stays) when it could not be read. */
export function appraisalCount(e: AppraisalEvent): RunCount | null {
  return e.kind === "progress" ? { done: e.done, failed: e.failed, total: e.total } : null;
}

/** What the blinded appraisal's bar says under its counts: `PROGRESS_UNREAD` when they could not be read (#202), else nothing, so no step is named before the reveal. */
export function appraisalNote(e: AppraisalEvent): string | null {
  return e.kind === "unread" ? PROGRESS_UNREAD : null;
}

/**
 * One run's clock, kept by its tab controller so it survives a tab switch:
 * when this call started, the latest count, and the time its steps took.
 * `begin` when the run starts, `see` each event's count, `end` when it ends,
 * whatever the end.
 */
export class RunClock {
  /** When the running call started (ms since the epoch); null while none runs. */
  startedAt = $state<number | null>(null);
  /** The latest count; null before one arrives. */
  count = $state<RunCount | null>(null);
  /**
   * How many steps of this call are timed. Timed from the call's first
   * count, so neither steps of an earlier call nor work before the first step
   * (PRISMA's suitability check, which may condense the paper) is step time
   * (#204); a step settled in under `MIN_TIMED_STEP_MS` is left out (#206).
   */
  private timedSteps = 0;
  /** The time the `timedSteps` took together, in milliseconds. */
  private timedMs = 0;
  /**
   * When the count's settled steps last moved; null before a count. The
   * running step is timed from it, and the estimate holds still until it moves.
   */
  private movedAt: number | null = null;
  /** When the run was last heard of: its start, then each event, with a count or not; null while none runs. */
  private heardAt: number | null = null;

  /** A run starts at `now`: the clock starts afresh. */
  begin(now: number): void {
    this.startedAt = now;
    this.count = null;
    this.timedSteps = 0;
    this.timedMs = 0;
    this.movedAt = null;
    this.heardAt = now;
  }

  /**
   * An event arrived at `now` with `count`; one with none (null) keeps the
   * last count. When the settled steps have moved, the time since they last
   * moved is added as those steps' time, unless it is under
   * `MIN_TIMED_STEP_MS` (#206) or the count went down; either way the running
   * step is timed from `now`.
   */
  see(count: RunCount | null, now: number): void {
    this.heardAt = now;
    if (count === null) return;
    if (this.movedAt === null || this.count === null) {
      this.movedAt = now;
    } else if (settled(count) !== settled(this.count)) {
      const steps = settled(count) - settled(this.count);
      const took = now - this.movedAt;
      if (steps > 0 && took >= MIN_TIMED_STEP_MS) {
        this.timedSteps += steps;
        this.timedMs += took;
      }
      this.movedAt = now;
    }
    this.count = count;
  }

  /** The run ended: the clock is cleared. */
  end(): void {
    this.startedAt = null;
    this.count = null;
    this.timedSteps = 0;
    this.timedMs = 0;
    this.movedAt = null;
    this.heardAt = null;
  }

  /** The average time of the steps timed in this call; null before one, and while the total is not known. */
  private perStep(): number | null {
    if (this.timedSteps === 0 || this.count === null || this.count.total === null) return null;
    return this.timedMs / this.timedSteps;
  }

  /** About how long is left (`remainingMs`); null while it cannot be known or nothing runs. */
  remaining(): number | null {
    return remainingMs(this.count, this.perStep());
  }

  /**
   * Whether the run at `now` takes longer than expected, as one stuck in
   * retries does (#192, #202): the running step has taken more than the
   * larger of `OVERRUN_STEPS` times the average step and `MIN_OVERRUN_MS`
   * (#204, #206) or, while there is no estimate, no event has come for
   * `SILENCE_MS`. False while nothing runs.
   */
  overrunning(now: number): boolean {
    if (this.startedAt === null || this.heardAt === null) return false;
    const perStep = this.perStep();
    if (perStep === null || this.movedAt === null) return now - this.heardAt > SILENCE_MS;
    return now - this.movedAt > Math.max(OVERRUN_STEPS * perStep, MIN_OVERRUN_MS);
  }
}

/** The names the Overview heads each run's bar with. */
export const RUN_NAMES = { evidence: "Evidence weight", prisma: "PRISMA 2020", transparency: "Transparency" };

/** What the Overview needs of a tab's run state (a `RunTab`). */
export type Going<E> = { running: boolean; stopping: boolean; progress: E | null; clock: RunClock };

/** A run going, as the Overview draws it: its name, its clock, and its tab's note (for the blinded appraisal, only that its counts could not be read). */
export type OverviewRun = { name: string; clock: RunClock; note: string | null };

/**
 * The runs going that feed the Overview, in its order: the evidence weight,
 * the appraisal's paired run (headed `MACHINE`, the words the appraisal's
 * machine line opens with, and with no note but that its counts could not be
 * read, so no step is named before the reveal), then PRISMA, then
 * transparency.
 */
export function overviewRuns(
  evidence: Going<EvidenceEvent>,
  appraisal: { running: boolean; clock: RunClock; runNote: string | null },
  prisma: Going<PrismaEvent>,
  transparency: Going<TransparencyEvent>,
): OverviewRun[] {
  const runs: OverviewRun[] = [];
  if (evidence.running)
    runs.push({
      name: RUN_NAMES.evidence,
      clock: evidence.clock,
      note: evidenceNote(evidence.progress, evidence.stopping),
    });
  if (appraisal.running) runs.push({ name: MACHINE, clock: appraisal.clock, note: appraisal.runNote });
  if (prisma.running)
    runs.push({ name: RUN_NAMES.prisma, clock: prisma.clock, note: prismaNote(prisma.progress, prisma.stopping) });
  if (transparency.running)
    runs.push({
      name: RUN_NAMES.transparency,
      clock: transparency.clock,
      note: transparencyNote(transparency.progress, transparency.stopping),
    });
  return runs;
}

/** Whether a run named in `before` is gone from `now`: it ended, so the Overview loads again. */
export function anyEnded(before: readonly string[], now: readonly string[]): boolean {
  return before.some((name) => !now.includes(name));
}
