import { describe, expect, test } from "vitest";
import type {
  AxisSpec,
  AxisValue,
  EvidenceRunView,
  OverviewNote,
  OverviewRadar,
  OverviewShape,
  OverviewTransparency,
  OverviewView,
  RetractionEvidence,
  RetractionView,
  TransparencyRunView,
  Unanswered,
} from "./api";
import fixture from "./fixtures/ipc_contract.json";
import {
  MODEL_PALETTE,
  SHARE_RINGS,
  axisAngle,
  axisLabel,
  fetchOverview,
  latestOnly,
  loadLatest,
  modelColour,
  modelColours,
  noteLine,
  nothingToShow,
  axisTarget,
  openFromOverview,
  opensMachineSide,
  transparencyCell,
  transparencyEntry,
  transparencyWords,
  undrawnTransparency,
  opensTab,
  retractionLine,
  retractionStatusLine,
  shouldCheck,
  point,
  radarTitle,
  runToOpen,
  shapeSegments,
  valueLabel,
  withheldLine,
} from "./overview";

const cat = (value: string, position = 1): AxisValue => ({ kind: "category", value, position });
const gap: AxisValue = { kind: "not_assessed" };
const risk: AxisSpec = { key: "D2", scale: { kind: "categories", categories: ["high", "some_concerns", "low"] } };
const precision: AxisSpec = { key: "precision", scale: { kind: "categories", categories: ["-2", "-1", "0"] } };
const certainty: AxisSpec = {
  key: "certainty",
  scale: { kind: "categories", categories: ["very_low", "low", "moderate", "high"] },
};
const section: AxisSpec = { key: "methods", scale: { kind: "share" } };

/** Asserts two points are equal within floating-point noise. */
function near(p: { x: number; y: number }, q: { x: number; y: number }) {
  expect(p.x).toBeCloseTo(q.x, 9);
  expect(p.y).toBeCloseTo(q.y, 9);
}

describe("geometry", () => {
  test("axis 0 points straight up and the rest go clockwise", () => {
    expect(axisAngle(0, 8)).toBe(-Math.PI / 2);
    expect(axisAngle(2, 8)).toBeCloseTo(0, 12);
  });

  test("a point sits at its position along its axis", () => {
    near(point(0, 4, 1, 100), { x: 0, y: -100 });
    near(point(1, 4, 0.5, 100), { x: 50, y: 0 });
  });

  test("the share scale has four rings", () => {
    expect(SHARE_RINGS).toBe(4);
  });
});

describe("shapeSegments", () => {
  test("a gap breaks the polygon, and a run wraps past the last axis", () => {
    const s = shapeSegments([cat("low"), cat("low"), gap, cat("low")], 100);
    expect(s.solid).toHaveLength(1);
    const [run] = s.solid;
    expect(run).toHaveLength(3);
    near(run[0], point(3, 4, 1, 100));
    near(run[1], point(0, 4, 1, 100));
    near(run[2], point(1, 4, 1, 100));
    expect(s.gaps).toHaveLength(1);
    near(s.gaps[0][0], point(1, 4, 1, 100));
    near(s.gaps[0][1], point(3, 4, 1, 100));
  });

  test("nothing assessed draws nothing at all, not a point at the centre", () => {
    expect(shapeSegments([gap, gap, gap], 100)).toEqual({ solid: [], gaps: [] });
  });

  test("an unreadable value is a gap, as one not assessed is", () => {
    const unreadable: AxisValue = { kind: "unreadable", value: "unclear" };
    expect(shapeSegments([cat("low"), unreadable, cat("low")], 100)).toEqual(
      shapeSegments([cat("low"), gap, cat("low")], 100),
    );
  });

  test("everything assessed is one closed run", () => {
    const s = shapeSegments([cat("low", 1), { kind: "share", share: 0.5 }, cat("high", 1 / 3)], 100);
    expect(s.gaps).toEqual([]);
    expect(s.solid).toHaveLength(1);
    const [run] = s.solid;
    expect(run).toHaveLength(4);
    near(run[0], run[3]);
    near(run[1], point(1, 3, 0.5, 100));
  });

  test("a share of 0 is assessed: a point at the centre, not a gap", () => {
    const s = shapeSegments([{ kind: "share", share: 0 }, cat("low"), cat("low")], 100);
    expect(s.gaps).toEqual([]);
    expect(s.solid).toHaveLength(1);
    expect(s.solid[0]).toHaveLength(4);
    near(s.solid[0][0], { x: 0, y: 0 });
  });

  test("a lone assessed axis is a run of one point with no gap to itself", () => {
    const s = shapeSegments([gap, cat("low"), gap], 100);
    expect(s.solid).toHaveLength(1);
    expect(s.solid[0]).toHaveLength(1);
    expect(s.gaps).toEqual([]);
  });

  test("two separate runs are joined by two gaps", () => {
    const s = shapeSegments([cat("low"), gap, cat("low"), gap], 100);
    expect(s.solid).toHaveLength(2);
    expect(s.gaps).toHaveLength(2);
  });
});

