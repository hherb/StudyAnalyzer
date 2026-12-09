# Transparency, step 3: the Overview axis: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A `transparency` axis on every Overview radar: each model's shape takes the disclosure completeness of that model's newest transparency run on the paper's current text. The table gives the percentage and the industry ties in words, and a click opens the Transparency tab on that run.

**Architecture:** No new module and no migration.
- `overview.rs` gets the axis and the pure value. PRISMA's share rule is pulled out of `prisma_values` and used for both.
- `overview_view.rs` reads each model's newest transparency run on the latest text into `OverviewView.transparency`, and adds the axis and each shape's value beside the retraction axis.
- The frontend words the cells and the line of runs that have no shape (`overview.ts`), draws them (`OverviewTab.svelte`) and opens the Transparency tab (`Interrogator.svelte`).

**Tech Stack:** Rust (studyanalyzer-core, Tauri 2), Svelte 5 + TypeScript, vitest. bmlib stays pinned at `7dbc50da`.

**Spec:** `docs/superpowers/specs/2026-12-09-transparency-design.md`, §6 (cited as §6). Read it, then `docs/DECISIONS.md` (*Overview*, *Overview: retraction status*, *Transparency*).

## Global Constraints

- CLAUDE.md's coding rules: every item has a doc comment, no magic numbers, every outward-facing item is tested, every error is handled, logged and reported in words.
- **A gap is never a zero** (§3, §6): no run, a run not complete, or a judgement the scale does not know has no point on the axis.
- **No fallback to an older run** (§6): a model's newest run on the current text is the only one read.
- **Transparency never makes a shape** (§6): it adds a value to shapes already drawn. A hidden or withheld model stays undrawn.
- **No blinding** (§5): a transparency run is never hidden, and showing it records nothing.
- Values: `reported` 1, `partly_reported` `PARTLY_REPORTED_CREDIT` (½), `not_reported` 0; `not_applicable` leaves the denominator.
- Gates (CLAUDE.md § Gates) pass before each commit.

## Builder's calls (recorded in DECISIONS)

- **The axis order**: `transparency`, then `retraction`, which stays last on every radar.
- **The Overview carries the run whole**: `OverviewView.transparency` holds, per model, the axis value and the tab's own `TransparencyRunView`. The frontend words the ties with the tab's `tiesLine`, so the two never disagree.
- **`reported_elsewhere` is unreadable on this axis.** bmlib refuses it in a transparency reply, so a stored one is damage. On a PRISMA axis it still leaves the denominator.
- **A run that cannot be read is a note** (`OverviewNote::TransparencyUnreadable`), with no entry and no value. The model's older runs are not read instead.
- **Clicks**: a cell of the transparency row opens that model's run. The axis label and the row's heading open the Transparency tab, on the run when exactly one of the radar's models has one.
- **The line of runs with no shape** stands under each radar, and once on its own when there is no radar. It is plain text.

## Review Focus

1. **A newest run not complete beside an older complete one** is a gap, never the older run's value (`the_newest_transparency_run_alone_counts`).
2. **A blind reviewer's hidden model** keeps no shape, and its transparency run is still listed (`transparency_never_makes_a_shape`).
3. **A model with an Evidence shape and no transparency run** has a gap, and its cell says there is no run (`transparency_adds_a_value_to_drawn_shapes`, `transparencyCell`).
4. **A damaged newest run** is a note and the other models' values still show (`an_unreadable_transparency_run_is_a_note`).
5. **A stored `reported_elsewhere`** is *Unreadable*, not a share (`transparency_shares`).

---

### Task 1: The axis and its value (core, pure)

**Files:** Modify `crates/studyanalyzer-core/src/overview.rs` and `config.rs` (the doc of `PARTLY_REPORTED_CREDIT` names both uses).

