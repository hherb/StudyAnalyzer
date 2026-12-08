import { describe, expect, test } from "vitest";
import {
  RunClock,
  appraisalCount,
  countLine,
  evidenceCount,
  fraction,
  prismaCount,
  remainingMs,
  timeLine,
} from "./runStatus.svelte";

/** 14:02 today, local time. */
const START = new Date(2026, 11, 8, 14, 2).getTime();
/** `n` minutes in milliseconds. */
const min = (n: number) => n * 60_000;

describe("the estimate", () => {
  test("says nothing without a count, a total, or a step finished in this call", () => {
    expect(remainingMs(null, null, min(2))).toBeNull();
    expect(remainingMs({ done: 1, total: null }, 0, min(2))).toBeNull();
    expect(remainingMs({ done: 7, total: 17 }, 7, min(2))).toBeNull();
  });

  test("is the time per step finished in this call, times the steps left", () => {
    expect(remainingMs({ done: 3, total: 10 }, 1, min(2))).toBe(min(7));
    // A total that grew: the same pace over more steps left.
    expect(remainingMs({ done: 3, total: 20 }, 1, min(2))).toBe(min(17));
    expect(remainingMs({ done: 10, total: 10 }, 1, min(2))).toBe(0);
    expect(remainingMs({ done: 11, total: 10 }, 1, min(2))).toBe(0);
  });
});

describe("the words", () => {
  test("the count: steps done of planned, the step begun before the plan is known, nothing without one", () => {
    expect(countLine({ done: 5, total: 17 })).toBe("5 of 17 steps");
    expect(countLine({ done: 1, total: null })).toBe("Step 2");
    expect(countLine(null)).toBeNull();
  });

  test("the bar: done of planned, never past full; indeterminate without a total", () => {
    expect(fraction({ done: 5, total: 17 })).toEqual({ value: 5, max: 17 });
    expect(fraction({ done: 18, total: 17 })).toEqual({ value: 17, max: 17 });
    expect(fraction({ done: 1, total: null })).toBeNull();
    expect(fraction(null)).toBeNull();
  });

  test("the times: the start's clock time, the time so far, about how long is left", () => {
    expect(timeLine(START, START + 30_000, null)).toBe("Started 14:02 · under a minute so far");
    expect(timeLine(START, START + min(7), min(16))).toBe("Started 14:02 · 7 min so far · about 16 min left");
    expect(timeLine(START, START + min(7), 20_000)).toBe("Started 14:02 · 7 min so far · under a minute left");
    expect(timeLine(new Date(2026, 11, 8, 9, 5).getTime(), START, null)).toBe("Started 09:05 · 297 min so far");
  });
});

describe("the counts of each run's events", () => {
  test("an evidence step carries its counts; a condensation none", () => {
    expect(evidenceCount({ kind: "step", label: "Study design", done: 0, total: null })).toEqual({
      done: 0,
      total: null,
    });
    expect(evidenceCount({ kind: "step", label: "x", done: 5, total: 17 })).toEqual({ done: 5, total: 17 });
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
    expect(appraisalCount({ kind: "progress", done: 4, total: 13 })).toEqual({ done: 4, total: 13 });
  });
});

describe("the run's clock", () => {
  test("a Continue: no estimate until a step finishes in this call, then only this call's steps count", () => {
    const clock = new RunClock();
    clock.begin(START);
    expect([clock.startedAt, clock.count]).toEqual([START, null]);
    clock.see({ done: 7, total: 17 });
    expect(clock.remaining(START + min(1))).toBeNull();
    clock.see({ done: 8, total: 17 });
    expect(clock.remaining(START + min(1))).toBe(min(9));
  });

  test("an event with no count keeps the last one; the end clears it, and the next run takes a new base", () => {
    const clock = new RunClock();
    clock.begin(START);
    clock.see({ done: 2, total: 9 });
    clock.see(null);
    expect(clock.count).toEqual({ done: 2, total: 9 });
    clock.end();
    expect([clock.startedAt, clock.count, clock.remaining(START)]).toEqual([null, null, null]);
    clock.begin(START);
    clock.see({ done: 5, total: 9 });
    clock.see({ done: 6, total: 9 });
    expect(clock.remaining(START + min(2))).toBe(min(6));
  });
});
