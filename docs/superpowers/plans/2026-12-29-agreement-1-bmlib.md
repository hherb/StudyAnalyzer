# Agreement 1: `quality::agreement` (bmlib) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** bmlib turns appraisal files into a report of how far raters agree,
per signalling question, domain and overall verdict, in Python and Rust on par.

**Architecture:** One module of pure functions per language
(`bmlib/quality/agreement.py`, `rust/bmlib/src/quality/agreement.rs`): record
sets are merged by UUID, records grouped into papers, each made into plain
values by outcome key, and every pair of raters tallied. The table of which
answer points to risk sits in `rob2_algorithm`. A shared fixture,
`tests/fixtures/agreement.json`, holds the files and the report both give.

**Tech Stack:** Python 3.11+ stdlib; Rust with `serde` and
`unicode-normalization` (both already dependencies). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-28-agreement-view-design.md`, §4, §5
and §11 step 1 (section numbers below are its).

## Global Constraints

- Work in the bmlib worktree `~/src/bmlib-agreement`, branch `feat/agreement`.
- Python and Rust in one PR, the same names, held by one fixture.
- No database, no network, no model.
- No percentage: the report holds counts, the app divides.
- Nothing is dropped silently: whatever is not compared is in `left_out`.
- bmlib's gates (its CLAUDE.md, plus `uv run mypy` and `uvx ruff@0.15.20`).

## The builder's calls (§12)

- **Items** are text: `overall`, `D1`…`D5`, `1.1`…`5.3`. A pair's `items`
  leaves out an item with nothing in it.
- **A tally** is a matrix, rows A's value and columns B's, in the order `low`,
  `some_concerns`, `high` or `Y`, `PY`, `PN`, `N`, `NI`; `papers` is the *set*
  of papers (indices), so that pooling two pairs counts a paper once.
- **Raters** are ordered machines first (model, prompt), then humans (UUID), so
  A is the machine in every mixed pair. In a machine's pair with itself A is
  the older run.
- **Papers** are grouped by shared identifier, transitively; a record with no
  identifier joins every record of its text's SHA-256. Identifiers are compared
  as the file's reader checked them. A group with two values of one identifier
  is **left out whole** (`conflicting_identifiers`): it may be two papers.
- **A run that names no outcome** (not covered, failed before its outcomes
  step) is no record (`no_outcomes`), so it cannot blank D1 for an older run.
- **D1 of two raters** comes from the newest run under the same rules. Machine
  pairs meet once under each version of the rules both have.
- **Question level** is tallied only where both assessed the domain; otherwise
  a failed step would read as 'not applicable'.
- **The earliest appraisal** is by `frozen_at`, then `started_at`, then UUID.
- **Ties:** `exported_at` equal: the set given later wins. `created_at` equal:
  the greater UUID is newer. Two outcomes with one key: the first is used.
- **A reviewer's label** is that of their latest set, so a name withdrawn from
  a later export is no longer shown; without one, `Reviewer 1a2b3c4d`.
- **Conformance** counts verdicts that have a derived one; an override where
  the rules derived nothing departs from nothing.
- **Risk direction:** read from the guidance PDF, where each signalling
  question's answers are printed green (low risk) or red. All 22 have one, so
  `risk_answer` always gives `Y` or `N`: `N` for 1.1, 1.2, 2.5, 2.6, 3.1, 3.2
  and 5.1, `Y` for the rest. The maintainer still checks it by hand.
- **`outcome_key`** keeps combining marks in a word (the rule moved from
  `overview.rs` split a word at some), as `passage_match` does.

## Review Focus

- A paired run whose appraisal comes from **another** file, where the reader
  could not check the step's outcome index: listed as `outcomes_mismatch`,
  never a panic (Task 2).
- One machine run exported by two reviewers: one record, not a repeat (Task 2).
- An answer kept to a question no longer applicable: no value (Task 2).
- A human's override beside the derived verdict: the override is compared
  (Task 2).
- Outcome names in a script with vowel signs (`कि`, `की`): two outcomes, in
  both languages (Task 2).

---

### Task 1: the risk-direction table

**Files:** `bmlib/quality/rob2_algorithm.py`,
`rust/bmlib/src/quality/rob2_algorithm.rs`, `scripts/make_rob2_algorithm.py`,
`tests/fixtures/rob2_algorithm.json`, `tests/test_rob2_algorithm.py`,
`tests/test_rob2_algorithm_contract.py`,
`rust/bmlib/tests/rob2_algorithm_contract.rs`.

**Produces:** `risk_answer(question: str) -> Answer`;
`risk_answer(question: &str) -> Answer`. An unknown id is refused as in
`allowed_answers` (Python raises `UnknownQuestion`, Rust panics).

- [x] **Step 1:** failing tests: the table by hand (the list above); and, by
  every walk of every domain, moving one answer from the safe side to the risky
  one never lowers the judgement, and for each question raises it somewhere.
- [x] **Step 2:** implement; add the section `risk_answers` to the fixture
  (transcribed by hand in the script, not computed) and to both contract tests.
- [x] **Step 3:** run both languages' RoB 2 tests; commit.

### Task 2: the Python module

**Files:** create `bmlib/quality/agreement.py`, `tests/test_agreement.py`;
modify `bmlib/quality/__init__.py`.

**Produces** (Rust has the same):

- `RecordSet(reviewer, label, exported_at, appraisals, machine_runs)`;
  `exported_at` `None` is *now* (this install's own). `record_set(file)`.
- `agreement_report(sets) -> AgreementReport(raters, papers, pairs,
  conformance, left_out)`.
- `HumanRater(reviewer, label)`, `MachineRater(model, rob2_prompt)`, each with
  a `kind` on the wire; `Paper(pmids, pprs, dois, pmc_ids, title, texts)`;
  `PairTally(a, b, items)`; `Tally(papers, counts, only_a, only_b,
  text_differs)`; `Conformance(rater, domain_verdicts, domain_departures,
  overall_verdicts, overall_departures)`; `LeftOut(reason, paper, raters,
  records, outcome)`; `OutcomeName(name, timepoint)`.
- `LeftOutReason`: `not_blind`, `set_aside`, `no_first_record`,
  `second_appraisal`, `appraisal_missing`, `outcomes_mismatch`, `no_outcomes`,
  `duplicate_outcome`, `conflicting_identifiers`, `different_rules`,
  `rules_not_known`, `outcome_unmatched`.
- `agreement_items()`, `item_values(item)`, `pool_tallies(item, tallies)`,
  `read_tally(item, tally) -> TallyReading(comparisons, same, same_collapsed,
  a_higher_risk, b_higher_risk, ni_against_answer)`. For a question
  `comparisons` is the sum of the last four; for a verdict of `same` and the
  two directions, the other two being `None`.
- `outcome_key(name, timepoint)`, `same_paper(a, b)` (§4.3 for two papers,
  which §9's check at the start of an appraisal needs).

- [x] **Step 1:** failing tests with hand-counted figures, one per rule of §4,
  each reason of §4.7 and each line of *Review Focus*.
- [x] **Step 2:** implement, export, run; commit.

### Task 3: the fixture

**Files:** create `scripts/make_agreement.py`, `tests/fixtures/agreement.json`
(one case per line), `tests/test_agreement_contract.py`.

- [x] **Step 1:** each case is `name`, `sets` (`file`, `own`), `report` and
  `pools`; the reports are Python's, whose figures Task 2's tests count by hand.
  A contract test holds the script to the committed bytes, and asserts that
  every `LeftOutReason` and all three kinds of pair occur in some case.
- [x] **Step 2:** commit.

### Task 4: the Rust module

**Files:** create `rust/bmlib/src/quality/agreement.rs`,
`rust/bmlib/tests/agreement_contract.rs`; modify `quality/mod.rs`,
`citations/passage_match.rs` (`is_word_char` to `pub(crate)`).

- [x] **Step 1:** the contract test, red; the port; green. Unit tests move
  `overview.rs`'s `outcome_keys`.
- [x] **Step 2:** commit.

### Task 5: documents and gates

- [x] bmlib: `docs/manual/agreement.md`, `index.md`, `quality.md`, CLAUDE.md's
  map, DECISIONS (the calls above that read as oddities), both CHANGELOGs,
  `rust/README.md`, HANDOVER, HANDOVER_RUST, ROADMAP.
- [x] Every gate in both languages; a fresh review; the PR.
- [x] StudyAnalyzer: HANDOVER (step 2 next, on the re-pin; the owed check of
  the risk table) and ROADMAP.

## Changed while building

- A conflict of identifiers names every record of the paper, those not
  compared for another reason included, since one of them can be its cause.
- `rules_not_known` is listed only where both answered questions of one
  domain; elsewhere no question would have been compared.
- An outcome's name with no letter, digit or kept symbol is its own key.
- Merge order: bmlib PR #980 (markupever below 1, #979) before #981.
