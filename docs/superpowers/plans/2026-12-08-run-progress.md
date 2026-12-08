# A progress bar for every run: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every running run shows a status bar (bar, steps done of planned,
start time, elapsed, about how long is left) in its own tab, and the Overview
shows the bars of the runs that feed it.

**Architecture:** Rust adds `done` and `total` to `EvidenceEvent::Step`; all
timing lives in the frontend. A small `RunClock` (Svelte state) on each tab
controller notes the start and the latest count; pure functions in
`src/lib/runStatus.svelte.ts` turn it into words; one `RunStatus.svelte`
component draws it everywhere.

**Tech Stack:** Rust (studyanalyzer-core, src-tauri), Svelte 5 + TypeScript,
vitest.

**Spec:** [docs/superpowers/specs/2026-12-08-run-progress-design.md](../specs/2026-12-08-run-progress-design.md)

## Changed while building

The spec and the tasks below are the plan as written; the code differs as
follows.

- The Evidence counts come from a new `evidence_store::step_progress`, whose
  total is `None` until RoB 2 is planned; `appraisal_view::step_counts` stays
  where it was, unchanged (spec §4.2, §6).
- The estimate is timed to when the count last moved (`RunClock`'s
  `movedAt`), not to now, so it holds still while a step runs (spec §4.3).
  Below a minute it reads *under a minute left*, with no *about*.
- The pure functions and `RunClock` live in `src/lib/runStatus.svelte.ts`
  (it holds `$state`), not `runStatus.ts` (spec §4.3).
- `Interrogator` passes the Overview `OverviewRun`s (`{ name, clock, note }`);
  the counts and start are inside the `RunClock` (spec §4.4).

## Global Constraints

- A blinded appraisal's bar shows counts and times only, never a step's label
  (DECISIONS: the machine's progress reaches the tab only as
  `Progress { done, total }`).
- No estimate before a step has finished in this call; every estimate reads
  *about*; whole minutes, *under a minute* below one.
- A *Continue* is a new start: times and the estimate count this call only.
- No magic numbers: the tick (1000 ms) and the names shown are constants in
  `runStatus.svelte.ts`.
- Every exported function has a doc comment and a unit test (house rules 3, 5).
- Gates (CLAUDE.md) pass before every commit; the IPC fixture is rewritten with
  `UPDATE_CONTRACT=1 cargo test -p studyanalyzer contract` and its diff read.

## Review Focus

1. **A total that grows mid-run** (Evidence plans RoB 2 after step 2; PRISMA
   adds halves and re-checks): the bar never goes past full and the estimate
   just recomputes. Test in Task 2 (`remainingMs` with a larger total).
2. **A Continue on a half-done run:** the first event already has `done > 0`;
   no estimate until one more step finishes, and it counts only this call's
   steps. Test in Task 2 (`RunClock` with a first count of 7 of 17).
3. **Condensing events between steps** replace `progress` but carry no count:
   the bar keeps the last count. Test in Task 3 (RunTab keeps the count across
   a count-less event).
4. **A run that ends** (done, failed or stopped): the clock is cleared so the
   next run starts fresh, and the Overview loads again. Tests in Task 3
   (cleared after a failure) and Task 5 (`anyEnded`).
5. **Two runs at once** (PRISMA and Evidence): the Overview shows both, each
   under its own name. Test in Task 5 (`overviewRuns` with both running).

---

### Task 1: Evidence step events carry their counts

**Files:**
- Modify: `crates/studyanalyzer-core/src/evidence.rs` (enum at ~85, emit at
  ~826, tests at ~1972-2000)
- Modify: `crates/studyanalyzer-core/src/evidence_store.rs` (beside
  `pending_steps`, ~517)
- Modify: `crates/studyanalyzer-core/src/appraisal_view.rs:1199`,
  `src-tauri/src/appraisal_commands.rs:1001` (constructions of the variant)
- Modify: `src-tauri/src/contract.rs:1397`, `src/lib/fixtures/ipc_contract.json`
- Modify: `src/lib/api.ts:951`, `src/lib/contract.test.ts` (~225, ~387, ~546),
  `src/lib/evidence.test.ts:215,225`

**Interfaces:**
- Produces (Rust): `EvidenceEvent::Step { label: String, done: usize, total: Option<usize> }`;
  `pub fn step_progress(db: &mut dyn Db, run_id: i64) -> Result<(usize, Option<usize>), StoreError>`
  in `evidence_store`.
