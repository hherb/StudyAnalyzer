import { describe, expect, test, vi } from "vitest";
import type { CommandError, PaperView } from "./api";
import { RunTab, type RunTabOptions } from "./runTab.svelte";

vi.mock("@tauri-apps/plugin-log", () => ({ error: vi.fn(async () => {}) }));

/** A stored run on text `canonical_id`. */
type Run = { id: number; canonical_id: number };
/** A tab view with `current` as its run. */
type View = { current: Run | null };

/** Waits for pending promise callbacks and short timers to run. */
const settle = () => new Promise((r) => setTimeout(r, 5));

/** A run tab over fakes; `over` replaces any option. Returns the tab and what it reported. */
function tab(over: Partial<RunTabOptions<View, Run, boolean, string>> = {}) {
  const reported: string[] = [];
  const errors: CommandError[] = [];
  const opts: RunTabOptions<View, Run, boolean, string> = {
    names: { view: "t", run: "run t", stop: "stop t" },
    loadView: async () => ({ current: null }),
    loadRun: async (id) => ({ id, canonical_id: 2 }),
    latestCanonicalId: () => 2,
    paperAt: async () => ({}) as PaperView,
    start: async () => ({ current: { id: 1, canonical_id: 2 } }),
    stop: async () => true,
    blocked: () => null,
    report: (where) => reported.push(where),
    onerror: (err) => errors.push(err),
    reloadOnEnd: false,
    stopResendMs: 1,
    ...over,
  };
  return { t: new RunTab<View, Run, boolean, string, number>(opts), reported, errors };
}

/** A rejection as Rust sends one. */
const failure = (kind: CommandError["kind"]): CommandError => ({ kind, message: `${kind} message` });

describe("opening the tab", () => {
  test("auto-runs once with no run, never again after an attempt", async () => {
    const start = vi.fn(async () => ({ current: null }) as View);
    const { t } = tab({ start });
    const wants = (v: View, attempted: boolean) => v.current === null && !attempted;
    await t.open(async () => {}, wants, false);
    expect(start).toHaveBeenCalledTimes(1);
    // A second open with the view loaded does nothing; a fresh load would still see the attempt.
    await t.open(async () => {}, wants, false);
    t.view = null;
    await t.open(async () => {}, wants, false);
    expect(start).toHaveBeenCalledTimes(1);
    expect(t.attempted).toBe(true);
  });

  test("a failed load is reported and left to retry; the view is kept only once its run shows", async () => {
    const { t, reported } = tab({ loadView: async () => Promise.reject(failure("storage")) });
    await t.open(async () => {}, () => true, false);
    expect(reported).toEqual(["t"]);
    expect(t.view).toBeNull();
    expect(t.working).toBe(false);
  });

  test("a first load that fails releases a waiting caller, and the tab opens again", async () => {
    let fail: (e: CommandError) => void = () => {};
    const loadView = vi
      .fn<() => Promise<View>>()
      .mockImplementationOnce(() => new Promise<View>((_, reject) => (fail = reject)))
      .mockResolvedValue({ current: null });
    const { t, reported } = tab({ loadView });
    const both = [t.open(async () => {}, () => false, false), t.open(async () => {}, () => false, false)];
    await settle();
    fail(failure("storage"));
    await Promise.all(both);
    expect(reported).toEqual(["t"]);
    expect([t.view, t.working]).toEqual([null, false]);
    await t.open(async () => {}, () => false, false);
    expect(loadView).toHaveBeenCalledTimes(2);
    expect(t.view).not.toBeNull();
  });

  test("a load whose report throws still lets the tab open again", async () => {
    const loadView = vi
      .fn<() => Promise<View>>()
      .mockRejectedValueOnce(failure("storage"))
      .mockResolvedValue({ current: null });
    const report = vi.fn(() => {
      throw new Error("the report failed");
    });
    const { t } = tab({ loadView, report });
    await expect(t.open(async () => {}, () => false, false)).rejects.toThrow("the report failed");
    await t.open(async () => {}, () => false, false);
    expect(t.view).not.toBeNull();
  });

  test("an open while the first still loads waits for it, so a run opened after stays shown (#197)", async () => {
    const newest = { id: 2, canonical_id: 2 };
    let loaded: (v: View) => void = () => {};
    const loadView = vi.fn(() => new Promise<View>((r) => (loaded = r)));
    const { t } = tab({ loadView });
    const first = t.open(async () => {}, () => false, false);
    // The Overview's click: the tab's open, then the run clicked.
    const clicked = t.open(async () => {}, () => false, false).then(() => t.openRun(1));
    await settle();
    expect(t.shown).toBeNull();
    loaded({ current: newest });
    await Promise.all([first, clicked]);
    expect(loadView).toHaveBeenCalledTimes(1);
    expect(t.view?.current).toBe(newest);
    expect(t.shown?.id).toBe(1);
    // Once it ended, an open with the view loaded does nothing again.
    await t.open(async () => {}, () => true, false);
    expect(loadView).toHaveBeenCalledTimes(1);
  });

  test("a run on an older text shows with that text; the latest needs none", async () => {
    const older = { title: "older" } as PaperView;
    const { t } = tab({ paperAt: async () => older });
    await t.showRun({ id: 3, canonical_id: 1 });
    expect(t.text).toBe(older);
    await t.showRun({ id: 4, canonical_id: 2 });
    expect(t.text).toBeNull();
  });
});

