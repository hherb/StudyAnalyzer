import { render } from "svelte/server";
import { describe, expect, test } from "vitest";
import RunStatus from "../components/RunStatus.svelte";
import type { EvidenceEvent, PrismaEvent, TransparencyEvent } from "./api";
import { MACHINE, PROGRESS_UNREAD } from "./appraisal";
import { runningNote as evidenceNote } from "./evidence";
import { runningNote as prismaNote } from "./prisma";
import { runningNote as transparencyNote } from "./transparency";
import {
  RUN_NAMES,
  RunClock,
  anyEnded,
  appraisalCount,
  appraisalNote,
  overviewRuns,
  type Going,
  countLine,
  evidenceCount,
  fraction,
  prismaCount,
  remainingMs,
  timeLine,
  transparencyCount,
} from "./runStatus.svelte";

/** 14:02 today, local time. */
const START = new Date(2026, 11, 8, 14, 2).getTime();
/** `n` minutes in milliseconds. */
const min = (n: number) => n * 60_000;

describe("the estimate", () => {
  test("says nothing without a count, a total, or a time per step", () => {
    expect(remainingMs(null, min(1))).toBeNull();
    expect(remainingMs({ done: 1, total: null }, min(1))).toBeNull();
    expect(remainingMs({ done: 7, total: 17 }, null)).toBeNull();
  });

  test("is the time per step times the steps left, never below zero", () => {
    expect(remainingMs({ done: 3, total: 10 }, min(1))).toBe(min(7));
    // A total that grew: the same pace over more steps left.
    expect(remainingMs({ done: 3, total: 20 }, min(1))).toBe(min(17));
    expect(remainingMs({ done: 10, total: 10 }, min(1))).toBe(0);
    expect(remainingMs({ done: 11, total: 10 }, min(1))).toBe(0);
  });

  test("counts a failed step as settled: it is not among the steps left (#192)", () => {
    expect(remainingMs({ done: 2, failed: 1, total: 10 }, min(1))).toBe(min(7));
  });
});

describe("the words", () => {
  test("the count: steps done of planned, the step begun before the plan is known, nothing without one", () => {
    expect(countLine({ done: 5, total: 17 })).toBe("5 of 17 steps");
    expect(countLine({ done: 1, total: null })).toBe("Step 2");
    expect(countLine(null)).toBeNull();
  });

  test("the count names failed steps apart, and the step begun follows them (#192)", () => {
    expect(countLine({ done: 5, failed: 0, total: 17 })).toBe("5 of 17 steps");
    expect(countLine({ done: 5, failed: 1, total: 17 })).toBe("5 of 17 steps, 1 failed");
    expect(countLine({ done: 1, failed: 0, total: null })).toBe("Step 2");
    // Latent today (#202): a failed step before the total is known is still named.
    expect(countLine({ done: 1, failed: 1, total: null })).toBe("Step 3, 1 failed");
  });

  test("the bar: done of planned, never past full; indeterminate without a total", () => {
    expect(fraction({ done: 5, total: 17 })).toEqual({ value: 5, max: 17 });
    expect(fraction({ done: 18, total: 17 })).toEqual({ value: 17, max: 17 });
    expect(fraction({ done: 1, total: null })).toBeNull();
    expect(fraction(null)).toBeNull();
    // A failed step is settled: it fills the bar as a done one does (#192).
    expect(fraction({ done: 16, failed: 1, total: 17 })).toEqual({ value: 17, max: 17 });
  });

  test("the times: the start's clock time, the time so far, about how long is left", () => {
    expect(timeLine(START, START + 30_000, null)).toBe("Started 14:02 · under a minute so far");
    expect(timeLine(START, START + min(7), min(16))).toBe("Started 14:02 · 7 min so far · about 16 min left");
    expect(timeLine(START, START + min(7), 20_000)).toBe("Started 14:02 · 7 min so far · under a minute left");
    expect(timeLine(new Date(2026, 11, 8, 9, 5).getTime(), START, null)).toBe("Started 09:05 · 297 min so far");
    expect(timeLine(START, START + min(7), min(1), true)).toBe("Started 14:02 · 7 min so far · taking longer than expected");
  });
});