- Produces (TS): `| { kind: "step"; label: string; done: number; total: number | null }`.

- [ ] **Step 1: Write the failing test** in `evidence_store`'s tests:
  `step_progress_counts_done_and_knows_the_plan_once_rob2_is_planned`. A fresh
  unpaired run: `(0, None)`. After its design is saved: `(1, None)`. After its
  outcomes are saved with 2 outcomes: `(2, Some(2 + plan_rob2(2).len()))`. A
  failed step counts in the total, not in done.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core step_progress`; expect
  a compile failure (no `step_progress`).
- [ ] **Step 3: Implement `step_progress`** over the private `steps()`: done is
  the steps with `StepStatus::Done`; total is `Some(steps.len())` once any step
  is `EvidenceStep::Rob2(_)`, else `None` (before RoB 2 is planned only the
  design and outcomes steps exist; a run whose design ends it sends no further
  event). Doc comment says so.
- [ ] **Step 4: Add `done` and `total` to `EvidenceEvent::Step`** (doc each
  field: steps done before this one; steps planned, `None` until RoB 2 is
  planned). In `drive`, read `step_progress(ctx.db, run_id)?` just before the
  emit and send it. Fix every construction and match (`rg "EvidenceEvent::Step"`);
  the test at ~1972 matches `Step { label, .. }`; add to it that the events'
  `(done, total)` are `(0, None)`, `(1, None)`, then `(2, Some(n))` rising by
  one per step to `(n - 1, Some(n))`, with `n` the stored plan's length.
  `appraisal_event` keeps matching `Step { .. }`.
- [ ] **Step 5: Contract.** In `contract.rs` set `evidence_step` to
  `done: 0, total: None` and add `evidence_step_planned`
  (`label: "Outcome 1 of 2: D3, missing outcome data", done: 5, total: Some(17)`).
  Update `api.ts`; in `contract.test.ts` add the new key to the `SameKeys` row,
  the fixture list (~387) and the kinds check (~546). Update the two
  `evidence.test.ts` events with `done`/`total`.
- [ ] **Step 6: Run** `UPDATE_CONTRACT=1 cargo test -p studyanalyzer contract`,
  read the fixture diff (only the step entries change), then the full gates.
  Expected: all green.
- [ ] **Step 7: Commit** `feat(evidence): step events carry steps done and planned`.

### Task 2: The run's clock and its words

**Files:**
- Create: `src/lib/runStatus.svelte.ts`, `src/lib/runStatus.test.ts`

**Interfaces:**
- Produces:
  - `type RunCount = { done: number; total: number | null }`
  - `const TICK_MS = 1000`
  - `class RunClock` with `$state` fields `startedAt: number | null`,
    `count: RunCount | null`, a private `baseDone: number | null`, and
    `begin(now: number): void`, `see(count: RunCount | null): void`,
    `end(): void`, `remaining(now: number): number | null`
  - `remainingMs(count: RunCount | null, baseDone: number | null, elapsedMs: number): number | null`
  - `countLine(count: RunCount | null): string | null`
  - `fraction(count: RunCount | null): { value: number; max: number } | null`
  - `timeLine(startedAt: number, now: number, remaining: number | null): string`
  - `evidenceCount(e: EvidenceEvent): RunCount | null`,
    `prismaCount(e: PrismaEvent): RunCount | null`,
    `appraisalCount(e: AppraisalEvent): RunCount`

- [ ] **Step 1: Write the failing tests** (times built with
  `new Date(2026, 11, 8, 14, 2).getTime()`, so local):
  - `remainingMs`: `null` with no count, a `null` total, or no step finished in
    this call (`done === baseDone`); `({done: 3, total: 10}, 1, 120_000)` is
    `420_000` (60 s a step, 7 left); a grown total `({done: 3, total: 20}, 1, 120_000)`
    is `1_020_000`; `done >= total` is `0`.
  - `countLine`: `{5, 17}` → `"5 of 17 steps"`; `{1, null}` → `"Step 2"`;
    `null` → `null`.
  - `fraction`: `{5, 17}` → `{value: 5, max: 17}`; `{18, 17}` →
    `{value: 17, max: 17}`; a `null` total or count → `null` (indeterminate).
  - `timeLine(start, start + 30_000, null)` → `"Started 14:02 · under a minute so far"`;
    `timeLine(start, start + 7 * 60_000, 16 * 60_000)` →
    `"Started 14:02 · 7 min so far · about 16 min left"`;
    remaining `20_000` ends `"· under a minute left"` (no *about* below a
    minute).
  - `evidenceCount`: a step event → its `{done, total}`; `condensing`,
    `condensed`, `other` → `null`. `prismaCount`: `part {index: 3, of: 9}` →
    `{done: 2, total: 9}`; others `null`. `appraisalCount` → `{done, total}`.
  - `RunClock`: after `begin(t)`, `startedAt === t` and `count === null`;
    `see({7, 17})` then `remaining(t + 60_000)` is `null` (a Continue: nothing
    finished in this call); `see({8, 17})` then `remaining(t + 60_000)` is
    `540_000`; `see(null)` keeps the count; `end()` clears `startedAt` and
    `count`, and a later `begin` takes its first count as the new base.
- [ ] **Step 2: Run** `pnpm exec vitest run src/lib/runStatus.test.ts`; expect
  failure (no module).
- [ ] **Step 3: Implement.** Clock time is `HH:MM` from `getHours`/`getMinutes`,
  zero-padded. Minutes are `Math.round(ms / 60_000)`; below 60 s the words are
  *under a minute*. `baseDone` is taken from the first count `see` gets after
  `begin`.
- [ ] **Step 4: Run** the test file, then `pnpm run check:web`. Expected: pass.
- [ ] **Step 5: Commit** `feat(web): a run's clock, count and estimate`.