describe("reset", () => {
  test("reset forgets the view and the run shown", async () => {
    const run = { id: 1, canonical_id: 2 };
    const loadView = vi.fn(async () => ({ current: run }) as View);
    const { t } = tab({ loadView, loadRun: async () => run });
    await t.open(async () => {}, () => false, false);
    t.current = "cite" as never;
    expect(t.view).not.toBeNull();
    // Only an idle tab may be reset: a run or a load is not idle.
    expect(t.idle).toBe(true);
    for (const flag of ["running", "working"] as const) {
      t[flag] = true;
      expect(t.idle).toBe(false);
      t[flag] = false;
    }
    t.reset();
    expect([t.view, t.shown, t.text, t.current, t.notice, t.progress]).toEqual(Array(6).fill(null));
    let late: (r: Run) => void = () => {};
    const pending = t.showRun(new Promise<Run>((r) => (late = r)));
    t.reset();
    late(run);
    await pending;
    expect(t.shown).toBeNull();
    await t.open(async () => {}, () => false, false);
    expect(loadView).toHaveBeenCalledTimes(2);
    expect(t.view).not.toBeNull();
  });
});

describe("a reset during a load", () => {
  test("a view or a run's view read before a reset never lands after it", async () => {
    const run = { id: 1, canonical_id: 2 };
    let land: (v: View) => void = () => {};
    const { t } = tab({ loadView: () => new Promise<View>((r) => (land = r)) });
    const opening = t.open(async () => {}, () => false, false);
    await settle();
    t.reset();
    land({ current: run });
    await opening;
    expect([t.view, t.shown]).toEqual([null, null]);
    let finish: (v: View) => void = () => {};
    const second = tab({ start: () => new Promise<View>((r) => (finish = r)) }).t;
    const running = second.run(false);
    await settle();
    second.reset();
    finish({ current: run });
    await running;
    expect([second.view, second.shown]).toEqual([null, null]);
  });

  test("an open after a reset during the first load loads afresh, for the reviewer chosen (#195)", async () => {
    const lands: ((v: View) => void)[] = [];
    const loadView = vi.fn(() => new Promise<View>((r) => lands.push(r)));
    const { t } = tab({ loadView });
    const first = t.open(async () => {}, () => false, false);
    await settle();
    // The reviewer changed: the tab is reset, then opened for them, twice over.
    t.reset();
    const again = t.open(async () => {}, () => false, false);
    const third = t.open(async () => {}, () => false, false);
    lands[0]({ current: { id: 1, canonical_id: 2 } });
    await first;
    await settle();
    expect(loadView).toHaveBeenCalledTimes(2);
    expect(t.view).toBeNull();
    const theirs = { id: 2, canonical_id: 2 };
    lands[1]({ current: theirs });
    await Promise.all([again, third]);
    expect(loadView).toHaveBeenCalledTimes(2);
    expect([t.view?.current, t.shown]).toEqual([theirs, theirs]);
  });

  test("a reset while the opened run's text loads keeps the view out", async () => {
    let text: (p: PaperView) => void = () => {};
    const { t } = tab({
      loadView: async () => ({ current: { id: 1, canonical_id: 1 } }),
      paperAt: () => new Promise<PaperView>((r) => (text = r)),
    });
    const opening = t.open(async () => {}, () => false, false);
    await settle();
    t.reset();
    text({} as PaperView);
    await opening;
    expect(t.view).toBeNull();
  });

  test("after a run that stored nothing, a view read again before a reset never lands", async () => {
    let land: (v: View) => void = () => {};
    const { t } = tab({
      start: async () => null as unknown as View,
      loadView: () => new Promise<View>((r) => (land = r)),
    });
    const running = t.run(false);
    await settle();
    t.reset();
    land({ current: { id: 1, canonical_id: 2 } });
    await running;
    expect([t.view, t.shown]).toEqual([null, null]);
  });
});