- [ ] `pub const TRANSPARENCY_KEY: &str = "transparency"` and `pub fn transparency_axis() -> AxisSpec` (`AxisScale::Share`).
- [ ] `fn share(judgements: impl Iterator<Item = Option<&str>>, left_out: &[&str], what: &str) -> AxisValue`: the body of `prisma_values`' loop. A judgement in `left_out` leaves the denominator. An unknown one is `Unreadable` (the first, logged with `what`), even beside one not assessed. A `None`, or no applicable judgement, is `NotAssessed`.
- [ ] `prisma_values` calls it with `["not_applicable", "reported_elsewhere"]`.
- [ ] `pub fn transparency_value(run: &TransparencyRunView) -> AxisValue`: `NotAssessed` unless the run is complete, else `share` of its five statements with `["not_applicable"]`.
- [ ] Tests:
  - `transparency_shares`: reported, partly reported, not reported, reported, not applicable gives `Share { share: 0.625 }`; an incomplete run is `NotAssessed`; a `reported_elsewhere` and an unknown word are `Unreadable`; a statement with no judgement is `NotAssessed`.
  - `axes_are_in_order` also pins `transparency_axis()`.
  - The PRISMA tests pass unchanged.

### Task 2: The view (core)

**Files:** Modify `crates/studyanalyzer-core/src/overview_view.rs`.

- [ ] `pub struct OverviewTransparency { pub value: AxisValue, pub run: TransparencyRunView }`.
- [ ] `OverviewNote::TransparencyUnreadable { model: String, error: String }`.
- [ ] `OverviewView.transparency: Vec<OverviewTransparency>`, sorted by model.
- [ ] `fn transparency_entries(db, paper, canonical_id, notes) -> Result<Vec<OverviewTransparency>, StoreError>`: from `transparency_store::runs` (newest first), the first run of each model on `canonical_id`, read with `transparency_run_view`. Damage (`damage`) is logged and noted. It is called in `read_view` after the radars are built, so no redraw clears its notes.
- [ ] `overview_view` pushes `transparency_axis()` then `retraction_axis()` on every radar. Each run shape takes its model's entry value, or `NotAssessed`; the reference takes `NotAssessed`.
- [ ] Tests (stored runs through `transparency_store::tests::{judged, reply}`):
  - `transparency_adds_a_value_to_drawn_shapes`: `m1` has an Evidence run and a complete transparency run, `m2` an Evidence run only. `m1`'s second-last value is the share, `m2`'s is `NotAssessed`, and the axes end `transparency`, `retraction`.
  - `the_newest_transparency_run_alone_counts`: an older complete run and a newer incomplete one of the same model, and a complete run on an older text. One entry, the newer run's, valued `NotAssessed`.
  - `transparency_never_makes_a_shape`: a blind reviewer, `m1` judged and hidden, with a transparency run. No shape, `hidden == ["m1"]`, one entry. A paper with a transparency run only has no radar and one entry.
  - `an_unreadable_transparency_run_is_a_note`: a reply damaged in SQL gives the note and no entry, and another model's entry stays.
  - `every_radar_has_the_retraction_axis_last` passes unchanged.

### Task 3: Tauri's contract

**Files:** Modify `src-tauri/src/contract.rs` and `src/lib/fixtures/ipc_contract.json` (rewritten with `UPDATE_CONTRACT`).