describe("the counts of each run's events", () => {
  test("an evidence step carries its counts; a condensation none", () => {
    expect(evidenceCount({ kind: "step", label: "Study design", done: 0, failed: 0, total: null })).toEqual({
      done: 0,
      failed: 0,
      total: null,
    });
    expect(evidenceCount({ kind: "step", label: "x", done: 5, failed: 1, total: 17 })).toEqual({
      done: 5,
      failed: 1,
      total: 17,
    });
    expect(evidenceCount({ kind: "condensing", batch: 1, batches: 2, level: 0 })).toBeNull();
    expect(evidenceCount({ kind: "condensed" })).toBeNull();
    expect(evidenceCount({ kind: "other", stage: "s", message: "m" })).toBeNull();
  });

  test("a PRISMA part begun counts the parts before it; other events none", () => {
    expect(prismaCount({ kind: "part", index: 3, of: 9, label: "Methods 5–13c" })).toEqual({ done: 2, total: 9 });
    expect(prismaCount({ kind: "rechecking", item: "7" })).toBeNull();
    expect(prismaCount({ kind: "condensed" })).toBeNull();
  });

  test("the appraisal's progress is its counts", () => {
    expect(appraisalCount({ kind: "progress", done: 4, failed: 1, total: 13 })).toEqual({ done: 4, failed: 1, total: 13 });
  });

  test("an appraisal's unread count keeps the last one and is said in fixed words (#202)", () => {
    expect(appraisalCount({ kind: "unread" })).toBeNull();
    expect(appraisalNote({ kind: "unread" })).toBe(PROGRESS_UNREAD);
    expect(appraisalNote({ kind: "progress", done: 4, failed: 1, total: 13 })).toBeNull();
  });
});

