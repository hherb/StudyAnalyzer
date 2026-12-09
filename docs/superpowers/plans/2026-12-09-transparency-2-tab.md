# Transparency, step 2: the tab: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Transparency tab on the run-tab pattern. It shows a model's reading of the paper's five transparency statements (funding, conflicts of interest, data availability, author contributions, registration). Each statement has its shown judgement, explanation and `[n]` citations, with the facts beneath it.

**Architecture:** Three new core modules, each a sibling of PRISMA's:
- `transparency_store.rs` holds the rows: a run and its steps, each done step holding bmlib's reply as JSON.
- `transparency.rs` drives a run: the question, then the re-checks a condensed paper needs, each stored as it finishes.
- `transparency_view.rs` builds the serialisable views: the shown statements, the facts, and the registry IDs found in the text.

Tauri gets `transparency_commands.rs`, which uses the shared `stop_slot`, `event_sink`, `stored_view` and `with_claim`. The frontend gets `transparency.ts`, `TransparencyTab.svelte` and a `RunTab` in `Interrogator.svelte`. The Overview's run list shows the run's progress bar. The Overview's `transparency` axis is step 3, its own plan.

**Tech Stack:** Rust (studyanalyzer-core, Tauri 2), Svelte 5 + TypeScript, vitest. bmlib is pinned at `7dbc50da` (PR #863). It provides `bmlib::quality::transparency_agent::{TransparencyAgent, TRANSPARENCY_PROMPT_VERSION, transparency_prompt_chars, LlmQueryCondenser, ProposalError}`, `bmlib::quality::transparency_models::{Statement, DataLevel, TransparencyReply, StatementAssessment, Funder, Conflict, RegistryId, Quoted}` and `bmlib::quality::registry_ids::registry_ids_found`.

**Spec:** `docs/superpowers/specs/2026-12-09-transparency-design.md` (cited as §n). Read it, then `docs/DECISIONS.md` (*PRISMA 2020*, *Run progress*) and plan 1's *Changed while building*.

## Global Constraints

- CLAUDE.md's coding rules: every item has a doc comment and no magic numbers (constants go in `config.rs`). Every outward-facing item is tested. Every error is handled, logged and reported in words. Nothing is truncated: a long paper is condensed by bmlib, never cut. Calls are retried with backoff (`with_backoff`, `RETRIEVAL_ATTEMPTS`).
- Constants: `TRANSPARENCY_TEMPERATURE = PICO_TEMPERATURE`, `TRANSPARENCY_MIN_BUDGET_CHARS = PICO_MIN_BUDGET_CHARS`, and `REFERENCE_HEADINGS`, the headings that open a reference list (*my call*: `references`, `reference list`, `bibliography`, `literature cited`, `works cited`).
- Strict evidence (§3): the shown judgement is bmlib's `judgement`, never the model's. A fact whose quote is not located is flagged unbacked and is never counted among the industry ties.
- A run is kept as made. A run on an older `prompt_version` is labelled and offers *Re-run* only, never *Continue*.
- No blinding (§5): showing a transparency run records nothing.
- Gates (CLAUDE.md § Gates) pass before each commit.

## Changed from the design (builder's calls, recorded in DECISIONS)

- **A step's reply is stored whole as bmlib's `TransparencyReply::to_json`** (one `reply_json` per done step), not as rows per statement, fact and citation (§5 *Storage*, §8 leaves facts as columns or JSON).
  - The reply carries the citations' code-point spans into the run's own text, so nothing is lost.
  - `from_json` reads the stored judgements back; it does not judge again, so a run is still kept as made.
  - A reply a later bmlib cannot read shows the run as unreadable (`StoreError::Corrupt`), never as empty.
- **The shown answer is chosen at read time, not swapped in the store** as PRISMA does. Each statement takes its newest done re-check, else the question's answer. The first judgement is the question's.
  - A statement's facts come from the same step as its answer: funders with `funding`, conflicts with `conflicts_of_interest`, registry IDs with `registration`.
- **The run's status is derived**: a run is complete when every step is done. No `status` column can disagree with the steps.
- **A text with a transparency citation** is one where some done step's reply holds a located quote (`transparency_store::has_citations`).

## Review Focus

1. **A re-check that finds the statement**: the shown judgement is the re-check's, and the first is kept. The facts follow the re-check's reply (`a_recheck_replaces_the_shown_answer_and_its_facts`).
2. **Follow-ups added with the question's reply, in one transaction**: a condensed reply adds one pending re-check per `not_reported` statement, so a crash cannot complete a run that skipped them (`a_condensed_reply_adds_rechecks`).
3. **Unbacked facts**: a funder whose quote was not located is shown flagged and left out of `industry_ties` (`an_unbacked_industry_funder_is_no_tie`).
4. **Registry IDs found in the text**: one the model named, or one in the References, is not listed (`found_ids_skip_named_and_references`).
5. **Stop**: a reply that arrives as Stop is pressed is kept, and the run stays incomplete for *Continue* (`a_reply_kept_at_a_stop`).

---

### Task 1: Re-pin bmlib (done, commit `ab0a53e`)

`rev = "7dbc50da"`. bmlib's scan added `Problem::SpecialFile` and `StrayFolder`, and `library_clear::unread_records` judges both as leaving the folder's users known.

### Task 2: Storage

**Files:** Modify `schema.rs` (migration 22) and `open.rs` (`has_dependents`). Create `transparency_store.rs` and register it in `lib.rs`.

- [ ] Migration 22, *transparency runs and steps*:
  - `transparency_runs (id, paper_id → papers ON DELETE CASCADE, canonical_id → canonical_texts, model, prompt_version INTEGER NOT NULL, created_at)`.
  - `transparency_steps (id, run_id → transparency_runs ON DELETE CASCADE, kind CHECK IN ('assess','recheck'), statement TEXT, status CHECK IN ('pending','done','failed'), reply_json TEXT, error_kind TEXT, error_message TEXT)`. Constraints: `CHECK ((kind = 'assess') = (statement IS NULL))` and `CHECK ((status = 'done') = (reply_json IS NOT NULL))`.
- [ ] The store's interface:
  - `StepKind {Assess, Recheck}` and `StepStatus {Pending, Done, Failed}`, each with `as_str`, `parse` and `ALL`.
  - `create_run(db, paper, canonical_id, model) -> i64` inserts the run (with `TRANSPARENCY_PROMPT_VERSION`) and its pending assess step in one transaction.
  - `pending_steps(db, run_id) -> Vec<PendingStep {id, kind, statement: Option<Statement>}>`, in id order.
  - `save_step(db, step_id, &TransparencyReply)`, in one transaction. It refuses a step that is not pending. It stores the reply and marks the step done. On an assess step with `condensed_from_chars` set, it adds a pending re-check per statement shown `not_reported`, in `Statement::ALL` order.
  - `fail_step(db, step_id, kind, message)` and `reset_failed(db, run_id) -> usize`. A failed step keeps its error until it is saved.
  - `run(db, run_id) -> Option<StoredTransparencyRun {id, paper_id, canonical_id, text, model, prompt_version, created_at, steps: Vec<StoredStep {id, kind, statement, status, reply: Option<TransparencyReply>, error: Option<(String, String)>}>}>`. An unreadable reply is `Corrupt`, naming the step.
  - `runs(db, paper) -> Vec<TransparencyRunSummary {id, canonical_id, model, created_at, status}>`, newest first.
  - `latest_run(db, paper, canonical_id) -> Option<i64>` and `run_text(db, run_id)`, as PRISMA's.
  - `has_citations(db, canonical_id) -> bool`.
  - `RunStatus {Incomplete, Complete}` is derived from the steps.
- [ ] Tests: the round trip; the follow-ups (none when not condensed; one per `not_reported` statement when condensed; none from a re-check); `save_step` refusing a done step; `reset_failed`; the derived status; `has_citations` (none without a located quote); the migration list.

### Task 3: The run

**Files:** Create `transparency.rs`.

- [ ] Interfaces:
  - `TransparencyContext` has PRISMA's fields, with `on_event: Arc<dyn Fn(TransparencyEvent)>`.
  - `TransparencyEvent` is serde-tagged `kind`:
    - `Step {index, of, label}`. `label` is `"All five statements"` or `"Re-check: ‹statement label›"`.
    - `Condensing {batch, batches, level}`, `Condensed`, and `Other {stage, message}`, all `From<PicoEvent>`.
  - `TransparencyRunError` has `NoFullText`, `NotFullText`, `TooLong {window}`, `Cancelled`, `EarlierRules`, `Proposal(ProposalError)`, `Store` and `Internal`. Its `Display` uses PICO's words for the refusals the tabs share.
  - `budget_chars(window, reply, title)` is `paper_budget_chars` over `transparency_prompt_chars(&Statement::ALL)`. That covers every re-check too, since bmlib's measure takes the longest condense query.
  - `run_transparency(ctx, paper, stop) -> i64` and `continue_transparency(ctx, run_id, stop) -> i64`. Continue refuses a complete run (`Internal`) and a run on an older prompt version (`EarlierRules`).
  - `drive` runs the pending steps in order. `assess` and `recheck` are each retried while `retryable` (`RequestFailed {retryable: true}`, not stopped). A reply is saved at once. At a stop the reply is kept and the call returns `Cancelled`. Any other failure fails the step and ends the call with it.
- [ ] Tests (a scripted `JsonChat`, as PRISMA's):
  - a run on a short paper is one step, complete;
  - a condensed paper's `not_reported` statements are re-checked, and the run completes;
  - a failure fails the step, and Continue resumes it;
  - a stop keeps the reply (`a_reply_kept_at_a_stop`);
  - Continue refuses an earlier-rules run;
  - no text, and a window too small.

### Task 4: The view

**Files:** Create `transparency_view.rs`, and add `REFERENCE_HEADINGS` to `config.rs`.

- [ ] Interfaces:
  - `TransparencyView {canonical_id, current: Option<TransparencyRunView>, earlier: Vec<TransparencyRunSummary>}`.
  - `TransparencyRunView`:
    - the run: `id`, `canonical_id`, `model`, `created_at`, `status`, `earlier_rules`, `condensed_from_chars`;
    - `statements: Vec<StatementView>`, all five in `Statement::ALL` order;
    - the facts: `funders`, `conflicts`, `registry_ids` and `refused_ids`;
    - `found_ids: Vec<FoundIdView {id, span}>` and `industry_ties: Vec<String>`;
    - `failed_steps: Vec<FailedStepView {label, error_kind, error_message}>`.
  - `StatementView`:
    - `statement` (the wire word) and `judgement: Option<String>` (`None` while not assessed);
    - `model_judgement`, `unbacked` and `explanation`;
    - `data_level`, `condensed` and `rechecked`, with `first_judgement`;
    - `citations: Vec<CitationView {span: Utf16Span, text, similarity, exact}>`;
    - `quotes_not_found`, `quotes_contradicted` and `quotes_dropped`.
  - A fact view (`FunderView {name, industry, unbacked, citations}`, `ConflictView {author, declared, unbacked, citations}`, `RegistryIdView {id, unbacked, citations}`) carries its quote reports as a statement does.
  - `industry_ties` lists the backed industry funders' names and the backed conflicts' texts. An empty list means none were declared.
  - `found_ids` are `registry_ids_found(text, named, skip)` with the model's IDs as `named` and `reference_spans` as `skip`. It is empty until `registration` is answered.
  - `reference_spans(canonical)` (pure) gives each section whose heading, trimmed, lower-cased and stripped of a leading number, is in `REFERENCE_HEADINGS`. Its span runs from the heading to the next section of the same or a higher level.
  - `transparency_view(db, paper)` and `transparency_run_view(db, run_id)`.
- [ ] Tests:
  - the shown answer and its facts after a re-check (`a_recheck_replaces_the_shown_answer_and_its_facts`);
  - `an_unbacked_industry_funder_is_no_tie`;
  - `found_ids_skip_named_and_references`;
  - `reference_spans` on numbered and nested headings;
  - UTF-16 spans past an astral character;
  - not-assessed statements on an incomplete run;
  - `earlier_rules`.

### Task 5: Tauri

**Files:**
- Create `src-tauri/src/transparency_commands.rs`.
- Modify `state.rs` (`transparency_stop: StopSlot`), `lib.rs` (the handlers), `error.rs` (`from_transparency`), and `contract.rs` with its fixture.

- [ ] The commands:
  - `transparency(paper_id)` and `transparency_run(run_id)`;
  - `run_transparency(paper_id, continue_run: Option<i64>, on_event)`, which uses the run's own model on Continue, as `prisma_model` does;
  - `stop_transparency()`.
- [ ] `from_transparency` maps a refusal status first, then each kind, as `from_evidence` does.
- [ ] The contract fixture pins `TransparencyView`, `TransparencyRunView` and `TransparencyEvent`. `OPTIONAL_ARGS` lists `continue_run`.
- [ ] Tests: one run at a time, a run that is not this paper's is refused, every error maps to a kind, and the fixture.

### Task 6: The frontend

**Files:**
- Create `src/lib/transparency.ts` (with its tests) and `src/components/TransparencyTab.svelte`.
- Modify `api.ts`, `runStatus.svelte.ts` (`transparencyCount`, `overviewRuns`), `Interrogator.svelte` (the tab, after PRISMA) and `contract.test.ts`.

- [ ] `transparency.ts`:
  - `STATEMENT_LABELS`, `JUDGEMENT_LABELS` and `DATA_LEVEL_LABELS`;
  - `runningNote(event, stopping)`, `continueOffered(run, running)` (incomplete and not on earlier rules) and `earlierIncomplete(view)`;
  - `tiesLine(run)`, which reads *Industry ties: …* or *No industry ties declared*;
  - `transparencyMarks(run, current)` for the paper's highlights;
  - `TransparencyCite = {statement, fact: number | null, index}`.
- [ ] The tab shows:
  - the earlier runs and the status bar;
  - each statement with a judgement chip, its explanation, its `[n]` buttons (click: scroll and highlight) and its quote reports and unbacked flag in words;
  - each statement's facts beneath it;
  - the failed steps;
  - *Continue* and *Re-run*, and the caption with *Condensed from N characters*.
  - On phones, the *Transparency | Paper* switch.
- [ ] It auto-runs on first open, as PRISMA does (not while an earlier run is incomplete). The Overview lists the run's bar and reloads when it ends.
- [ ] vitest: the labels, `runningNote`, `continueOffered`, `tiesLine`, `transparencyMarks`, `transparencyCount` and `overviewRuns` with a transparency run.

### Task 7: Docs

- [ ] DECISIONS gets a *Transparency (plan 2)* section with this plan's calls.
- [ ] HANDOVER: state, next (step 3: the axis), and a hand check of the tab.
- [ ] ROADMAP. This plan's *Changed while building*.

## Changed while building

- **Views reuse what exists.** A statement's and a fact's quotes are the
  Evidence tab's `QuotesView` (citations as `PrismaCitationView`), shown
  by `EvidenceQuotes.svelte`; failed steps are PRISMA's `FailedPartView`.
  No new `CitationView` or `FailedStepView`. TS's `TransparencyRunSummary`
  extends `PrismaRunSummary` with `earlier_rules`.
- **The stored run** has no `paper_id` (nothing reads it), and a step's
  error is a `StepError {kind, message}`, not a pair.
- **A citation in focus is the Evidence tab's `{key, index}`**
  (`TransparencyCite = EvidenceCite`), keyed by `citeKeys` (`s.‹statement›`,
  `f‹i›`, `c‹i›`, `r‹i›`, `found`), not `{statement, fact, index}`: the
  marks reuse `marksOf`. The IDs found in the text are a group of their
  own, worded as the ID.
- **Judgement words are PRISMA's** (`judgementLabel`, `prisma-chip`): the
  vocabulary is the same. `transparency.ts` has its own `runCaption` (PICO's
  reads the PICO run's fields).
- **`statementNote`** names unbacked, re-checked and condensed only; lost
  quotes show with the quotes (`EvidenceQuotes`).
- **`proposal_kind`** maps a `ProposalError` this version does not know
  (bmlib's enum is `non_exhaustive`) to `"other"`.
- **Task 1**: the re-pin's two new `Problem` variants hold no record
  (`library_clear::unread_records`).
- **From the review (PR #194)**, each in DECISIONS:
  - `save_step` clears the step's error, as the plan said it would.
  - `StatementView.recheck_owed`, and a ties line that says *Not complete*
    and counts the unbacked ties.
  - `TransparencyView.current_error` for a newest run that cannot be read.
  - `TransparencyRunSummary.earlier_rules` and `autoRunHeld` (was
    `earlierIncomplete`): an incomplete run on an earlier prompt no longer
    holds back the automatic run.
  - The leftovers are issue #195.
