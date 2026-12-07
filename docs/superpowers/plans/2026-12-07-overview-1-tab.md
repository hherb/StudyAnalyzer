# The Overview tab (step 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An Overview tab that draws a radar of every stored assessment of a paper (Evidence weight per primary outcome, PRISMA 2020 per section), one shape per model over the reviewer's own appraisal, with blinding as a per-reviewer setting.

**Architecture:** The core gets a pure module (`overview.rs`: types, outcome matching, axis values from the views that exist) and a reader (`overview_view.rs`: picks the runs, applies blinding through the store's existing *listed* / *shown* rules, records showings). One Tauri command serves it; the webview draws plain SVG from pure geometry in `src/lib/overview.ts`. Nothing runs a model.

**Tech Stack:** Rust (studyanalyzer-core, Tauri 2 commands), Svelte 5 + TypeScript, vitest; bmlib (pinned, unchanged); `unicode-normalization` 0.1 (already in the lock through bmlib).

**Spec:** `docs/superpowers/specs/2026-12-07-overview-radar-design.md` (cited as §n). Read it first, then `docs/DECISIONS.md` (*Evidence weight reviewers*, *Servable and listed*).

## Global Constraints

- CLAUDE.md's coding rules: doc comment on every item a junior can follow; no magic numbers (constants in `config.rs`); every outward-facing item tested; every error handled, logged and reported; nothing truncated.
- No new score (§2): every axis shows a judgement a tab already makes, on its own scale.
- A gap is never a zero (§2): an axis nothing assessed has no point; the polygon breaks there.
- Category *i* of *n*, from worst, at radius (*i*+1)/*n* (§4.2).
- Outward is stronger: lower risk, higher certainty, fewer levels lost, fuller reporting (§4.2).
- Blinding is per paper (§4.4); an open appraisal not yet saved withholds every Evidence weight run whatever the setting (§4.4); every showing is recorded in `evidence_shown_marks` (§5).
- The reference is the reviewer's own appraisal, once saved, in its **latest revision** (the last of its versions) (§4.1). Never another reviewer's.
- A run paired with another reviewer's appraisal is never drawn (§4.1); only runs on the paper's current canonical text are drawn, the newest per model.
- Outcome match: NFKC, lower case, `< > ≤ ≥ = + − ± %` kept as words, every other non-alphanumeric character a space, whitespace collapsed; name and timepoint equal; two absent timepoints equal (§4.3; changed in final review).
- PRISMA share: `reported` 1, `partly_reported` ½, `not_reported` 0; `not_applicable` and `reported_elsewhere` leave the denominator; a section with no applicable item, or with an item not assessed, is a gap (§4.2).
- No chart library: plain SVG. Colours from a palette checked with the `dataviz` skill, light and dark (§4.1).
- Gates (CLAUDE.md § Gates) pass before each commit: `pnpm run check:web`, `pnpm run test:web`, `pnpm exec vite build`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace`.

## Review Focus

1. **A run still going** when the Overview opens: its pending domains and missing ladder are gaps, never low points; reopening the tab shows the new steps (Task 3 test `pending_domains_are_gaps`).
2. **A damaged run** in the list: it becomes a note naming the model and why, and the rest of the Overview still draws (Task 4 test `an_unreadable_run_is_a_note`).
3. **Revealing while a blind appraisal is open**: nothing is marked and the appraisal stays blind (Task 4 test `an_open_appraisal_withholds_even_on_reveal`).
4. **The same model run twice, or a run on an earlier text**: only the newest run on the current text is drawn (Task 4 test `newest_per_model_on_the_current_text`).
5. **Outcome names that differ only by case or punctuation match; ones that differ by a Greek letter do not** (Task 3 test `outcome_keys`).

---

### Task 1: The blinding setting on a reviewer

**Files:**
- Modify: `crates/studyanalyzer-core/src/schema.rs` (migration 20, `versions_are_sequential`)
- Modify: `crates/studyanalyzer-core/src/reviewers.rs` (`Reviewer.blind`, `REVIEWER_COLUMNS`, `reviewer_of`, `set_blinding`)
- Modify: `src-tauri/src/reviewer_commands.rs`, `src-tauri/src/lib.rs` (register)
- Modify: `src-tauri/src/contract.rs`, `src/lib/fixtures/ipc_contract.json`, `src/lib/fixtures/ipc_requests.json`, `src/lib/api.ts`, `src/lib/contract.test.ts`
- Modify: `src/components/Reviewers.svelte`

**Interfaces:**
- Produces: `reviewers::Reviewer { …, pub blind: bool }`; `pub fn set_blinding(db: &mut dyn Db, id: ReviewerId, blind: bool) -> Result<(), StoreError>`; command `set_reviewer_blinding(reviewer_id: i64, blind: bool) -> Result<ReviewersView, CommandError>`; TS `setReviewerBlinding(reviewerId: number, blind: boolean): Promise<ReviewersView>` and `Reviewer.blind: boolean`.

- [ ] **Step 1: Write the failing tests** in `reviewers.rs` tests:
  - `a_new_reviewer_is_blind`: `add_reviewer(…)` then `reviewer(db, id)?.blind == true`.
  - `set_blinding_is_kept_per_reviewer`: two reviewers; `set_blinding(db, a, false)`; `reviewer(a).blind == false`, `reviewer(b).blind == true`; `set_blinding(db, a, true)` restores it.
  - `set_blinding_of_no_reviewer_is_not_found`: `set_blinding(db, ReviewerId(999), false)` is `Err(StoreError::NotFound(_))`.
  - `schema::tests::versions_are_sequential` expects `1..=20`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core reviewers` → the new tests fail (no field / no function).
- [ ] **Step 3: Implement.** Migration 20, named `"a reviewer's blinding setting"`, one statement: `ALTER TABLE reviewers ADD COLUMN blind INTEGER NOT NULL DEFAULT 1 CHECK (blind IN (0, 1))` (existing reviewers stay blind: today's behaviour). Add `blind` to `REVIEWER_COLUMNS` and `reviewer_of` (a value other than 0/1 is `Corrupt`, as `name_in_export` is read). `set_blinding` checks the reviewer exists (`exists`), updates, logs `reviewer {id}: blinding on|off` at info.
- [ ] **Step 4: Run** `cargo test -p studyanalyzer-core` → PASS.
- [ ] **Step 5: The command.** In `reviewer_commands.rs`, `set_reviewer_blinding` turns `reviewer_id` into a `ReviewerId` with `stored_reviewer` (as the others do) and returns `stored(s, &mut db)`. Register it in `lib.rs`. Add `"set_reviewer_blinding": {"reviewerId": "number", "blind": "boolean"}` to `contract.rs`'s `commands()`; regenerate the fixture as the contract test's failure message says (the reviewers fixture gains `blind`); add `blind: boolean` to `Reviewer` in `api.ts` and the `setReviewerBlinding` wrapper; add the request to `ipc_requests.json`.
- [ ] **Step 6: The checkbox.** In `Reviewers.svelte`'s edit mode, per reviewer, a checkbox **Blind me to the machine's verdicts** bound to `reviewer.blind`, calling `setReviewerBlinding` and `onchange(v)`; disabled while `busy`; an error goes to `onerror`. Under it, one line of help: *Off: the Evidence and Overview tabs show the machine's verdicts at once, and an appraisal you start after is marked not blind.*
- [ ] **Step 7: Run all gates** → PASS. **Commit** `feat(reviewers): a per-reviewer blinding setting (Overview design §5)`.

### Task 2: The Evidence tab honours the setting

**Files:**
- Modify: `crates/studyanalyzer-core/src/evidence_store.rs` (`show_paper`, `judged_models`)
- Modify: `src-tauri/src/evidence_commands.rs` (`evidence_with`)
- Modify: `src/components/EvidenceTab.svelte` (the choice)

**Interfaces:**
- Consumes: `Reviewer.blind`, `set_blinding` (Task 1); `appraisal_view::appraisal_summary`, `mark_shown`.
- Produces: `pub fn show_paper(db: &mut dyn Db, paper: &PaperId, canonical_id: i64, reviewer: ReviewerId) -> Result<bool, StoreError>`: unless the reviewer's newest appraisal of the paper is open (not set aside) and not `Saved`, marks shown the newest run on that text that is servable to them (`SERVABLE`) and has a done domain step; returns whether it marked one. `pub fn judged_models(db: &mut dyn Db, paper: &PaperId, canonical_id: i64, reviewer: ReviewerId) -> Result<Vec<String>, StoreError>`: the distinct models, sorted, of the servable runs on that text with a done domain step.

- [ ] **Step 1: Write the failing tests** in `evidence_store.rs` tests (seed runs as the existing `mark_shown` tests do):
  - `show_paper_marks_the_newest_judged_run`: two runs on the text, the newer with no done domain; `show_paper` returns `true`, the older is marked, and `any_shown` is then `true`.
  - `show_paper_leaves_an_open_appraisal_blind`: an open, unsaved, blind appraisal; `show_paper` returns `false`, no mark, the appraisal's `blind` is still 1.
  - `show_paper_skips_another_reviewers_paired_run`: the only judged run is paired with B's revealed appraisal; for A it returns `false`.
  - `judged_models_lists_each_model_once`: runs by `m1`, `m1`, `m2` (judged) and `m3` (no done domain) → `["m1", "m2"]`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core evidence_store` → FAIL.
- [ ] **Step 3: Implement** both in `evidence_store.rs`, reusing `SERVABLE`, `STEP_DOMAIN`, `latest_canonical_id`-style queries and `mark_shown`; read the appraisal state with `appraisal_view::appraisal_summary` (open = `!set_aside`, withheld unless `state == AppraisalState::Saved`).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: The command.** In `evidence_with`, after `known_paper`, when `!reviewers::reviewer(&mut db, reviewer)?.blind`, call `show_paper` on the paper's latest canonical text (no text: skip; `paper_view` then reports `not_full_text` as now). The opening view then has `any_shown` true and the tab opens on the runs with no choice. A test in `evidence_commands.rs`'s tests (as the existing `evidence_with` ones): with blinding off and a judged unshown run, `evidence_with` returns `current` set, `unshown_run` null.
- [ ] **Step 6: The choice.** Beside *Show the machine's verdict* in `EvidenceTab.svelte`'s choice, a small button **Always show at once** that calls `setReviewerBlinding(current reviewer, false)` and then does what *Show the machine's verdict* does. Its help line: *You can turn blinding back on in Settings → Reviewers.*
- [ ] **Step 7: Run all gates** → PASS. **Commit** `feat(evidence): the tab opens on the runs for a reviewer who turned blinding off`.

### Task 3: The Overview's pure core

**Files:**
- Create: `crates/studyanalyzer-core/src/overview.rs`
- Modify: `crates/studyanalyzer-core/src/lib.rs` (`pub mod overview;`), `crates/studyanalyzer-core/src/config.rs`, `crates/studyanalyzer-core/Cargo.toml` (`unicode-normalization = "0.1"`)

**Interfaces:**
- Consumes: `evidence_view::{EvidenceRunView, OutcomeView, LadderStepView}`, `appraisal_rows::{StoredAppraisal, StoredVersion}`, `appraisal::effective`, `prisma_view::PrismaRunView`.
- Produces (all `Serialize`; enums `#[serde(tag = "kind", rename_all = "snake_case")]`):

```rust
pub enum AxisScale { Categories { categories: Vec<String> }, Share }
pub struct AxisSpec { pub key: String, pub scale: AxisScale }
pub enum AxisValue { Category { value: String, position: f64 }, Share { share: f64 }, NotAssessed }
pub enum ShapeSource { Reference, Run { run_id: i64, model: String, earlier_rules: bool, complete: bool } }
pub struct OverviewShape { pub source: ShapeSource, pub values: Vec<AxisValue> } // values[i] is axes[i]'s
pub enum RadarTab { Evidence, Prisma }
pub struct RadarOutcome { pub name: String, pub timepoint: Option<String> }
pub struct OverviewRadar { pub tab: RadarTab, pub outcome: Option<RadarOutcome>, pub axes: Vec<AxisSpec>, pub shapes: Vec<OverviewShape> }
pub struct OutcomeKey { name: String, timepoint: Option<String> } // Eq; private fields

pub fn outcome_key(name: &str, timepoint: Option<&str>) -> OutcomeKey;
pub fn category_position(index_from_worst: usize, count: usize) -> f64; // (i+1)/n
pub fn trial_axes() -> Vec<AxisSpec>;    // D1..D5, overall, precision, certainty
pub fn prisma_axes() -> Vec<AxisSpec>;   // one Share axis per ChecklistSection, checklist order
pub fn run_values(run: &EvidenceRunView, outcome: &OutcomeView) -> Vec<AxisValue>;
pub fn appraisal_values(appraisal: &StoredAppraisal, version: &StoredVersion, outcome: usize) -> Vec<AxisValue>;
pub fn prisma_values(run: &PrismaRunView) -> Vec<AxisValue>;
```

- Axis keys and categories, worst → best (copy exactly): `D1`…`D5`, `overall`: `["high", "some_concerns", "low"]`; `precision`: `["-2", "-1", "0"]`; `certainty`: `["very_low", "low", "moderate", "high"]`. PRISMA keys: the section wire strings (`title` … `other_information`), from bmlib's `ChecklistSection`.
- `config.rs`: `PRECISION_REASONS: [&str; 3] = ["crosses_no_effect", "small_trial", "no_interval"]`; `PRECISION_WORST_LOSS: u8 = 2`; `PARTLY_REPORTED_CREDIT: f64 = 0.5`. Each with a doc comment citing §4.2.

- [ ] **Step 1: Write the failing tests** in `overview.rs`:
  - `outcome_keys`: `outcome_key("HbA1c, change", Some("12 Weeks")) == outcome_key("hba1c change", Some("12 weeks"))`; `outcome_key("ﬁbrosis", None) == outcome_key("fibrosis", None)` (NFKC); `outcome_key("IL-6", None) != outcome_key("IL-β", None)`; `outcome_key("x", None) == outcome_key("x", Some("  "))` (blank is absent); `outcome_key("x", None) != outcome_key("x", Some("6 months"))`.
  - `positions`: `category_position(0, 3) == 1.0/3.0`, `(2, 3) == 1.0`, `(0, 4) == 0.25`.
  - `pending_domains_are_gaps`: a run view whose D3 is `pending` and with no ladder → D3, `precision` and `certainty` are `NotAssessed`; a done D2 `low` → `Category { value: "low", position: 1.0 }`.
  - `precision_counts_only_imprecision`: ladder steps `risk_of_bias` (1), `crosses_no_effect` (1), `sample_size_unknown` (0) → `Category { value: "-1", position: 2.0/3.0 }`; a loss of 3 → value `"-3"` at `-2`'s position.
  - `appraisal_uses_overrides_and_the_given_version`: version 0 derived D2 `high`, version 1 derived `high` override `low` → `appraisal_values(…, v1, 0)` has D2 `low`; with v0 it has `high`.
  - `prisma_shares`: a section of four items `reported`, `partly_reported`, `not_reported`, `not_applicable` → `Share { share: 0.5 }`; a section with one item not assessed → `NotAssessed`; a section all `not_applicable` → `NotAssessed`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core overview` → FAIL.
- [ ] **Step 3: Implement.** `outcome_key`: NFKC (`unicode_normalization::UnicodeNormalization::nfkc`), lower case, every char not `is_alphanumeric` becomes a space, whitespace runs collapse, trimmed; an empty timepoint is `None`. Build test views by hand (the view structs have public fields) rather than through the database. Precision sums `levels` of steps whose `reason` is in `PRECISION_REASONS`; a loss above `PRECISION_WORST_LOSS` logs at debug and is drawn at the worst position with its own value. The appraisal's D1 row has `outcome: None`; its overall and ladder come from `version.overalls` (`effective(derived, override_)`, `ladder_level`, `ladder_steps_json` parsed as `Vec<LadderStepView>`; a parse failure is `NotAssessed` and logged at warn).
- [ ] **Step 4: Run** → PASS; `cargo clippy` clean.
- [ ] **Step 5: Commit** `feat(overview): axes, scales and outcome matching (pure)`.

### Task 4: Reading the Overview

**Files:**
- Create: `crates/studyanalyzer-core/src/overview_view.rs`
- Modify: `crates/studyanalyzer-core/src/lib.rs`

**Interfaces:**
- Consumes: Task 2's `show_paper`, `judged_models`; Task 3's types and functions; `evidence_store::{runs, any_shown, mark_shown}`, `evidence_view::read_run_view`, `prisma_store::runs`, `prisma_view::prisma_run_view`, `appraisal_view::appraisal_summary`, `appraisal_rows::appraisal`, `reviewers::reviewer`.
- Produces:

```rust
pub enum OverviewNote {                      // tag "kind", snake_case
    NotCovered { model: String, design: Option<String> },
    NoPrimaryOutcome { model: String },
    OtherOutcomes { model: String, outcomes: Vec<RadarOutcome> },
    NotSuitable { model: String },           // a PRISMA check that said no, not forced
    Unreadable { model: String, tab: RadarTab, error: String },
}
pub struct OverviewView {
    pub canonical_id: i64,
    pub blind: bool,                 // the reviewer's setting
    pub withheld: bool,              // an open appraisal not yet saved withholds every Evidence run
    pub hidden: Vec<String>,         // models of runs hidden while blind (no judgement sent)
    pub radars: Vec<OverviewRadar>,  // trial radars (reference outcome order), then the PRISMA one
    pub notes: Vec<OverviewNote>,
}
pub fn overview_view(db: &mut dyn Db, paper: &PaperId, reviewer: ReviewerId, reveal: bool) -> Result<OverviewView, StoreError>;
```

The order inside `overview_view`, in one transaction (`transaction_with`):
1. The latest canonical text (none: `NotFound`, as `evidence_view`).
2. `withheld` from `appraisal_summary` (open and not `Saved`).
3. Unless `withheld`: when `reveal || !blind`, `show_paper`.
4. Evidence runs: none if `withheld`; otherwise `runs(paper, reviewer)` on the current text, the newest per model (the list is newest first), each read with `read_run_view`; a `Corrupt` or `DbError::Column` read becomes `Unreadable` and is logged at error (as `read_view` holds a run apart). When `any_shown`, each drawn run with a RoB 2 result is `mark_shown`.
5. `hidden`: `judged_models` when not `withheld` and not `any_shown`, else empty.
6. The reference: the reviewer's newest appraisal when `state == Saved`, its last version.
7. Trial radars: the reference's outcomes, or else the newest drawn assessed run's. One radar each; the reference shape first, then each drawn assessed run whose outcome key matches (`run_values`). A drawn run with unmatched outcomes gets `OtherOutcomes` (those outcomes); `not_covered` → `NotCovered` (its design's bmlib name); `no_primary_outcome` → `NoPrimaryOutcome`. When drawn runs exist but none has assessed outcomes and there is no reference: one radar with `outcome: None` and no shapes.
8. PRISMA: `prisma_store::runs` on the current text, newest per model, `prisma_run_view`; a run with any item judged draws a shape on the single PRISMA radar; a check that said not suitable on an unforced run is `NotSuitable`.

- [ ] **Step 1: Write the failing tests** (seed with `evidence_view::tests::add_text` and the store's own writers, as `evidence_view`'s and `appraisal_view`'s tests do):
  - `blind_reviewer_sees_models_only`: a judged run, blinding on, nothing shown → `radars` empty of shapes, `hidden == ["m1"]`, no mark written.
  - `reveal_draws_and_marks_every_drawn_run`: two models' judged runs; `reveal = true` → both shapes drawn, both runs marked for the reviewer, `hidden` empty.
  - `blinding_off_draws_without_reveal`: `set_blinding(false)`, `reveal = false` → both drawn and marked.
  - `an_open_appraisal_withholds_even_on_reveal`: open unsaved blind appraisal; `reveal = true`, blinding off → `withheld`, no Evidence shapes, no mark, the appraisal's `blind` still 1.
  - `newest_per_model_on_the_current_text`: `m1` twice on text 2 and once on text 1 → one `m1` shape, the newer run's id.
  - `reference_is_the_latest_revision`: a saved appraisal with a revision; the reference shape's D2 is the revision's.
  - `mismatched_outcomes_are_a_note_not_a_shape`: reference outcome "Mortality"; a run whose only outcome is "Stroke" → no shape for it, `OtherOutcomes { outcomes: [Stroke] }`.
  - `not_covered_is_a_note`: a cohort run → `NotCovered { design: Some("cohort") }`.
  - `an_unreadable_run_is_a_note`: corrupt one run (as `a_corrupt_current_run_is_held_apart` does) → `Unreadable`, the other run still drawn.
  - `another_reviewers_paired_run_is_never_drawn`.
  - `prisma_radar_and_not_suitable`: a forced PRISMA run draws a shape; an unforced not-suitable one is `NotSuitable`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core overview_view` → FAIL.
- [ ] **Step 3: Implement** as ordered above.
- [ ] **Step 4: Run** → PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(overview): the Overview's view, blinding per paper`.

### Task 5: The command and the contract

**Files:**
- Create: `src-tauri/src/overview_commands.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/contract.rs`, `src/lib/fixtures/ipc_contract.json`, `src/lib/fixtures/ipc_requests.json`, `src/lib/api.ts`, `src/lib/contract.test.ts`

**Interfaces:**
- Consumes: Task 4's `overview_view`.
- Produces: `#[tauri::command] pub async fn overview<R: Runtime>(app: AppHandle<R>, paper_id: String, reveal: bool) -> Result<OverviewView, CommandError>`; TS `overview(paperId: string, reveal: boolean): Promise<OverviewView>` and the mirrored types (`OverviewView`, `OverviewRadar`, `AxisSpec`, `AxisScale`, `AxisValue`, `OverviewShape`, `ShapeSource`, `RadarOutcome`, `OverviewNote`).

- [ ] **Step 1: The command** as `evidence_with` is built: `appraising` (no reviewer: `invalid_input`), `known_paper`, then `overview_view`; `NotFound` of the text is `not_full_text` with `NO_FULL_TEXT_YET`. Register it.
- [ ] **Step 2: The contract.** `commands()`: `"overview": {"paperId": "string", "reveal": "boolean"}`; `returns()` picks it up from the file (add `include_str!("overview_commands.rs")`); a fixture value `overview_view` built from the evidence fixture's paper: a reference, one assessed run, one `OtherOutcomes` note, a hidden model and the PRISMA radar, so every variant of each enum appears once. Regenerate `ipc_contract.json` as the test says; mirror the types in `api.ts`; `SameKeys` checks in `contract.test.ts` for each type; the request in `ipc_requests.json`.
- [ ] **Step 3: Run** `cargo test -p studyanalyzer contract` and `pnpm run test:web` → PASS.
- [ ] **Step 4: Run all gates** → PASS. **Commit** `feat(overview): the overview command and its contract`.

### Task 6: The tab

**Files:**
- Create: `src/lib/overview.ts`, `src/lib/overview.test.ts`, `src/components/Radar.svelte`, `src/components/OverviewTab.svelte`
- Modify: `src/components/Interrogator.svelte`

**Interfaces:**
- Consumes: Task 5's `overview` and types; `RunTab.openRun(runId)` of the Evidence and PRISMA tabs; Task 1's `setReviewerBlinding`.
- Produces (`src/lib/overview.ts`, pure):

```ts
export const SHARE_RINGS = 4;
export function axisAngle(index: number, count: number): number;            // radians, axis 0 straight up, clockwise
export function point(index: number, count: number, position: number, radius: number): { x: number; y: number };
export function shapeSegments(values: AxisValue[], radius: number): { solid: { x: number; y: number }[][]; gaps: [{ x: number; y: number }, { x: number; y: number }][] };
export function valueLabel(axis: AxisSpec, value: AxisValue): string;      // words for the table
export function axisLabel(key: string): string;                            // "D1 Randomisation", "Risk of bias", "Precision", "Certainty", PRISMA section headings
export function modelColour(model: string, palette: readonly string[]): string; // stable for a model name
```

- [ ] **Step 1: Write the failing tests** in `overview.test.ts`:
  - `axisAngle(0, 8)` is `-Math.PI / 2`; `point(0, 4, 1, 100)` is `{x: 0, y: -100}` (within 1e-9); `point(1, 4, 0.5, 100)` is `{x: 50, y: 0}`.
  - `shapeSegments` of `[cat, cat, NotAssessed, cat]` gives one solid run of the last and first two points (it wraps), and one gap from point 1 to point 3; all `NotAssessed` gives no solid and no gap; no `NotAssessed` gives one closed solid run.
  - `valueLabel`: `low` → `"Low"`, `some_concerns` → `"Some concerns"`, precision `"-1"` → `"−1 level"`, `"0"` → `"No levels lost"`, `Share 0.5` → `"50 %"`, `NotAssessed` → `"Not assessed"` (reuse `JUDGEMENT_LABELS` and the ladder level labels in `src/lib/evidence.ts`, and the PRISMA section headings in `src/lib/prisma.ts`).
  - `modelColour` is the same for the same name across calls and spreads two different names across the palette.
- [ ] **Step 2: Run** `pnpm run test:web` → FAIL; **implement** `overview.ts`; run → PASS.
- [ ] **Step 3: The palette.** Load the `dataviz` skill; choose a categorical palette of at least 6 colours that reads on style A's light and dark backgrounds and is distinct from the citation highlights `#e8b931` and `#f6e7b0`; export it from `overview.ts` as `MODEL_PALETTE`.
- [ ] **Step 4: `Radar.svelte`** (props `radar: OverviewRadar`, `colourOf: (model: string) => string`, `onaxis: (key: string) => void`): an SVG with rings (categories: one per category position; share: `SHARE_RINGS`), the spokes, axis labels as buttons (`onaxis`), each run shape filled at low opacity in its colour with `shapeSegments`' solid runs and dashed gap lines, the reference drawn in `currentColor`, bold, no fill. `role="img"` with an `aria-label` naming the outcome; the table below carries the values.
- [ ] **Step 5: `OverviewTab.svelte`** (props `paperId`, `onopen: (tab: "evidence" | "prisma", runId: number | null) => void`, `onerror`): loads `overview(paperId, false)` on mount; shows, in order: when `withheld`, *Your appraisal is open: the machine's verdicts stay hidden until you save it.*; when `hidden` is non-empty, the models with *hidden while you appraise* and a **Show the machine's verdicts** button that reloads with `reveal = true`; each radar with its title (outcome name and timepoint, or *PRISMA 2020*), the legend (reference first, then each model, *earlier rules* and *incomplete* marked), the `Radar`, and a table (rows: axes; columns: shapes; cells: `valueLabel`); then the notes in words: *‹model›: ‹design›, no method for this design yet*; *‹model› found no primary outcome*; *‹model› chose other primary outcomes: ‹names›*; *‹model›: not a systematic review*; *‹model›'s ‹Evidence weight|PRISMA› run cannot be read: ‹error›*. With no radars and no notes: *No assessment of this paper yet. Run one in the Evidence or PRISMA tab.* A click on an axis or a row calls `onopen` with that radar's tab and, when one model's shape is the only run shape, its run id. The tab cites nothing, so it has no *Paper* split: the radar's SVG scales to the pane's width (`viewBox`, `width: 100%`), and at phone width the table follows the radar.
- [ ] **Step 6: Wire it** in `Interrogator.svelte`: a tab button **Overview** after *Interrogator* (`tab === "overview"`); `openOverview` asks for the reviewer first exactly as `openEvidence` does (the same `reviewers()` call and prompt); `onopen` calls `openEvidence()` or `openPrisma()` and then that tab's `openRun(runId)` when a run id is given.
- [ ] **Step 7: Run all gates** → PASS. Then `pnpm tauri dev` is the maintainer's (no agent has a window): list it in Task 7's hand check. **Commit** `feat(overview): the Overview tab`.

### Task 7: Docs

**Files:**
- Modify: `docs/DECISIONS.md` (a section *Overview*), `HANDOVER.md`, `ROADMAP.md`, this plan (*Changed while building*)

- [ ] **Step 1:** DECISIONS: the calls this step settled (the axis keys and scales, per-paper blinding with the open-appraisal rule, the latest revision as reference, strict outcome matching, PRISMA's share rule, the setting's default on).
- [ ] **Step 2:** HANDOVER: State (step 1 merged, its PR), Next (step 2: retraction status, waiting for the Retraction Watch download; step 3: the transparency port in bmlib), and the hand check under *Owed by the maintainer*: a paper with two models' Evidence runs and a saved appraisal shows two shapes and the bold outline; blinding on, never shown → the models listed as hidden, *Show the machine's verdicts* draws them and the Evidence tab then opens on the runs; an open blind appraisal → *withheld*, and it stays blind; blinding off in Settings → the Evidence tab opens on the runs without the choice; a run with other outcomes → the note; a review with a PRISMA run → the section radar; an axis click opens that run in its tab; phone width; dark mode. Keep HANDOVER under 500 lines: fold the oldest landed notes into one line each.
- [ ] **Step 3:** ROADMAP: the Overview under *Further analysis tabs* with steps 2 and 3 left; remove what landed.
- [ ] **Step 4:** Run the gates; **commit** `docs: the Overview tab's decisions, handover and roadmap`.

## Changed while building

- **R4: `ipc_requests.json` is not touched.** It pins only the requests
  `appraisalTab.test.ts` writes; the new commands are not listed there (the
  plan misread the fixture).
- **A set-aside appraisal is not the reference** (R7): the reader discarded
  it, so "once saved" means the live appraisal.
- **Every drawn run with a RoB 2 result is marked shown** (R6), not only
  when a reference needs it: whatever the tab shows of a run is recorded.
- **A hidden model draws no older run** and gets no note from one (R8).
- **The run list is read again** when this open's marks are the paper's
  first (R9), so no model vanishes for one open.
- **A sixth note**, `reference_unreadable` (*Your appraisal cannot be read,
  so it is not drawn: ‹error›*), beside the five the plan listed (R10).
- **Colours** are unique per view: each model's hashed slot, probing to the
  next free one, models in name order (R11).
- **A shape with any gap draws no fill** (R12), where the plan filled every
  shape.
- **An axis click opens the run as that tab's own history list does** (R3),
  so the Evidence tab's rule for recording a showing holds.
- **The setting's effect on the opening view is tested in the core and
  in `src-tauri`** (R1, `evidence_opens_on_the_runs_with_blinding_off`).
- **Final review** (`/finalcheck`): outcome keys keep `< > ≤ ≥ = + − ± %`,
  so opposite thresholds no longer match; a seventh note,
  `nothing_assessed`, names a model whose newest run has nothing to draw;
  a damaged stored ladder on the reference is a `reference_unreadable`
  note, by the Evidence tab's rule (`stored_ladder`); a damaged newest
  appraisal is that note too, and the withheld notice says it can only be
  set aside; an Evidence radar with no outcome is titled so, not
  *PRISMA 2020*; the command checks for text itself, so another missing
  row is no longer reported as *no full text*; a failed load says so in
  the tab, with *Try again*.
- **The contract fixture holds every variant** of every Overview enum (R2).