describe("labels", () => {
  test("values in words, each on its own scale", () => {
    expect(valueLabel(risk, cat("low"))).toBe("Low");
    expect(valueLabel(risk, cat("some_concerns"))).toBe("Some concerns");
    expect(valueLabel(precision, cat("-1"))).toBe("−1 level");
    expect(valueLabel(precision, cat("-2"))).toBe("−2 levels");
    expect(valueLabel(precision, cat("-3"))).toBe("−3 levels");
    expect(valueLabel(precision, cat("0"))).toBe("No levels lost");
    expect(valueLabel(certainty, cat("very_low"))).toBe("Very low");
    expect(valueLabel(section, { kind: "share", share: 0.5 })).toBe("50 %");
    expect(valueLabel(section, gap)).toBe("Not assessed");
    expect(valueLabel(risk, gap)).toBe("Not assessed");
    expect(valueLabel(risk, { kind: "unreadable", value: "unclear" })).toBe("Unreadable: unclear");
  });

  test("axes by name", () => {
    expect(axisLabel("D1")).toBe("D1 Randomisation");
    expect(axisLabel("overall")).toBe("Risk of bias");
    expect(axisLabel("precision")).toBe("Precision");
    expect(axisLabel("certainty")).toBe("Certainty");
    expect(axisLabel("other_information")).toBe("Other information");
    expect(axisLabel("new_axis")).toBe("new_axis");
  });

  test("a radar's title is its outcome, or PRISMA 2020", () => {
    const base = { axes: [], shapes: [] };
    expect(radarTitle({ ...base, tab: { kind: "evidence" }, outcome: { name: "HbA1c", timepoint: "12 weeks" } })).toBe(
      "HbA1c at 12 weeks",
    );
    expect(radarTitle({ ...base, tab: { kind: "evidence" }, outcome: { name: "Death", timepoint: null } })).toBe(
      "Death",
    );
    expect(radarTitle({ ...base, tab: { kind: "prisma" }, outcome: null })).toBe("PRISMA 2020");
    expect(radarTitle({ ...base, tab: { kind: "evidence" }, outcome: null })).toBe(
      "Evidence weight: no outcome assessed yet",
    );
  });

  test("each note in words", () => {
    const notes: [OverviewNote, string][] = [
      [
        { kind: "not_covered", model: "a:m", design: "cohort_prospective" },
        "a:m: Prospective cohort study, no method for this design yet",
      ],
      [{ kind: "no_primary_outcome", model: "a:m" }, "a:m found no primary outcome"],
      [
        { kind: "nothing_assessed", model: "a:m", tab: { kind: "prisma" } },
        "a:m's newest PRISMA run has assessed nothing yet",
      ],
      [
        { kind: "not_covered", model: "a:m", design: null },
        "a:m: Unknown design, no method for this design yet",
      ],
      [
        {
          kind: "other_outcomes",
          model: "a:m",
          outcomes: [
            { name: "Pain", timepoint: "6 weeks" },
            { name: "Death", timepoint: null },
          ],
        },
        "a:m chose other primary outcomes: Pain at 6 weeks; Death",
      ],
      [{ kind: "not_suitable", model: "a:m" }, "a:m: not a systematic review"],
      [
        { kind: "unreadable", model: "a:m", tab: { kind: "evidence" }, error: "bad row" },
        "a:m's Evidence weight run cannot be read: bad row",
      ],
      [
        { kind: "unreadable", model: "a:m", tab: { kind: "prisma" }, error: "bad row" },
        "a:m's PRISMA run cannot be read: bad row",
      ],
      [{ kind: "reference_unreadable", error: "bad row" }, "Your appraisal cannot be read, so it is not drawn: bad row"],
      [
        { kind: "transparency_unreadable", model: "a:m", error: "bad row" },
        "a:m's Transparency run cannot be read: bad row",
      ],
    ];
    for (const [note, line] of notes) expect(noteLine(note)).toBe(line);
  });
});

