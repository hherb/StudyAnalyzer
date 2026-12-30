# Agreement 3: the screen and its mark, implementation plan

> **For agentic workers:** executed inline (superpowers:executing-plans), test first.

**Goal:** the *Agreement* screen shows how far the raters of the imported files
and of this install agree, and marks the imported papers as seen for its reader,
whose later appraisal of one is not blind.

**Spec:** `docs/superpowers/specs/2026-12-28-agreement-view-design.md`, §7 to §9
and §11 step 3 (section numbers below are its). Case lists (§11 step 4) are not
in it.

**Architecture:** two core modules. `agreement_marks.rs` holds the marks (over
migration 24's table) and the two questions the blinding rules ask of them:
was this paper seen, and which open blind appraisal withholds the screen.
`agreement_view.rs` puts the record sets together, calls bmlib's
`agreement_report` and turns it into what the screen draws. One command,
`agreement(open)`, in `src-tauri/src/agreement_commands.rs`. In the webview,
`lib/agreement.ts` (pure), `Agreement.svelte` (the screen) and
`AgreementGroup.svelte` (one table).

**Constraints:** CLAUDE.md's gates; no reviewer's ID in the webview; nothing
imported reaches the Evidence tab, compare, the run picker, the Overview or the
export; no reviewer's name in the log.

## The builder's calls (§12)

- **The webview adds nothing up.** Rust sends every group the screen can show,
  pooled and read by bmlib's `pool_tallies` and `read_tally`, so the direction
  table and the pooling stay in one place. The webview only chooses which groups
  to show.
- **Groups.** While all raters are shown: one group per machine against all
  humans, one per pair of machines (a machine with itself included), and one of
  all human pairs. Choosing a rater, or a pair, shows single pairs. A pool of
  one pair is that pair.
- **Direction** is left out only for the pool of human pairs (§4.5). In a
  machine's group with itself, A is its older run.
- **The mark keeps each distinct reference** (the four identifiers and the
  text's SHA-256) an imported file holds, not one row per paper: a paper is one
  by a chain of references, and a local paper may share only a later link of it.
- **The notice counts papers**, not references. A reference that already shares
  an identifier with a mark (or its text, where one of the two has no
  identifier) needs no notice; it is still stored.
- **A stored import that cannot be read** fails the screen, as decided in step 2,
  but its error names the file by its export and import times and no longer by
  its reviewer: the message reaches the log. The list shows the export's time to
  the minute and the import's date.
- **This install's records that cannot be built** are a note in the report; only
  damage is (`Corrupt`, a wrong column type), a failing database is an error.
  A record that cannot be read, or that bmlib's writer refuses, is named by its
  paper, in the export's error too.
- **An open blind appraisal is found by its row**, not by the full reader, so a
  damaged one withholds the screen too.

## Tasks

1. **Migration 24 and the marks** (`agreement_marks.rs`): `mark_seen`,
   `unseen`, `seen_in_agreement`, `withholding`. Tests: marked once; a mark by
   identifier, and by text when there is none; per reviewer; an open blind
   appraisal withholds, one revealed, set aside or not blind does not.
2. **Blind at start**: `start_appraisal` reads the mark;
   `EvidenceView::seen_in_agreement`; the choice says so. Tests: an appraisal
   started after the mark is not blind, another reviewer's is, and one started
   before keeps `blind`.
3. **The view** (`agreement_view.rs`). Tests: no import, no notice and no mark;
   the notice marks nothing; opening marks, and a second opening has no notice;
   withheld; own records that cannot be built; the groups' sums; no ID.
4. **Errors**: `imported_record_sets` without the name; `checked_bytes` names
   the paper.
5. **The command**, its contract entries and fixtures.
6. **The screen**: `lib/agreement.ts`, the two components, *Agreement* in the
   Papers screen's top bar. Vitest for the reading of a report, and a render of
   a group.
7. **Docs:** DECISIONS, HAND-CHECKS, HANDOVER, ROADMAP, README.

## Changed while building (the review of PR #248)

- The screen's reads moved into `lib/agreementScreen.svelte.ts`, with tests: the
  first version showed one reviewer's report to the next when they switched
  while it was read, with no notice and no mark. `AgreementReport.svelte` and
  `AgreementCounts.svelte` were split off so that they can be rendered in tests.
- A pair nothing could be compared of (no shared version of the rules) is in no
  group. It had been an empty table, and counted in a pool's title.
- The withheld papers carry their identifiers, not only their titles.
- A failed read offers *Try again*, and each read clears the message before it.