### Task 3: The tab controllers keep a clock

**Files:**
- Modify: `src/lib/runTab.svelte.ts` (options ~8-37, fields ~63, `run` ~171-201)
- Modify: `src/lib/appraisalTab.svelte.ts` (fields ~74, `run` ~359-385)
- Modify: `src/lib/runTab.test.ts`, `src/lib/appraisalTab.test.ts`
- Modify: `src/components/Interrogator.svelte:158,168` (pass `countOf`)

**Interfaces:**
- Consumes: `RunClock`, `RunCount`, `evidenceCount`, `prismaCount`,
  `appraisalCount` (Task 2).
- Produces: `RunTabOptions.countOf?: (event: E) => RunCount | null` (PICO
  omits it); `RunTab.clock: RunClock`; `AppraisalTab.clock: RunClock`.

- [ ] **Step 1: Write the failing tests.** In `runTab.test.ts`: with
  `countOf: (e) => e === "step" ? {done: 1, total: 4} : null`, a run whose
  `start` sends `"step"` then `"condensing"` has `t.clock.count` equal to
  `{done: 1, total: 4}` and `t.clock.startedAt` a number while it runs; after
  it resolves, and after one that rejects, `startedAt` and `count` are `null`.
  Without `countOf`, `count` stays `null` and `startedAt` is set. In
  `appraisalTab.test.ts`, extend the progress test (~69): while it runs
  `t.clock.count` is `{done: 4, total: 13}`; after, `null`.
- [ ] **Step 2: Run** both files; expect failures.
- [ ] **Step 3: Implement.** Each controller gets `readonly clock = new RunClock()`;
  `clock.begin(Date.now())` where `running` turns true, `clock.see(...)`
  beside each `progress = event` (same guards), `clock.end()` in the `finally`.
  Interrogator passes `countOf: prismaCount` and `countOf: evidenceCount`.
- [ ] **Step 4: Run** `pnpm run test:web` and `pnpm run check:web`. Expected:
  pass.
- [ ] **Step 5: Commit** `feat(web): the run tabs keep a clock`.

### Task 4: The status bar in each tab

**Files:**
- Create: `src/components/RunStatus.svelte`
- Modify: `src/components/PicoTab.svelte:100-106`, `PrismaTab.svelte:154-159`,
  `EvidenceTab.svelte:277-282` and its `AppraisalPane` props (~226),
  `AppraisalPane.svelte:142-149`, `Interrogator.svelte` (pass `clock`)
- Modify: `src/lib/appraisal.ts:131` (export `MACHINE`)

**Interfaces:**
- Consumes: `RunClock`, `countLine`, `fraction`, `timeLine`, `TICK_MS`.
- Produces: `RunStatus.svelte` with props
  `{ clock: RunClock; heading?: string; note?: string | null; stopping?: boolean; onstop?: () => void }`.