/** A retraction view with no verdict yet, for views whose retraction is beside the point. */
const WAITING: RetractionView = { value: { kind: "not_assessed" }, state: { kind: "waiting" }, data_as_of: null, check_due: false };

describe("withheldLine", () => {
  const view = (withheld: boolean, notes: OverviewNote[]): OverviewView => ({
    canonical_id: 1,
    blind: true,
    withheld,
    hidden: [],
    radars: [],
    notes,
    retraction: WAITING,
    transparency: [],
  });

  test("nothing when not withheld, even beside a damaged saved appraisal", () => {
    expect(withheldLine(view(false, [{ kind: "reference_unreadable", error: "bad" }]))).toBeNull();
  });

  test("an open appraisal can be saved or set aside; a damaged one only set aside", () => {
    expect(withheldLine(view(true, []))).toMatch(/save it or set it aside/);
    const damaged = withheldLine(view(true, [{ kind: "reference_unreadable", error: "bad" }]));
    expect(damaged).toMatch(/cannot be read/);
    expect(damaged).not.toMatch(/save it/);
  });
});

describe("modelColour", () => {
  test("the palette has at least six colours, none of them the citation highlights", () => {
    expect(MODEL_PALETTE.length).toBeGreaterThanOrEqual(6);
    expect(new Set(MODEL_PALETTE).size).toBe(MODEL_PALETTE.length);
    for (const c of MODEL_PALETTE) expect(c).not.toMatch(/e8b931|f6e7b0/i);
  });

  test("the same name always gets the same colour", () => {
    expect(modelColour("anthropic:claude", MODEL_PALETTE)).toBe(modelColour("anthropic:claude", MODEL_PALETTE));
    expect(MODEL_PALETTE).toContain(modelColour("ollama:llama3", MODEL_PALETTE));
  });

  test("different names spread across the palette", () => {
    const names = ["anthropic:claude", "ollama:llama3", "openai:gpt", "ollama:qwen", "ollama:mistral", "x:y"];
    expect(new Set(names.map((n) => modelColour(n, MODEL_PALETTE))).size).toBeGreaterThan(1);
  });
});

describe("runToOpen", () => {
  const run = (id: number, model: string) => ({
    source: { kind: "run" as const, run_id: id, model, earlier_rules: false, complete: true },
    values: [],
  });
  const radar = (shapes: OverviewRadar["shapes"]): OverviewRadar => ({
    tab: { kind: "prisma" },
    outcome: null,
    axes: [],
    shapes,
  });

  test("the only run shape's id; none, or several, open the tab as it is", () => {
    expect(runToOpen(radar([{ source: { kind: "reference" }, values: [] }, run(7, "a")]))).toBe(7);
    expect(runToOpen(radar([run(7, "a"), run(8, "b")]))).toBeNull();
    expect(runToOpen(radar([{ source: { kind: "reference" }, values: [] }]))).toBeNull();
  });
});