describe("the run's clock", () => {
  test("a Continue: no estimate until a step finishes in this call, then only this call's steps count", () => {
    const clock = new RunClock();
    clock.begin(START);
    expect([clock.startedAt, clock.count]).toEqual([START, null]);
    clock.see({ done: 7, total: 17 }, START);
    expect(clock.remaining()).toBeNull();
    clock.see({ done: 8, total: 17 }, START + min(1));
    expect(clock.remaining()).toBe(min(9));
  });

  test("an event with no count keeps the last one; the end clears it, and the next run starts afresh", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 2, total: 9 }, START);
    clock.see(null, START + min(1));
    expect(clock.count).toEqual({ done: 2, total: 9 });
    clock.end();
    expect([clock.startedAt, clock.count, clock.remaining()]).toEqual([null, null, null]);
    clock.begin(START);
    clock.see({ done: 5, total: 9 }, START);
    clock.see({ done: 6, total: 9 }, START + min(2));
    expect(clock.remaining()).toBe(min(6));
  });

  test("the estimate holds still while a step runs: timed to when the count last moved", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: 16 }, START);
    clock.see({ done: 1, total: 16 }, START + min(1));
    expect(clock.remaining()).toBe(min(15));
    // A count that did not move (the same step's events) leaves the timing as it was.
    clock.see({ done: 1, total: 16 }, START + min(3));
    expect(clock.remaining()).toBe(min(15));
    clock.see({ done: 2, total: 16 }, START + min(4));
    expect(clock.remaining()).toBe(min(28));
  });

  test("a failed step moves the count as a done one does (#192)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, failed: 0, total: 10 }, START);
    clock.see({ done: 0, failed: 1, total: 10 }, START + min(2));
    expect(clock.remaining()).toBe(min(18));
  });

  test("a step past five times the average step is overrunning, however much is left (#202)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: 17 }, START);
    clock.see({ done: 2, total: 17 }, START + min(2));
    // 1 min a step, so 5 min from START + 2 min; the whole estimate is 15 min.
    expect(clock.remaining()).toBe(min(15));
    expect(clock.overrunning(START + min(7))).toBe(false);
    expect(clock.overrunning(START + min(7) + 1)).toBe(true);
    // A condensation's events do not hold it back: the step is still the same.
    clock.see(null, START + min(7));
    expect(clock.overrunning(START + min(7) + 1)).toBe(true);
    // The next step resets it, a failed one too.
    clock.see({ done: 2, failed: 1, total: 17 }, START + min(8));
    expect(clock.overrunning(START + min(8) + 1)).toBe(false);
    clock.end();
    expect(clock.overrunning(START + min(60))).toBe(false);
  });

  test("without an estimate, ten minutes with no event of any kind is overrunning (#202)", () => {
    const clock = new RunClock();
    clock.begin(START);
    // No event yet, as a PICO run that condenses nothing.
    expect(clock.overrunning(START + min(10))).toBe(false);
    expect(clock.overrunning(START + min(10) + 1)).toBe(true);
    // Any event is a sign of life, one with no count too.
    clock.see(null, START + min(9));
    expect(clock.overrunning(START + min(19))).toBe(false);
    expect(clock.overrunning(START + min(19) + 1)).toBe(true);
    // A step done while the total is unknown gives no estimate.
    clock.see({ done: 0, total: null }, START + min(11));
    clock.see({ done: 1, total: null }, START + min(12));
    expect(clock.overrunning(START + min(22))).toBe(false);
    expect(clock.overrunning(START + min(22) + 1)).toBe(true);
    // The next run starts afresh.
    clock.end();
    clock.begin(START + min(60));
    expect(clock.overrunning(START + min(70))).toBe(false);
  });

  test("a Continue whose first step hangs is flagged by silence, then timed by this call's steps only (#202)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 7, total: 17 }, START);
    clock.see(null, START + min(9));
    expect(clock.overrunning(START + min(19))).toBe(false);
    expect(clock.overrunning(START + min(19) + 1)).toBe(true);
    // One step of this call took 20 min, so 5 x 20 min from there, not 5 x 20 min over all 8.
    clock.see({ done: 8, total: 17 }, START + min(20));
    expect(clock.overrunning(START + min(120))).toBe(false);
    expect(clock.overrunning(START + min(120) + 1)).toBe(true);
  });

  test("a step that settles at once is not timed: no estimate from it, and the next is flagged by silence (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 3, total: 10 }, START);
    // An escalation not needed: settled 50 ms later.
    clock.see({ done: 4, total: 10 }, START + 50);
    expect(clock.remaining()).toBeNull();
    expect(clock.overrunning(START + 50 + min(10))).toBe(false);
    expect(clock.overrunning(START + 50 + min(10) + 1)).toBe(true);
  });

  test("a step that settles at once among timed ones leaves their average as it was (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 3, total: 10 }, START);
    clock.see({ done: 4, total: 10 }, START + min(2));
    clock.see({ done: 5, total: 10 }, START + min(2) + 50);
    // 2 min a step, 5 left; overrunning 5 x 2 min after the last one settled.
    expect(clock.remaining()).toBe(min(10));
    expect(clock.overrunning(START + 50 + min(12))).toBe(false);
    expect(clock.overrunning(START + 50 + min(12) + 1)).toBe(true);
    clock.see({ done: 6, total: 10 }, START + 50 + min(6));
    // 2 and 4 min: 3 min a step, 4 left.
    expect(clock.remaining()).toBe(min(12));
  });

  test("a step of a second is timed, one just below is not (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: 4 }, START);
    clock.see({ done: 1, total: 4 }, START + 999);
    expect(clock.remaining()).toBeNull();
    clock.see({ done: 2, total: 4 }, START + 1999);
    expect(clock.remaining()).toBe(2000);
  });

  test("steps settled in one event are timed by the event's time, not each step's (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: 12 }, START);
    // Three at once: under a second together, so not timed.
    clock.see({ done: 3, total: 12 }, START + 500);
    expect(clock.remaining()).toBeNull();
    // Two in 1.5 s are timed, though each took under a second: 750 ms a step, 7 left.
    clock.see({ done: 5, total: 12 }, START + 2000);
    expect(clock.remaining()).toBe(5250);
  });

  test("a settled count that goes down is not timed; the running step is timed from there (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 3, total: 10 }, START);
    clock.see({ done: 5, total: 10 }, START + min(2));
    expect(clock.remaining()).toBe(min(5));
    clock.see({ done: 4, total: 10 }, START + min(4));
    // Still 1 min a step, 6 left; overrunning 5 min from there.
    expect(clock.remaining()).toBe(min(6));
    expect(clock.overrunning(START + min(9))).toBe(false);
    expect(clock.overrunning(START + min(9) + 1)).toBe(true);
    clock.see({ done: 5, total: 10 }, START + min(5));
    expect(clock.remaining()).toBe(min(5));
  });

  test("steps timed while the total is unknown count once it is known (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: null }, START);
    clock.see({ done: 1, total: null }, START + min(1));
    expect(clock.remaining()).toBeNull();
    clock.see({ done: 1, total: 17 }, START + min(1) + 5);
    expect(clock.remaining()).toBe(min(16));
    // By the estimate now (5 x 1 min from when the step settled), not by silence (10 min).
    expect(clock.overrunning(START + min(6))).toBe(false);
    expect(clock.overrunning(START + min(6) + 1)).toBe(true);
  });

  test("a run begun on a clock that timed another does not inherit its average (#206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 0, total: 10 }, START);
    clock.see({ done: 1, total: 10 }, START + min(4));
    expect(clock.remaining()).toBe(min(36));
    // Begun again with no end between: `begin` alone starts afresh.
    clock.begin(START + min(60));
    clock.see({ done: 1, total: 10 }, START + min(60));
    expect(clock.remaining()).toBeNull();
    // Flagged by silence, not by 5 x the first run's 4 min.
    expect(clock.overrunning(START + min(70))).toBe(false);
    expect(clock.overrunning(START + min(70) + 1)).toBe(true);
    clock.see({ done: 2, total: 10 }, START + min(61));
    expect(clock.remaining()).toBe(min(8));
  });

  test("short steps do not make the next read as overrunning before three minutes (#204, #206)", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 3, total: 10 }, START);
    // A fast model: 10 s, so 5 x 10 s would flag a normal step.
    clock.see({ done: 4, total: 10 }, START + 10_000);
    expect(clock.overrunning(START + 10_000 + min(3))).toBe(false);
    expect(clock.overrunning(START + 10_000 + min(3) + 1)).toBe(true);
  });

  test("steps are timed from the call's first count, not from work before it (#204)", () => {
    const clock = new RunClock();
    clock.begin(START);
    // PRISMA's suitability check takes 10 min before part 1 begins; part 1 takes 2 min.
    clock.see(null, START + min(4)); // a condensation during the suitability check: an event with no count
    clock.see({ done: 0, total: 5 }, START + min(10));
    clock.see({ done: 1, total: 5 }, START + min(12));
    expect(clock.remaining()).toBe(min(8));
    expect(clock.overrunning(START + min(22))).toBe(false);
    expect(clock.overrunning(START + min(22) + 1)).toBe(true);
  });

  test("the bar says a silent run takes longer than expected, with no estimate (#202)", () => {
    const clock = new RunClock();
    clock.begin(Date.now() - min(11));
    expect(render(RunStatus, { props: { clock } }).body).toContain("taking longer than expected");
  });
});