describe("load", () => {
  test("resolves to whether it succeeded, so a caller can undo what led to it", async () => {
    const { t, reported } = tab();
    expect(await t.load("ok", async () => {})).toBe(true);
    expect(await t.load("bad", async () => Promise.reject(failure("storage")))).toBe(false);
    expect(reported).toEqual(["bad"]);
    expect(t.working).toBe(false);
  });
});

describe("a run", () => {
  test("a stored run's view replaces the old one; an earlier run shown is read-only", async () => {
    const { t } = tab();
    await t.run(false);
    expect(t.view?.current?.id).toBe(1);
    expect(t.shown?.id).toBe(1);
    expect(t.readOnly).toBe(false);
    await t.openRun(9);
    expect(t.readOnly).toBe(true);
    await t.toCurrent();
    expect(t.shown?.id).toBe(1);
  });

  test("a continued earlier run stays shown and read-only; the current one needs no reopening", async () => {
    const loadRun = vi.fn(async (id: number) => ({ id, canonical_id: 2 }));
    const { t } = tab({ loadRun });
    await t.run(false);
    await t.openRun(9);
    loadRun.mockClear();
    await t.continueRun(false, 9);
    expect(t.view?.current?.id).toBe(1);
    expect(t.shown?.id).toBe(9);
    expect(t.readOnly).toBe(true);
    expect(loadRun).toHaveBeenCalledWith(9);
    loadRun.mockClear();
    await t.continueRun(false, 1);
    expect(t.shown?.id).toBe(1);
    expect(t.readOnly).toBe(false);
    expect(loadRun).not.toHaveBeenCalled();
  });

  test("a run on an older text still fetching never replaces a later choice of the current run", async () => {
    let fetched: (p: PaperView) => void = () => {};
    const paperAt = () => new Promise<PaperView>((resolve) => (fetched = resolve));
    const { t } = tab({ paperAt, loadRun: async (id) => ({ id, canonical_id: 1 }) });
    await t.run(false);
    const older = t.openRun(7);
    await settle();
    await t.toCurrent();
    fetched({ title: "older" } as PaperView);
    await older;
    expect(t.shown?.id).toBe(1);
    expect(t.text).toBeNull();
  });

  test("a run still loading never replaces a later choice of the current run", async () => {
    let loaded: (r: Run) => void = () => {};
    const loadRun = () => new Promise<Run>((resolve) => (loaded = resolve));
    const { t } = tab({ loadRun });
    await t.run(false);
    const older = t.openRun(7);
    await settle();
    await t.toCurrent();
    loaded({ id: 7, canonical_id: 2 });
    await older;
    expect(t.shown?.id).toBe(1);
  });

  test("an unreadable run from the history is a note, never a report; the run shown stays, and the next shown clears it", async () => {
    const loadRun = vi.fn(async (id: number): Promise<Run> => ({ id, canonical_id: 2 }));
    const { t, reported } = tab({ loadRun });
    await t.run(false);
    loadRun.mockRejectedValueOnce(failure("unreadable"));
    expect(await t.openRun(7)).toBe(true);
    expect([t.shown?.id, t.unreadable]).toEqual([1, "unreadable message"]);
    expect(reported).toEqual([]);
    await t.openRun(9);
    expect([t.shown?.id, t.unreadable]).toEqual([9, null]);
    loadRun.mockRejectedValueOnce(failure("unreadable"));
    await t.openRun(7);
    t.reset();
    expect(t.unreadable).toBeNull();
  });

  test("an unreadable run that a later choice overtook is reported, not noted", async () => {
    let fail: (e: CommandError) => void = () => {};
    const loadRun = () => new Promise<Run>((_, reject) => (fail = reject));
    const { t, reported } = tab({ loadRun });
    await t.run(false);
    const older = t.openRun(7);
    await settle();
    await t.toCurrent();
    fail(failure("unreadable"));
    expect(await older).toBe(false);
    expect([t.shown?.id, t.unreadable]).toEqual([1, null]);
    expect(reported).toEqual(["t run"]);
  });

  test("a stopped or failed Continue of an earlier run with reload-on-end keeps that run shown", async () => {
    for (const kind of ["cancelled", "llm"] as const) {
      const start = vi
        .fn<RunTabOptions<View, Run, boolean, string>["start"]>()
        .mockResolvedValueOnce({ current: { id: 1, canonical_id: 2 } })
        .mockRejectedValue(failure(kind));
      const loadRun = vi.fn(async (id: number) => ({ id, canonical_id: 2 }));
      const loadView = async () => ({ current: { id: 1, canonical_id: 2 } });
      const { t, errors } = tab({ start, loadRun, loadView, reloadOnEnd: true });
      await t.run(false);
      await t.openRun(9);
      await t.continueRun(false, 9);
      expect(t.shown?.id, kind).toBe(9);
      expect(t.readOnly, kind).toBe(true);
      expect(loadRun, kind).toHaveBeenLastCalledWith(9);
      expect(errors.map((e) => e.kind), kind).toEqual(kind === "llm" ? ["llm"] : []);
    }
  });

  test("without reload-on-end a failed run leaves the view as it was", async () => {
    const loadView = vi.fn(async () => ({ current: null }) as View);
    const { t, errors } = tab({ loadView, start: async () => Promise.reject(failure("llm")) });
    await t.run(false);
    expect(errors.map((e) => e.kind)).toEqual(["llm"]);
    expect(loadView).not.toHaveBeenCalled();
    expect(t.running).toBe(false);
  });

  test("with reload-on-end a stopped or failed run loads the view again, showing what it kept", async () => {
    const kept = { id: 5, canonical_id: 2 };
    const loadView = vi.fn(async () => ({ current: kept }) as View);
    const { t, errors } = tab({ loadView, reloadOnEnd: true, start: async () => Promise.reject(failure("cancelled")) });
    await t.run(false);
    expect(errors).toEqual([]);
    expect(loadView).toHaveBeenCalledTimes(1);
    expect(t.shown).toEqual(kept);
  });

  test("an automatic run's missing model is a notice, a user's run's an error", async () => {
    const { t, errors } = tab({ start: async () => Promise.reject(failure("needs_model")) });
    await t.run(false, true);
    expect(t.notice).toEqual({ text: "needs_model message", settings: true });
    await t.run(false, false);
    expect(errors.map((e) => e.kind)).toEqual(["needs_model"]);
  });

  test("a second run while one goes is ignored, and a late event of an earlier run is dropped, from the clock too", async () => {
    let send: (e: string) => void = () => {};
    let finish: (v: View) => void = () => {};
    const start = vi.fn(
      (_force: boolean, onEvent: (e: string) => void) =>
        new Promise<View>((resolve) => {
          send = onEvent;
          finish = resolve;
        }),
    );
    const { t } = tab({ start, countOf: () => ({ done: 9, total: 10 }) });
    const first = t.run(false);
    send("part 1");
    expect(t.progress).toBe("part 1");
    await t.run(false);
    expect(start).toHaveBeenCalledTimes(1);
    const late = send;
    finish({ current: null });
    await first;
    const second = t.run(false);
    late("from the first run");
    expect(t.progress).toBeNull();
    expect(t.clock.count).toBeNull();
    finish({ current: null });
    await second;
  });

  test("keeps a clock while it runs: its start, and the last count an event carried", async () => {
    let send: (e: string) => void = () => {};
    let fail: (e: unknown) => void = () => {};
    const start = vi.fn(
      (_force: boolean, onEvent: (e: string) => void) =>
        new Promise<View>((_resolve, reject) => {
          send = onEvent;
          fail = reject;
        }),
    );
    const { t } = tab({ start, countOf: (e) => (e === "step" ? { done: 1, total: 4 } : null) });
    const going = t.run(false);
    expect(t.clock.startedAt).toEqual(expect.any(Number));
    send("step");
    send("condensing");
    expect(t.clock.count).toEqual({ done: 1, total: 4 });
    fail(failure("llm"));
    await going;
    expect([t.clock.startedAt, t.clock.count]).toEqual([null, null]);
  });

  test("without countOf the clock keeps the start only, and clears it after a run that stored its result", async () => {
    let send: (e: string) => void = () => {};
    let finish: (v: View) => void = () => {};
    const start = vi.fn(
      (_force: boolean, onEvent: (e: string) => void) =>
        new Promise<View>((resolve) => {
          send = onEvent;
          finish = resolve;
        }),
    );
    const { t } = tab({ start });
    const going = t.run(false);
    send("step");
    expect(t.clock.startedAt).toEqual(expect.any(Number));
    expect(t.clock.count).toBeNull();
    finish({ current: null });
    await going;
    expect(t.clock.startedAt).toBeNull();
  });

  test.each([
    ["no countOf (PICO)", undefined],
    ["a countOf giving null (condensing)", () => null],
  ])("an event with no count is a sign of life to the clock: %s (#202)", async (_name, countOf) => {
    vi.useFakeTimers();
    try {
      let send: (e: string) => void = () => {};
      let finish: (v: View) => void = () => {};
      const start = (_force: boolean, onEvent: (e: string) => void) =>
        new Promise<View>((resolve) => {
          send = onEvent;
          finish = resolve;
        });
      const { t } = tab({ start, countOf });
      const going = t.run(false);
      vi.advanceTimersByTime(9 * 60_000);
      send("condensing");
      vi.advanceTimersByTime(10 * 60_000);
      expect(t.clock.overrunning(Date.now())).toBe(false);
      expect(t.clock.overrunning(Date.now() + 1)).toBe(true);
      finish({ current: null });
      await going;
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("a stop", () => {
  test("is sent again until it reaches the run (#61)", async () => {
    let answers = [false, false, true];
    const stop = vi.fn(async () => answers.shift() ?? true);
    let finish: (v: View) => void = () => {};
    const { t } = tab({ stop, start: () => new Promise<View>((r) => (finish = r)) });
    const running = t.run(false);
    await t.stopRun();
    expect(stop).toHaveBeenCalledTimes(3);
    expect(t.stopping).toBe(true);
    finish({ current: null });
    await running;
    expect(t.stopping).toBe(false);
    answers = [];
  });

  test("never reaches a later run than the one it was pressed on", async () => {
    const stop = vi.fn(async () => false);
    let finish: (v: View) => void = () => {};
    const { t } = tab({ stop, start: () => new Promise<View>((r) => (finish = r)) });
    const first = t.run(false);
    const stopping = t.stopRun();
    finish({ current: null });
    await first;
    const second = t.run(false);
    await stopping;
    await settle();
    // The stop gave up when its run ended; the second run was not stopped.
    const calls = stop.mock.calls.length;
    await settle();
    expect(stop.mock.calls.length).toBe(calls);
    expect(t.running).toBe(true);
    finish({ current: null });
    await second;
  });

  test("a stop that fails is reported and the run is no longer marked stopping", async () => {
    let finish: (v: View) => void = () => {};
    const { t, reported } = tab({
      stop: async () => Promise.reject(failure("internal")),
      start: () => new Promise<View>((r) => (finish = r)),
    });
    const running = t.run(false);
    await t.stopRun();
    expect(reported).toEqual(["stop t"]);
    expect(t.stopping).toBe(false);
    finish({ current: null });
    await running;
  });
});

describe("serving a run", () => {
  test("the copy shown before is dropped at once, and stays dropped when the serve fails", async () => {
    let served: (r: Run) => void = () => {};
    const { t } = tab({ loadRun: () => new Promise<Run>((resolve) => (served = resolve)) });
    await t.showRun({ id: 1, canonical_id: 2 });
    const serving = t.serveRun(1);
    expect(t.shown).toBeNull();
    served({ id: 1, canonical_id: 2 });
    await serving;
    expect(t.shown?.id).toBe(1);
    const failing = tab({ loadRun: async () => Promise.reject(failure("storage")) });
    await failing.t.showRun({ id: 1, canonical_id: 2 });
    expect(await failing.t.serveRun(1)).toBe(false);
    expect(failing.t.shown).toBeNull();
    expect(failing.reported).toEqual(["t run"]);
    // An unreadable run is not served either: the note says why, nothing is reported (#241).
    const damaged = tab({ loadRun: async () => Promise.reject(failure("unreadable")) });
    await damaged.t.showRun({ id: 1, canonical_id: 2 });
    expect(await damaged.t.serveRun(1)).toBe(false);
    expect([damaged.t.shown, damaged.t.unreadable]).toEqual([null, "unreadable message"]);
    expect(damaged.reported).toEqual([]);
  });
});