describe("modelColours", () => {
  /** A name whose preferred colour is `name`'s too. */
  function clashWith(name: string): string {
    const want = modelColour(name, MODEL_PALETTE);
    for (let i = 0; ; i++) if (modelColour(`m${i}`, MODEL_PALETTE) === want && `m${i}` !== name) return `m${i}`;
  }

  test("two models whose names clash still get different colours", () => {
    const other = clashWith("anthropic:claude");
    const c = modelColours(["anthropic:claude", other], MODEL_PALETTE);
    expect(c.get("anthropic:claude")).not.toBe(c.get(other));
  });

  test("a model alone keeps its own colour, and the input order changes nothing", () => {
    expect(modelColours(["ollama:llama3"], MODEL_PALETTE).get("ollama:llama3")).toBe(
      modelColour("ollama:llama3", MODEL_PALETTE),
    );
    const names = ["anthropic:claude", clashWith("anthropic:claude"), "ollama:llama3", "openai:gpt"];
    const forward = modelColours(names, MODEL_PALETTE);
    const backward = modelColours([...names].reverse(), MODEL_PALETTE);
    for (const n of names) expect(backward.get(n)).toBe(forward.get(n));
  });

  test("every model gets a colour, all different up to the palette's size", () => {
    const few = Array.from({ length: MODEL_PALETTE.length }, (_, i) => `model-${i}`);
    expect(new Set(modelColours(few, MODEL_PALETTE).values()).size).toBe(MODEL_PALETTE.length);
    const many = Array.from({ length: MODEL_PALETTE.length + 3 }, (_, i) => `model-${i}`);
    const c = modelColours(many, MODEL_PALETTE);
    for (const n of many) expect(MODEL_PALETTE).toContain(c.get(n));
  });
});

describe("opensMachineSide", () => {
  const run = fixture.evidence_run_assessed as EvidenceRunView;

  test("only a run recorded shown to this reviewer turns the Evidence tab to the machine's side", () => {
    expect(opensMachineSide({ ...run, first_shown_at: "2026-12-07 10:00:00" })).toBe(true);
    expect(opensMachineSide({ ...run, first_shown_at: null })).toBe(false);
    expect(opensMachineSide(null)).toBe(false);
  });
});

describe("nothingToShow", () => {
  const empty: OverviewView = {
    canonical_id: 1,
    blind: true,
    withheld: false,
    hidden: [],
    radars: [],
    notes: [],
    retraction: WAITING,
    transparency: [],
  };

  test("only a view with nothing at all says there is no assessment", () => {
    expect(nothingToShow(empty)).toBe(true);
    expect(nothingToShow({ ...empty, notes: [{ kind: "no_primary_outcome", model: "m" }] })).toBe(false);
    expect(nothingToShow({ ...empty, radars: fixture.overview_view.radars as OverviewRadar[] })).toBe(false);
    expect(nothingToShow({ ...empty, transparency: fixture.overview_view.transparency as OverviewTransparency[] })).toBe(
      false,
    );
  });

  test("a blind reviewer is never told there is none while runs are hidden or withheld (#187)", () => {
    expect(nothingToShow({ ...empty, hidden: ["m"] })).toBe(false);
    expect(nothingToShow({ ...empty, withheld: true })).toBe(false);
  });
});

