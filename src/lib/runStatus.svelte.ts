// A running run's status (design 2026-12-08, run progress): how many steps it
// has done of those planned, when it started, and about how long is left. The
// timing is the frontend's: each tab controller keeps a `RunClock`, and
// `RunStatus.svelte` draws it with the words made here.
import type { AppraisalEvent, EvidenceEvent, PrismaEvent } from "./api";

/** A run's steps done, of `total` planned; a null total is not known yet. */
export type RunCount = { done: number; total: number | null };

/** How often a status bar's times move, in milliseconds. */
export const TICK_MS = 1000;

/** One minute in milliseconds. */
const MINUTE_MS = 60_000;

/**
 * About how long run `count` has left, in milliseconds: the time per step
 * finished in this call (`elapsedMs` over the steps done since `baseDone`, the
 * count this call started from) times the steps left. Null while that cannot
 * be known: no count, no total, or no step finished in this call yet.
 */
export function remainingMs(count: RunCount | null, baseDone: number | null, elapsedMs: number): number | null {
  if (count === null || count.total === null || baseDone === null) return null;
  const finished = count.done - baseDone;
  if (finished <= 0) return null;
  return (elapsedMs / finished) * Math.max(0, count.total - count.done);
}

/** The count in words: "5 of 17 steps", or "Step 2" (the step begun) while the total is not known; null without a count. */
export function countLine(count: RunCount | null): string | null {
  if (count === null) return null;
  return count.total === null ? `Step ${count.done + 1}` : `${count.done} of ${count.total} steps`;
}

/** The bar's value and max, never past full; null (an indeterminate bar) without a count or a total. */
export function fraction(count: RunCount | null): { value: number; max: number } | null {
  if (count === null || count.total === null) return null;
  return { value: Math.min(count.done, count.total), max: count.total };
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
 * left", with no *about*).
 */
export function timeLine(startedAt: number, now: number, remaining: number | null): string {
  const so = `Started ${clockTime(startedAt)} · ${minutes(now - startedAt)} so far`;
  if (remaining === null) return so;
  return remaining < MINUTE_MS ? `${so} · under a minute left` : `${so} · about ${minutes(remaining)} left`;
}

/** The count an evidence weight event carries: a step begun's; none for a condensation. */
export function evidenceCount(e: EvidenceEvent): RunCount | null {
  return e.kind === "step" ? { done: e.done, total: e.total } : null;
}

/** The count a PRISMA event carries: a part begun counts the parts before it; none for any other. */
export function prismaCount(e: PrismaEvent): RunCount | null {
  return e.kind === "part" ? { done: e.index - 1, total: e.of } : null;
}

/** The count of the blinded appraisal's paired run. */
export function appraisalCount(e: AppraisalEvent): RunCount {
  return { done: e.done, total: e.total };
}

/**
 * One run's clock, kept by its tab controller so it survives a tab switch:
 * when this call started and the latest count. `begin` when the run starts,
 * `see` each event's count, `end` when it ends, whatever the end.
 */
export class RunClock {
  /** When the running call started (ms since the epoch); null while none runs. */
  startedAt = $state<number | null>(null);
  /** The latest count; null before one arrives. */
  count = $state<RunCount | null>(null);
  /** The first count of this call, so only steps finished in it are timed; null before one. */
  private baseDone: number | null = null;

  /** A run starts at `now`: the clock starts afresh. */
  begin(now: number): void {
    this.startedAt = now;
    this.count = null;
    this.baseDone = null;
  }

  /** An event arrived with `count`; one with none (null) keeps the last count. */
  see(count: RunCount | null): void {
    if (count === null) return;
    if (this.baseDone === null) this.baseDone = count.done;
    this.count = count;
  }

  /** The run ended: the clock is cleared. */
  end(): void {
    this.startedAt = null;
    this.count = null;
    this.baseDone = null;
  }

  /** About how long is left at `now` (`remainingMs`); null while it cannot be known or nothing runs. */
  remaining(now: number): number | null {
    if (this.startedAt === null) return null;
    return remainingMs(this.count, this.baseDone, now - this.startedAt);
  }
}