describe("a transparency run's count", () => {
  test("is the steps before the one begun, of those known; other events carry none", () => {
    expect(transparencyCount({ kind: "step", index: 2, of: 5, label: "Re-check: Funding" })).toEqual({
      done: 1,
      total: 5,
    });
    expect(transparencyCount({ kind: "condensed" })).toBeNull();
  });
});

describe("the Overview's runs", () => {
  /** A tab's run state: `running`, its latest event and a clock. */
  const going = <E>(running: boolean, progress: E | null = null): Going<E> => ({
    running,
    stopping: false,
    progress,
    clock: new RunClock(),
  });
  /** No appraisal's paired run goes. */
  const noAppraisal = { ...going(false), runNote: null };

  test("none running, none shown", () => {
    expect(overviewRuns(going(false), noAppraisal, going(false), going(false))).toEqual([]);
  });

  test("two at once, each under its own name with its tab's note", () => {
    const step: EvidenceEvent = { kind: "step", label: "Study design", done: 0, failed: 0, total: null };
    const part: PrismaEvent = { kind: "part", index: 3, of: 9, label: "Methods 5–13c" };
    const runs = overviewRuns(going(true, step), noAppraisal, going(true, part), going(false));
    expect(runs.map((r) => [r.name, r.note])).toEqual([
      [RUN_NAMES.evidence, evidenceNote(step, false)],
      [RUN_NAMES.prisma, prismaNote(part, false)],
    ]);
  });

  test("a transparency run comes last, with its tab's note", () => {
    const t: TransparencyEvent = { kind: "step", index: 2, of: 4, label: "Re-check: Funding" };
    const runs = overviewRuns(going(false), noAppraisal, going<PrismaEvent>(true), going(true, t));
    expect(runs.map((r) => [r.name, r.note])).toEqual([
      [RUN_NAMES.prisma, prismaNote(null, false)],
      [RUN_NAMES.transparency, transparencyNote(t, false)],
    ]);
  });

  test("the blinded appraisal's run is headed MACHINE, with no note but that its counts could not be read", () => {
    const quiet = { ...going(true), runNote: null };
    expect(overviewRuns(going(false), quiet, going(false), going(false)).map((r) => [r.name, r.note])).toEqual([
      [MACHINE, null],
    ]);
    const unread = { ...going(true), runNote: PROGRESS_UNREAD };
    expect(overviewRuns(going(false), unread, going(false), going(false)).map((r) => r.note)).toEqual([
      PROGRESS_UNREAD,
    ]);
  });

  test("a run ended when a name it had is gone", () => {
    expect(anyEnded(["a", "b"], ["b"])).toBe(true);
    expect(anyEnded(["a"], ["a", "b"])).toBe(false);
    expect(anyEnded([], [])).toBe(false);
  });
});