describe("fetchOverview", () => {
  const view = fixture.overview_view as OverviewView;

  test("a load gives the view and reports nothing", async () => {
    const reported: unknown[] = [];
    expect(await fetchOverview(async () => view, (e) => reported.push(e))).toBe(view);
    expect(reported).toEqual([]);
  });

  test("a failed load gives null, so the tab offers Try again, and reports it as a CommandError", async () => {
    const reported: { kind: string; message: string }[] = [];
    const got = await fetchOverview(
      () => Promise.reject({ kind: "storage", message: "database is locked" }),
      (e) => reported.push(e),
    );
    expect(got).toBeNull();
    expect(reported).toEqual([{ kind: "storage", message: "database is locked" }]);
  });
});

describe("latestOnly", () => {
  test("a call is the latest until another begins, whichever answers first (#189)", () => {
    const begin = latestOnly();
    const older = begin();
    expect(older()).toBe(true);
    const newer = begin();
    expect([older(), newer()]).toEqual([false, true]);
    // Another task's calls are counted apart.
    latestOnly()();
    expect(newer()).toBe(true);
  });
});

describe("loadLatest", () => {
  const view = fixture.overview_view as OverviewView;

  /** One load whose answer is held until `answer` is called; `said` lists what it set, in order. */
  function held(latest: () => boolean, said: string[]) {
    let answer: (v: OverviewView | null) => void = () => {};
    const done = loadLatest({
      latest,
      get: () =>
        new Promise<OverviewView>((ok, no) => {
          answer = (v) => (v ? ok(v) : no({ kind: "storage", message: "locked" }));
        }),
      report: (e) => said.push(`reported ${e.kind}`),
      failed: () => said.push("failed"),
      loaded: () => said.push("loaded"),
      idle: () => said.push("idle"),
      after: async () => void said.push("after"),
    });
    return { answer: (v: OverviewView | null) => answer(v), done };
  }

  test("the latest load sets its view, ends the wait and goes on to the check", async () => {
    const said: string[] = [];
    const load = held(() => true, said);
    load.answer(view);
    await load.done;
    expect(said).toEqual(["loaded", "idle", "after"]);
  });

  test("the latest load that fails is reported and marked, and still goes on to the check", async () => {
    const said: string[] = [];
    const load = held(() => true, said);
    load.answer(null);
    await load.done;
    expect(said).toEqual(["reported storage", "failed", "idle", "after"]);
  });

  test("an older load that answers late sets nothing and asks no check (#189)", async () => {
    const begin = latestOnly();
    const said: string[] = [];
    const older = held(begin(), said);
    const newer = held(begin(), said);
    newer.answer(view);
    await newer.done;
    expect(said).toEqual(["loaded", "idle", "after"]);
    older.answer(view);
    await older.done;
    expect(said).toEqual(["loaded", "idle", "after"]);
  });

  test("an older load that fails late is still reported, and marks nothing (#189)", async () => {
    const begin = latestOnly();
    const said: string[] = [];
    const older = held(begin(), said);
    held(begin(), said);
    older.answer(null);
    await older.done;
    expect(said).toEqual(["reported storage"]);
  });
});