- [ ] **Step 1: Build `RunStatus.svelte`.** Doc comment at the top as the other
  components have. A `now` state ticked every `TICK_MS` by an `$effect` that
  clears its interval. Renders, in a block with `aria-live="polite"`: the
  heading (if any, as a small caps label); a `<progress>` with `value`/`max`
  from `fraction` (both left out when it is `null`, so it is indeterminate,
  styled as `EmbedderDownload`'s) and `countLine` beside it; the `note` (if
  any); `timeLine(clock.startedAt, now, clock.remaining(now))` and, when
  `onstop` is given, *Stop* (disabled while `stopping`). Nothing renders while
  `clock.startedAt` is `null`.
- [ ] **Step 2: Wire it.** PICO, PRISMA, Evidence: replace the `.status` block
  with `<RunStatus clock={…} note={runningNote(progress, stopping)} {stopping} {onstop} />`,
  each tab taking a new `clock: RunClock` prop from Interrogator (`pico.clock`,
  `prisma.clock`, `evidence.clock`); drop the now unused `.status` CSS.
  `AppraisalPane` takes `clock` (from `EvidenceTab`'s `appraisal.clock`); while
  `running` it shows `<RunStatus clock={clock} />` (no heading, no note: the
  pane is the machine's) in place of the `machineLine` paragraph, which stays
  when not running; its own *Stop* stays in `.actions`.
- [ ] **Step 3: Run** `pnpm run check:web`, `pnpm run test:web`,
  `pnpm exec vite build`. Expected: pass, no unused-CSS warnings.
- [ ] **Step 4: Look at it** (the `run` skill): start a PRISMA or Evidence run,
  see the bar fill and the times move; switch tabs and back.
- [ ] **Step 5: Commit** `feat(web): a status bar in every run's tab`.

### Task 5: The Overview shows the runs going

**Files:**
- Modify: `src/lib/runStatus.svelte.ts`, `src/lib/runStatus.test.ts`
- Modify: `src/components/OverviewTab.svelte`, `src/components/Interrogator.svelte:629`

**Interfaces:**
- Consumes: `RunClock`, `MACHINE` (appraisal.ts), `runningNote` of
  `evidence.ts` and `prisma.ts`.
- Produces:
  - `const RUN_NAMES = { evidence: "Evidence weight", prisma: "PRISMA 2020" }`
  - `type OverviewRun = { name: string; clock: RunClock; note: string | null }`
  - `type Going<E> = { running: boolean; stopping: boolean; progress: E | null; clock: RunClock }`
  - `overviewRuns(evidence: Going<EvidenceEvent>, appraisal: Going<AppraisalEvent>, prisma: Going<PrismaEvent>): OverviewRun[]`
  - `anyEnded(before: readonly string[], now: readonly string[]): boolean`
- [ ] **Step 1: Write the failing tests.** `overviewRuns` with none running →
  `[]`; with Evidence and PRISMA running → two entries, named by `RUN_NAMES`,
  their notes the tabs' `runningNote`s; with the appraisal running → one entry
  named `MACHINE` with `note: null`. `anyEnded(["a","b"], ["b"])` → true;
  `(["a"], ["a","b"])` → false; `([], [])` → false.
- [ ] **Step 2: Run** the test file; expect failure.
- [ ] **Step 3: Implement** both, then give `OverviewTab` a `runs: OverviewRun[]`
  prop, drawn above the retraction line as one `RunStatus` each (`heading=name`,
  `note`, no `onstop`), and an `$effect` that keeps the previous names and calls
  `load(revealed)` when `anyEnded`. Interrogator passes
  `runs={overviewRuns(evidence, appraisal, prisma)}` (a `$derived`).
- [ ] **Step 4: Run** the gates; look at it: start an Evidence run, open the
  Overview, see its bar, and the radar reload when it ends.
- [ ] **Step 5: Commit** `feat(overview): the bars of the runs going`.

### Task 6: Docs

**Files:**
- Modify: `docs/DECISIONS.md`, `HANDOVER.md`, the spec's status line

- [ ] **Step 1:** DECISIONS gets a short *Run progress* entry: timing is the
  frontend's (`RunClock`), the estimate's rule, `EvidenceEvent::Step`'s
  `done`/`total` (`None` until RoB 2 is planned), the blinded bar's counts-only
  rule. HANDOVER's state and any test counts it cites are updated (grep for the
  old numbers). The spec's status says *built (plan 2026-12-08-run-progress.md)*.
- [ ] **Step 2:** Run the full gates; commit `docs: run progress`.
