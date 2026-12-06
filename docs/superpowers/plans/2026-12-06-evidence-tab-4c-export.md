# Evidence weight tab, plan 4c: consent and the export of appraisals

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** a reviewer exports their appraisals, and the machine runs they
may see, as one `bmlib.rob_appraisals` file, after consenting; a later
export sends only what changed.

**Architecture:** migration 19 gives every appraisal and run a UUID and
adds the export record. The core maps stored rows onto bmlib's
`AppraisalFile` types (`export_map.rs`), chooses what a reviewer's export
holds and what changed since their last one by a digest of each record
(`appraisal_export.rs`), and bmlib's writer makes the bytes. One command
shows the save dialog in Rust, writes the file and only then records the
export. Consent is three columns migration 18 already has, written by
two commands; Settings shows it under *Reviewers*.

**Tech Stack:** Rust 2021, Tauri 2 (`tauri-plugin-dialog`, already in),
bmlib re-pinned to `16b645c2` (PR #827's merge), Svelte 5, TypeScript,
vitest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-04-evidence-reviewers-export-design.md`
(cited as *design*), §5, §7 and §9 point 3. The file's format is bmlib's
`docs/manual/appraisal_file.md` (cited as *manual*); where it and design §6
differ, the manual holds.

## Global Constraints

- The app does not build the JSON: every file goes through
  `bmlib::quality::appraisal_file::write_appraisal_file` (design §7).
- No full text, no path, no URL in the file; the webview never holds the
  path the dialog gave (design §6, §7).
- The display name leaves the device only with the reviewer's tick
  (design §2).
- An export is recorded only after the file is written and closed; a
  failed write records nothing and says why (design §7).
- Nothing is cut or dropped without a visible note (house rule 6).
- A paired run of an unrevealed appraisal never reaches the file (design §7).
- The suggested name is `studyanalyzer-appraisals-YYYY-MM-DDTHHMMSSZ.json`
  (date and time, so a second export that day does not suggest the first's
  name), never the reviewer's name (design §7).
- Consent text version 1, the design §5 draft verbatim.

## Decisions this plan makes (design §10, and what it left open)

- **The pin** is `16b645c2`. bmlib PR #832 (the reader refuses a repeated
  member name) is the reader's and can come with a later pin.
- **UUIDs** (`evidence_appraisals.uuid`, `evidence_runs.uuid`): a nullable
  column with a unique index; the migration gives every existing row a
  `Uuid::new_v4()`, once, and both inserts set one. A row without one is
  `Corrupt` at export.
- **A stored run maps from its step rows** (`stored_design`,
  `stored_outcomes`, `stored_domain`, `stored_outcome_result`), not from
  bmlib's `EvidenceWeight` JSON. A failed escalation's kept row is not
  sent: the format allows a `result` only on a done step, and the step's
  `failure` says what is missing.
- **The text's SHA-256** is of `CanonicalText.text` as UTF-8 (the manual).
- **Times** are stored as SQLite's `YYYY-MM-DD HH:MM:SS` (UTC) and written
  as `YYYY-MM-DDTHH:MM:SSZ`; bmlib's writer refuses anything else.
- **A PPR accession** kept in `papers.pmid` goes to the file's `ppr`
  (`retrieval::split_pmid`). An empty title is `null`.
- **The digest** of a record is the SHA-256 of `serde_json::to_vec` of its
  bmlib type. It changes when the record or bmlib's form of it changes, so
  a re-pin may resend records; a later file's copy replaces an earlier one.
- **What an export holds** (design §7): each of the reviewer's appraisals
  with `confirmed_at`; each paired run of those that are revealed; each
  unpaired run the reviewer has a shown mark on. `paired_runs` names every
  paired run, sent or not; `compared_run` is the latest paired run once the
  appraisal is revealed, else `null`.
- **An answer to a question the rules no longer have**, on a version
  stamped with the current algorithm version (`refresh_editable` can leave
  one after a re-pin), cannot be in the file: bmlib's writer refuses it.
  It is left out, counted, logged and named in the export's notice
  (`left_out`); it stays in the database.
- **The producer** is `StudyAnalyzer`, the workspace version, and the
  pinned bmlib's git revision read from the root `Cargo.toml`
  (`config::bmlib_rev`), as bmlib exports no version.
- **Consent** is valid when `consent_version` equals `CONSENT_VERSION` and
  `consented_at` is set. `give_consent` stamps the time each time (also on
  a change of the name tick: the file's `given_at` is when this text and
  this tick were agreed). Withdrawing clears all three columns.
- **Who exports** is the reviewer the gate gives (`reviewers::appraising`),
  so on a shared install nobody exports the last person's appraisals
  without choosing themselves first. No command takes a reviewer id.
- **Nothing to send:** *Nothing new since your last export (date)*, or
  *Nothing to export yet* when there was none; no dialog (design §7). A
  full export with nothing at all says the same, by whether an export was
  ever recorded.
- **Phones:** the export is refused in words (`cfg(not(desktop))`), as
  the library's folder picker is (design §2, non-goal).

## Review Focus

- A paper with no identifier (pasted text): its `paper` holds only `text`,
  and `title` when it is not empty.
- A reviewer's pre-4b appraisal (`expertise_at_start` NULL): `null`, never
  guessed.
- A write that fails (a folder that went away): nothing recorded, the next
  incremental export still holds the records.
- An unrevealed blind appraisal: exported with its answers, its paired run
  absent from `machine_runs`.
- Two reviewers on one install: B's export holds nothing of A's, and A's
  export record does not make B's incremental empty.

---

### Task 1: the re-pin, migration 19 and the UUIDs

**Files:** `Cargo.toml`, `Cargo.lock`, `crates/studyanalyzer-core/src/schema.rs`,
`appraisal_store.rs` (`start_appraisal`), `evidence_store.rs` (`insert_run`).

- [ ] `rev = "16b645c2"`; the workspace builds and its tests pass.
- [ ] Migration 19 (`migrate_v19`, a function as `migrate_v11`): add
  `uuid TEXT` to both tables, give each row a UUID, unique indexes
  `evidence_appraisals_uuid` and `evidence_runs_uuid`, and

  ```sql
  CREATE TABLE evidence_exports (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE,
    reviewer_id INTEGER NOT NULL REFERENCES reviewers(id),
    kind TEXT NOT NULL CHECK (kind IN ('incremental', 'full')), exported_at TEXT NOT NULL)
  CREATE TABLE evidence_export_records (
    export_id INTEGER NOT NULL REFERENCES evidence_exports(id) ON DELETE CASCADE,
    record TEXT NOT NULL CHECK (record IN ('appraisal', 'run')),
    uuid TEXT NOT NULL, digest TEXT NOT NULL, UNIQUE (export_id, record, uuid))
  ```
- [ ] Tests: `versions_are_sequential` to 19; `a_new_appraisal_and_run_have_uuids`
  (two of each differ, each parses as a UUID); `migration_19_gives_stored_rows_uuids`
  (rows inserted at version 18, migrated, each has a distinct UUID).

### Task 2: consent

**Files:** `config.rs`, `reviewers.rs`.

**Produces:**
- `config::CONSENT_VERSION: u32 = 1`, `config::CONSENT_TEXT: &str` (design
  §5's draft), `config::CONSENT_FIRST: &str`.
- `Reviewer` gains `consented_at: Option<String>` (set only for a consent
  to the current text) and `name_in_export: bool`; `ReviewersView` gains
  `consent_text: &'static str`.
- `reviewers::give_consent(db, reviewer: i64, name_in_export: bool) -> Result<(), StoreError>`
- `reviewers::withdraw_consent(db, reviewer: i64) -> Result<(), StoreError>`
- `reviewers::reviewer(db, id) -> Result<Reviewer, StoreError>` (`NotFound`).

- [ ] Tests: `consent_is_given_changed_and_withdrawn` (not consented at
  first; given with the tick off; given again with it on; withdrawn clears
  both); `a_consent_to_an_earlier_text_asks_again` (`consent_version` 0 in
  SQL reads as not consented); no such reviewer is `NotFound`.

### Task 3: stored rows as bmlib's records

**Files:** create `crates/studyanalyzer-core/src/export_map.rs`; `lib.rs`;
`retrieval.rs` (`split_pmid` becomes `pub(crate)`).

**Produces:**
- `export_map::appraisal_record(db, appraisal_id: i64) -> Result<(Appraisal, usize), StoreError>`
  (the record and how many answers were left out).
- `export_map::run_record(db, run_id: i64) -> Result<MachineRun, StoreError>`
- `export_map::utc(stored: &str) -> String`

Every name bmlib's enums do not have (a level, a judgement, an answer, an
expertise) is `Corrupt`, naming the record. A mark's and a quote's `text`
is the span's slice of the record's canonical text, by code points.
`ReaderDomain`s are the union of a version's answer and domain rows, by
domain (D1–D5) and within a domain by outcome. A measurement's passages
keep their roles (`named`, `result`, `second_look`), an analysis's
`planned` and `reported`.