describe("openFromOverview", () => {
  /** Targets that record each call, the Evidence run shown after an open being `shown`. */
  function targets(opts: { pending?: boolean; opened?: boolean; shown?: EvidenceRunView | null } = {}) {
    const calls: string[] = [];
    let shown: EvidenceRunView | null = null;
    return {
      calls,
      t: {
        openPrisma: async () => void calls.push("prisma"),
        openPrismaRun: async (id: number) => void calls.push(`prisma run ${id}`),
        openTransparency: async () => void calls.push("transparency"),
        openTransparencyRun: async (id: number) => void calls.push(`transparency run ${id}`),
        openEvidence: async () => void calls.push("evidence"),
        reviewerPending: () => opts.pending ?? false,
        openEvidenceRun: async (id: number) => {
          calls.push(`evidence run ${id}`);
          shown = opts.shown ?? null;
          return opts.opened ?? true;
        },
        shownEvidenceRun: () => shown,
        toMachineSide: () => void calls.push("machine side"),
      },
    };
  }
  const run = fixture.evidence_run_assessed as EvidenceRunView;
  const seen = { ...run, first_shown_at: "2026-12-07 10:00:00" };

  test("a PRISMA radar opens its tab, and its run when it names one", async () => {
    const a = targets();
    await openFromOverview("prisma", 4, a.t);
    expect(a.calls).toEqual(["prisma", "prisma run 4"]);
    const b = targets();
    await openFromOverview("prisma", null, b.t);
    expect(b.calls).toEqual(["prisma"]);
  });

  test("the transparency axis opens its tab, and its run when it names one", async () => {
    const a = targets();
    await openFromOverview("transparency", 4, a.t);
    expect(a.calls).toEqual(["transparency", "transparency run 4"]);
    const b = targets();
    await openFromOverview("transparency", null, b.t);
    expect(b.calls).toEqual(["transparency"]);
  });

  test("an Evidence run shown to the reviewer before opens on the machine's side", async () => {
    const a = targets({ shown: seen });
    await openFromOverview("evidence", 7, a.t);
    expect(a.calls).toEqual(["evidence", "evidence run 7", "machine side"]);
  });

  test("a run never shown, one that failed to open, or the reviewer prompt leaves the choice", async () => {
    const never = targets({ shown: { ...run, first_shown_at: null } });
    await openFromOverview("evidence", 7, never.t);
    expect(never.calls).toEqual(["evidence", "evidence run 7"]);
    const failed = targets({ shown: seen, opened: false });
    await openFromOverview("evidence", 7, failed.t);
    expect(failed.calls).toEqual(["evidence", "evidence run 7"]);
    const pending = targets({ shown: seen, pending: true });
    await openFromOverview("evidence", 7, pending.t);
    expect(pending.calls).toEqual(["evidence"]);
    const none = targets({ shown: seen });
    await openFromOverview("evidence", null, none.t);
    expect(none.calls).toEqual(["evidence"]);
  });
});