- [ ] `overview_fixture` gets one entry (the fixture's re-checked transparency run, valued by `transparency_value`) and the `TransparencyUnreadable` note. Every radar's axes and values keep their hand-made shape.

### Task 4: The frontend

**Files:** Modify `src/lib/api.ts`, `src/lib/overview.ts` (with `overview.test.ts`), `src/lib/contract.test.ts`, `src/components/OverviewTab.svelte` and `src/components/Interrogator.svelte`.

- [ ] `api.ts`: `OverviewTransparency { value: AxisValue; run: TransparencyRunView }`, `OverviewView.transparency`, the note `{ kind: "transparency_unreadable"; model; error }`, and `OverviewTarget = RadarTab["kind"] | "transparency"`.
- [ ] `overview.ts`:
  - `AXIS_LABELS.transparency = "Transparency"`.
  - `noteLine`: *‹model›'s Transparency run cannot be read: ‹error›*.
  - `transparencyWords(t: OverviewTransparency): string`: a share reads *80 % · ‹tiesLine›*, with *· made with an earlier prompt* when so. A gap on a run not complete reads *Run not complete*. Any other value reads as `valueLabel` gives it.
  - `transparencyCell(view, shape): string`: the reference reads *Not assessed*. A model with an entry reads `transparencyWords`. One with a `transparency_unreadable` note reads *Run cannot be read*. Any other reads *No transparency run*.
  - `transparencyEntry(view, shape): OverviewTransparency | null`, for the cell's click.
  - `undrawnTransparency(view, radar: OverviewRadar | null): string[]`: *Transparency, ‹model›: ‹transparencyWords›* for each entry whose model has no run shape on `radar` (every entry for `null`).
  - `axisTarget(view, radar, key): { tab: OverviewTarget; runId: number | null } | null`: `null` for retraction. For transparency, the run of the only entry among the radar's run shapes' models, else no run. Any other key gives the radar's tab and `runToOpen`.
  - `openFromOverview` takes an `OverviewTarget`; `OverviewTargets` gets `openTransparency` and `openTransparencyRun`.
  - `nothingToShow` also needs no transparency entry.
- [ ] `OverviewTab.svelte`: the transparency row's cells use `transparencyCell`, a button when the shape has an entry. The label and row clicks go through `axisTarget`. `undrawnTransparency` shows under each radar, and once when there is no radar. The empty note names the Transparency tab too.
- [ ] `Interrogator.svelte`: `openTransparency` returns its promise, and `openFromOverview` passes the two new targets.
- [ ] vitest: `transparencyWords` (a share with ties, with none, an earlier prompt, not complete, unreadable), `transparencyCell` (the four cases), `undrawnTransparency` (a radar, `null`), `axisTarget` (the three kinds of key; one and two entries), `openFromOverview("transparency", …)`, `nothingToShow`, the note's line, and the contract's keys and tags.

### Task 5: Docs

- [ ] DECISIONS: *Overview: transparency (plan 3)* with the builder's calls above.
- [ ] HANDOVER: the tab and the axis as merged or on this branch, next, the hand check, the test counts. ROADMAP: step 3 built.
- [ ] This plan's *Changed while building*.

## Changed while building

- **Tasks 1 to 4 are one commit.** The contract fixture, `api.ts` and the
  type test change together, so no gate passes between them.
- **`transparency_of(entries, source)`** (core) gives a shape its value;
  the reference's gap is tested on it.
- **`TRANSPARENCY_KEY` is exported** from `overview.ts` for the tab's row.
- **The contract's entry is a run not complete** (the fixture's re-checked
  run still owes four re-checks), so its value is a gap. The share's shape
  is pinned by the PRISMA radar's values.
- **No migration and no new command**: the axis rides on `overview`.
- Tests at head: core 948 passed and 1 ignored, src-tauri 126, vitest 393.
- **`transparency_never_makes_a_shape` stores two runs** (`m1`, `m2`) and
  checks two entries, sorted by model, not Task 2's one.
- **From the review (PR #196)**: nothing Critical or Important.
  `transparency_adds_a_value_to_drawn_shapes` now also checks that only
  the Evidence runs are marked shown. Left to issue #197: `RunTab.open`
  returns while a first load runs, so a run opened from the Overview then
  can be replaced by the newest run (older than this plan; PRISMA has it),
  and a complete run with a gap reads only *Not assessed*.
- **From the final review (PR #196)**: nothing Critical or Important.
  - `transparencyWords` counts the claims whose quote was not found
    (*N of its claims could not be checked against the paper*). A run not
    complete says when a step failed and keeps *made with an earlier
    prompt*.
  - `OverviewTransparency::of(run)` is the one way an entry is made, and
    its fields are private.
  - The contract fixture holds the two paper-level axes
    (`overview_paper_axes`), and `contract.test.ts` checks the frontend's
    keys against them.
  - `openFromOverview` no longer compiles with a target it has no branch
    for.
  - Five tests were made to fail when their rule breaks (each was tried):
    a model whose only run is on the older text has no entry, an older
    run never stands in for an unreadable newest one, the entries are
    listed while the Evidence runs are withheld, the unreadable note
    outlives the second drawing (`marking_on_this_open_draws_the_rest_too`),
    and the sort by model.
  - Left to issue #198: a done re-check without its statement falls back
    with a log line only, a run with no step rows reads as complete, and
    the wording for a model whose only run is on an earlier version of
    the text.