- [ ] Tests (a stored appraisal and runs made through the stores, as
  `evidence_view`'s tests make them): `an_appraisal_maps_whole` (times,
  outcomes with `from_proposed`, a mark's text, a tick, an override and
  note, an overall with its ladder, both versions after a revision);
  `a_dropped_question_is_left_out_and_counted`; `a_run_maps_whole` (design,
  outcomes, D1–D5 with D5's facts, an escalation, quotes with roles);
  `a_failed_step_has_its_failure_and_no_result`;
  `a_paper_without_identifiers_has_only_its_text`;
  `a_preprint_accession_is_the_ppr`.

### Task 4: what an export holds, and its record

**Files:** create `crates/studyanalyzer-core/src/appraisal_export.rs`; `lib.rs`; `config.rs` (`bmlib_rev`).

**Produces:**
```rust
pub struct PendingExport { pub bytes: Vec<u8>, pub uuid: String, pub full: bool,
    pub exported_at: String, pub records: Vec<ExportedRecord>,
    pub appraisals: usize, pub runs: usize, pub left_out: usize }
pub struct ExportedRecord { pub record: &'static str, pub uuid: String, pub digest: String }
pub enum Built { Nothing { last: Option<String> }, File(PendingExport) }
pub fn build_export(db, reviewer: i64, full: bool) -> Result<Built, StoreError>
pub fn record_export(db, reviewer: i64, export: &PendingExport) -> Result<(), StoreError>
```
`build_export` reads in one transaction; without a valid consent it is
`Invalid(CONSENT_FIRST)`. What bmlib's writer refuses is `Corrupt` with its
message.

- [ ] Tests: `a_first_export_holds_everything_and_reads_back` (bmlib's
  `read_appraisal_file` accepts the bytes; the appraisal, its paired run and
  a shown unpaired run are there; `rules_not_checked` is empty);
  `an_unrevealed_appraisal_goes_without_its_run`;
  `an_unconfirmed_appraisal_is_not_exported`;
  `an_incremental_export_holds_only_what_changed` (nothing after a recorded
  export; after one more answer, that appraisal alone);
  `an_export_not_recorded_is_sent_again`;
  `a_full_export_holds_everything_again`;
  `another_reviewer_s_records_stay_out`;
  `the_name_goes_only_with_the_tick`; `no_consent_no_export`;
  `the_pinned_bmlib_is_named` (`bmlib_rev()` is the root manifest's).

### Task 5: the commands

**Files:** `src-tauri/src/reviewer_commands.rs`, `lib.rs`, `contract.rs`,
`src/lib/fixtures/ipc_contract.json`.

**Produces:** `give_consent(nameIncluded: boolean) -> ReviewersView`,
`withdraw_consent() -> ReviewersView`,
`export_appraisals(full: boolean) -> ExportOutcome`:

```rust
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ExportOutcome { NothingNew { last: Option<String> }, Cancelled,
    Written { appraisals: usize, runs: usize, left_out: usize } }
```
`export_with(s, full, save: impl FnOnce(&str) -> Result<Option<PathBuf>, CommandError>)`
holds the logic, so tests give it a path. The file is created, written and
synced before `record_export`; a record that fails after the write says the
file is written and will be sent again.

- [ ] Tests: `an_export_is_written_and_recorded`; `a_cancelled_dialog_records_nothing`;
  `a_failed_write_records_nothing` (a path in a folder that does not exist);
  `nothing_new_shows_no_dialog` (the `save` closure panics if called);
  `an_export_needs_consent_and_a_chosen_reviewer`; the contract fixture
  gains the three commands, `ExportOutcome` and the view's new fields.

### Task 6: Settings

**Files:** create `src/components/ReviewerExport.svelte`; `Settings.svelte`,
`src/lib/api.ts`, `src/lib/reviewers.ts`, `reviewers.test.ts`,
`contract.test.ts`.

Under *Reviewers*, for the reviewer appraising now (a line asking to choose
one when the view asks): the consent's date, the name tick, *Withdraw
consent*, **Export my appraisals** and **Export all**. Without a consent a
button first shows the text, the tick (off) and *I agree* / *Not now*.
`exportNotice(outcome)` gives the words.

- [ ] Tests: `exportNotice` for each outcome (with and without `last`,
  with `left_out`); the contract's request shapes.

### Task 7: docs and gates

- [ ] `docs/DECISIONS.md` (*Evidence weight export*), HANDOVER (state, the
  hand check), ROADMAP, CLAUDE.md's state line, design pointers; this
  plan's *Changed while building*.
- [ ] Every gate of CLAUDE.md § Gates.

## Changed while building

Built natively in one session on `feat/evidence-export`, with one
independent review of the whole branch at the end. What moved:

- **Tests are fewer and wider** than the task lists name. Task 1's two are
  one (`appraisals_and_runs_have_uuids`); Task 3's paper tests are
  `a_paper_is_named_by_what_it_has`, with `what_the_file_cannot_hold_is_refused`
  added; Task 4 adds `a_record_the_file_cannot_hold_stops_the_export`; Task
  5's cancelled dialog and failed write are `an_export_not_written_records_nothing`.
  Other planned names live in wider tests: Task 4's
  `an_unconfirmed_appraisal_is_not_exported` in
  `an_unrevealed_appraisal_goes_without_its_run`, and
  `an_export_not_recorded_is_sent_again` and
  `a_full_export_holds_everything_again` in
  `an_incremental_export_holds_only_what_changed`; Task 5's
  `nothing_new_shows_no_dialog` in `an_export_is_written_and_recorded` and
  `an_export_needs_consent_and_a_chosen_reviewer`.
- **`export_map::tests::written`** writes each mapped record through
  bmlib's writer and reads it back equal, so the mapping is checked against
  the format in every test, not only in `appraisal_export`'s.
- **An answer the rules do not allow** is left out with one whose question
  they do not have (the writer refuses both).
- **`PendingExport` derives `Eq`**, and `Built::Nothing.last` is the
  reviewer's latest `exported_at`.
- **The contract fixture** has `export_nothing_new`, `export_cancelled` and
  `export_written` (three keys: a JSON list reads as a union in TypeScript).
- **`ReviewerExport.svelte`** closes the consent prompt and drops the last
  notice when the reviewer appraising changes.
- **From the review of the branch** (no blocker): a second look that
  failed is sent as asked (its row says it was never made, since a failed
  look keeps no passages); a failed read of the last export's time is an
  error, not *nothing to export yet*; the name tick goes back to what is
  stored when storing it fails; an export's notice is dropped when the
  reviewer changed while it ran. Left as it is: `write_whole` writes
  straight into the chosen file, since a sandboxed build is granted that
  file only, not a temporary one beside it.
- **From the final check** (no blocker): a file opened but not written
  whole is removed; the *written but not recorded* error says what the
  file holds; `PendingExport` carries its `reviewer_id` and
  `record_export` takes no other; `name_in_export` reads true only with a
  valid consent; a version under other rules and a refused file's records
  are logged. Tests added: the migration over a stored appraisal, a
  version under other rules, an answer the rules do not allow, wording by
  code points, every expertise level, the latest copy sent, and the
  export outcomes' tags. Left for the maintainer: whether a rename clears
  the name tick (#179).
- **From `/finalcheck`** (no blocker): the suggested name carries the
  time too (`YYYY-MM-DDTHHMMSSZ`), so a second export that day does not
  offer to replace the first's file, whose records are already recorded as
  sent; a failed write over an earlier file says that file is gone; a
  closed save dialog says *Export cancelled: nothing was written.* (on
  Linux a dialog that never opened looks the same). Tests added: a reveal
  and a re-pairing sent on, with the compared run the latest
  (`a_reveal_and_a_re_pairing_are_sent_on`), and Task 2's
  `a_consent_to_an_earlier_text_asks_again`, at the export. Left as an issue: the wording for a consent to an
  earlier text.
- **Not done here:** CLAUDE.md needed no change; the design pointers in
  TAB §1, EW §11 and APP §2 were already there.