describe("the transparency axis", () => {
  const stored = fixture.transparency_run_rechecked as TransparencyRunView;
  /**
   * The fixture's run with every re-check done, so complete, and every claim's quote found: one
   * commercial funder and one declared conflict.
   */
  const done: TransparencyRunView = {
    ...stored,
    status: "complete",
    statements: stored.statements.map((s) => ({ ...s, recheck_owed: false, unbacked: false })),
  };
  /** Model `model`'s entry: `run` valued `value`. */
  const entry = (model: string, value: AxisValue, run: TransparencyRunView = done): OverviewTransparency => ({
    value,
    run: { ...run, model },
  });
  const share: AxisValue = { kind: "share", share: 0.8 };
  /** A run shape of `model`. */
  const shape = (model: string): OverviewShape => ({
    source: { kind: "run", run_id: 9, model, earlier_rules: false, complete: true },
    values: [],
  });
  const reference: OverviewShape = { source: { kind: "reference" }, values: [] };
  /** A view with `transparency` and `notes`, and no radar. */
  const view = (transparency: OverviewTransparency[], notes: OverviewNote[] = []): OverviewView => ({
    canonical_id: 1,
    blind: true,
    withheld: false,
    hidden: [],
    radars: [],
    notes,
    retraction: WAITING,
    transparency,
  });
  /** A radar of `tab` drawing a run shape per model of `models`. */
  const radar = (models: string[], tab: "evidence" | "prisma" = "evidence"): OverviewRadar => ({
    tab: { kind: tab },
    outcome: null,
    axes: [],
    shapes: [reference, ...models.map(shape)],
  });

  test("a complete run reads its percentage and the ties the tab words", () => {
    expect(transparencyWords(entry("a:m", share))).toBe("80 % · Industry ties: Acme Pharma; A. Smith: fees from Acme");
    const none = { ...done, industry_ties: [], funders: [], conflicts: [] };
    expect(transparencyWords(entry("a:m", share, none))).toBe("80 % · No industry ties declared");
    expect(transparencyWords(entry("a:m", share, { ...none, earlier_rules: true }))).toBe(
      "80 % · No industry ties declared · made with an earlier prompt",
    );
  });

  test("claims whose quote was not found are counted beside the percentage", () => {
    // Such a claim counts as not reported, so the percentage alone would read as poor disclosure.
    const unbacked = { ...done, statements: done.statements.map((s, i) => ({ ...s, unbacked: i < 2 })) };
    expect(transparencyWords(entry("a:m", share, unbacked))).toBe(
      "80 % · 2 of its claims could not be checked against the paper · Industry ties: Acme Pharma; A. Smith: fees from Acme",
    );
    // No percentage, no count: the count explains a share only.
    expect(transparencyWords(entry("a:m", { kind: "unreadable", value: "maybe" }, unbacked))).toBe("Unreadable: maybe");
  });

  test("a gap says why: the run is not complete, or holds a judgement the scale does not know", () => {
    expect(transparencyWords(entry("a:m", gap, stored))).toBe("Run not complete");
    const failed = { label: "Re-check: Funding", error_kind: "llm", error_message: "timed out" };
    expect(transparencyWords(entry("a:m", gap, { ...stored, failed_steps: [failed] }))).toBe(
      "Run not complete: a step failed",
    );
    // Continue refuses an earlier prompt's run, so the reader is told a new run is the way on.
    expect(transparencyWords(entry("a:m", gap, { ...stored, earlier_rules: true }))).toBe(
      "Run not complete · made with an earlier prompt",
    );
    expect(transparencyWords(entry("a:m", { kind: "unreadable", value: "maybe" }))).toBe("Unreadable: maybe");
    expect(transparencyWords(entry("a:m", gap))).toBe("Not assessed");
  });

  test("a cell is its model's run, or the reason there is none", () => {
    const unreadable: OverviewNote = { kind: "transparency_unreadable", model: "b:m", error: "bad row" };
    const v = view([entry("a:m", share)], [unreadable]);
    expect(transparencyEntry(v, shape("a:m"))?.run.model).toBe("a:m");
    expect(transparencyCell(v, shape("a:m"))).toBe(transparencyWords(v.transparency[0]));
    expect(transparencyEntry(v, shape("b:m"))).toBeNull();
    expect(transparencyCell(v, shape("b:m"))).toBe("Run cannot be read");
    expect(transparencyCell(v, shape("c:m"))).toBe("No transparency run on this version of the text");
    expect(transparencyEntry(v, reference)).toBeNull();
    expect(transparencyCell(v, reference)).toBe("Not assessed");
  });

  test("a run with no shape on a radar is listed under it, and every run when there is no radar", () => {
    const v = view([entry("a:m", share), entry("b:m", gap, stored)]);
    expect(undrawnTransparency(v, radar(["a:m"]))).toEqual(["Transparency, b:m: Run not complete"]);
    expect(undrawnTransparency(v, radar(["a:m", "b:m"]))).toEqual([]);
    expect(undrawnTransparency(v, null)).toEqual([
      "Transparency, a:m: 80 % · Industry ties: Acme Pharma; A. Smith: fees from Acme",
      "Transparency, b:m: Run not complete",
    ]);
  });

  test("its click opens the Transparency tab, on the run when one of the radar's models has one", () => {
    const one = view([entry("a:m", share, { ...done, id: 5 }), entry("b:m", share, { ...done, id: 6 })]);
    expect(axisTarget(one, radar(["a:m"]), "transparency")).toEqual({ tab: "transparency", runId: 5 });
    expect(axisTarget(one, radar(["a:m", "b:m"]), "transparency")).toEqual({ tab: "transparency", runId: null });
    expect(axisTarget(one, radar(["c:m"]), "transparency")).toEqual({ tab: "transparency", runId: null });
  });

  test("any other axis opens the radar's own tab, and retraction nothing", () => {
    const v = view([entry("a:m", share)]);
    expect(axisTarget(v, radar(["a:m"], "prisma"), "methods")).toEqual({ tab: "prisma", runId: 9 });
    expect(axisTarget(v, radar(["a:m", "b:m"]), "D2")).toEqual({ tab: "evidence", runId: null });
    expect(axisTarget(v, radar(["a:m"]), "retraction")).toBeNull();
  });
});

describe("the retraction axis", () => {
  const judged = (
    status: "retracted" | "concern" | "clear" | "unchecked",
    deciding: RetractionEvidence | null,
    unanswered: Unanswered[],
  ): RetractionView => ({
    value: gap,
    state: { kind: "judged", status, deciding, unanswered },
    data_as_of: "2026-12-08",
    check_due: false,
  });

  test("waiting and no email are said, with no verdict", () => {
    expect(retractionLine(WAITING)).toBe("Waiting for the Retraction Watch database to download…");
    expect(retractionLine({ ...WAITING, state: { kind: "no_email" } })).toBe(
      "Set a contact email in Settings to check retractions",
    );
  });

  test("a verdict names what decided it and the data's date", () => {
    const line = retractionLine(
      judged(
        "retracted",
        {
          source: "retraction_watch_export",
          kind: "retraction",
          date: "2021-03-04",
          notice_doi: "10.9/n0",
          record_id: "1",
          raw_kind: "Retraction",
        },
        [],
      ),
    );
    expect(line).toContain("Retracted");
    expect(line).toContain("Retraction Watch");
    expect(line).toContain("2021-03-04");
    expect(line).toContain("Retraction Watch data as of 2026-12-08");
  });

  test("an unchecked paper names each lookup that did not answer", () => {
    const line = retractionLine(
      judged("unchecked", null, [
        { kind: "no_doi" },
        { kind: "crossref_unreachable", why: "timed out" },
        { kind: "no_email" },
        { kind: "label_not_looked_up" },
      ]),
    );
    expect(line).toContain("PubMed's label not looked up yet");
    expect(line).toContain("Not checked");
    expect(line).toContain("set a contact email in Settings so Crossref can be asked");
    expect(line).toContain("no DOI");
    expect(line).toContain("Crossref could not be reached: timed out");
  });

  test("its axis and values have words, and it opens no tab", () => {
    const axis = { key: "retraction", scale: { kind: "categories" as const, categories: ["retracted", "concern", "clear"] } };
    expect(axisLabel("retraction")).toBe("Retraction");
    expect(valueLabel(axis, cat("retracted"))).toBe("Retracted");
    expect(valueLabel(axis, cat("concern"))).toBe("Expression of concern");
    expect(valueLabel(axis, cat("clear"))).toBe("Clear");
    expect(opensTab("retraction")).toBe(false);
    expect(opensTab("D1")).toBe(true);
  });

  test("the status line says a failed download and its problems, else nothing", () => {
    expect(retractionStatusLine({ error: "x", problems: [] })).toBe("The Retraction Watch database: x");
    expect(retractionStatusLine({ error: "x", problems: ["p"] })).toBe("The Retraction Watch database: x; p");
    expect(retractionStatusLine({ error: null, problems: ["p"] })).toBe("The Retraction Watch database: p");
    expect(retractionStatusLine({ error: null, problems: [] })).toBeNull();
  });

  test("checks_once_per_mount: a due check is asked once, never again on the reload after it", () => {
    const due = { ...WAITING, check_due: true };
    const view = { ...fixture.overview_view, radars: [], retraction: due } as unknown as OverviewView;
    expect(shouldCheck(view, false)).toBe(true);
    expect(shouldCheck(view, true)).toBe(false);
    expect(shouldCheck({ ...view, retraction: WAITING }, false)).toBe(false);
  });
});
