# Evidence weight tab, plan 4b: reviewers and per-reviewer blinding

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** an install has named reviewers. The Evidence weight tab knows who
is appraising, and blinding is judged per reviewer: what one reviewer
answered or was shown never reaches another's screen.

**Architecture:** migration 18 adds `reviewers` and `evidence_shown_marks`
(run, reviewer, first shown at), puts a reviewer on every appraisal, and
drops `evidence_runs.first_shown_at`. Every core read that decides
blindness, entry or what is listed takes the reviewer's id. The commands
get that id from one gate (`reviewers::appraising`) and refuse an appraisal
that is not the current reviewer's. The webview asks *Who is appraising?*
when the gate says so. Logic in `crates/studyanalyzer-core`, thin commands
in `src-tauri`, Svelte 5 in `src/`.

**Tech Stack:** Rust 2021, Tauri 2, bmlib (pin unchanged), Svelte 5,
TypeScript, vitest. No new dependency (`uuid` is in the workspace).

**Spec:** `docs/superpowers/specs/2026-12-04-evidence-reviewers-export-design.md`
(cited as *design*), §3, §4 and §9 point 2. It stands on
`2026-11-26-evidence-appraisal-design.md` (APP) and plan
`2026-11-26-evidence-tab-3-appraisal.md`, whose code this changes:
`evidence_store.rs`, `appraisal_store.rs`, `appraisal_view.rs`,
`evidence_view.rs`, `src-tauri/src/evidence_commands.rs`,
`src-tauri/src/appraisal_commands.rs`, `Interrogator.svelte` (the tab host).

## Decisions this plan makes (design §10, and what it left open)

- **Independent of 4a.** Nothing here reads bmlib's appraisal file, so this
  plan does not wait for bmlib PR #827 and keeps the pin.
- **`first_shown_at` is dropped** (design §10's last point). Migration 18
  copies each value into a mark with no reviewer, then drops the column. A
  run view's `first_shown_at` is the current reviewer's mark. Nothing reads
  the install's earliest mark; 4c can take `min()` of the marks if the file
  wants it.
- **Rows with no reviewer** exist only between the migration and the first
  reviewer. `add_reviewer` gives every such appraisal and mark to the first
  reviewer in its transaction. Every core function that writes one takes a
  reviewer's id, so none is written without.
- **Two rules for a run, not one.** *Servable* to reviewer R (the tab's
  current run, `evidence_run`): unpaired, or paired with an appraisal of R's
  that is revealed. *Listed* for R (the earlier runs): paired with a
  revealed appraisal of R's; or unpaired and marked shown to R; or unpaired
  with no domain step done. The last keeps a *not covered* or early-failed
  run in the list: it holds no RoB 2 judgement, so it can never get a mark,
  and design §4.3 read to the letter would hide it from everyone.
- **Switching waits for a run** (differs from design §3, which lets a run
  go on across a switch; for the maintainer's sign-off). Today nothing
  leaves the paper screen while a run goes (`navBusy`), and a run's result
  lands in the component that started it. So *Switch* is disabled while
  anything runs or loads, and `choose_reviewer` is refused while the
  evidence slot is busy. A run can then never be marked shown to, or served
  to, a reviewer who did not start it.
- **The gate lives in Rust.** `reviewers::appraising(db, confirmed)` returns
  the current reviewer's id, or `StoreError::Invalid` when there is none or
  when the install has two or more and none was chosen this launch.
  `confirmed` is `AppState::reviewer_confirmed`, set by `choose_reviewer`
  and by an add that chooses. The webview reads `ReviewersView.ask` (the
  same rule) to show the prompt, so it never meets the refusal.
- **Expertise is text**, one of `config::EXPERTISE_LEVELS` (`student`,
  `trainee`, `specialist`, `methodologist`: bmlib's file has the same
  slugs). No enum here; 4c maps to bmlib's `Expertise`. A stored value
  outside the list is shown as stored.
- **Names** are trimmed, 1 to `REVIEWER_NAME_MAX_CHARS` (80) characters,
  unique by `name_key` (the trimmed name, `str::to_lowercase`). A longer
  name is refused, never cut.
- **Edits in Settings reach any reviewer** (rename, expertise). There are
  no accounts (design §2), so nothing could stop it anyway.
- **Consent is 4c's**, with the export that asks for it (design §9 point
  3). Migration 18 only adds its columns (design §9 point 2), so 4c needs
  no change to `reviewers`.
- **One component, two places.** `Reviewers.svelte` is the list with *Add
  reviewer*: in the Evidence tab it chooses (the prompt and *Switch*), in
  Settings it also edits.

## Global Constraints

- CLAUDE.md's coding rules: a doc comment on every function, type and
  method (Rust `///`, TS `/** */`, a Svelte component at the top of its
  script); no magic numbers (constants in `config.rs` / the TS module);
  every error handled, logged and reported; nothing truncated.
- Gates before each commit (repo root): `pnpm run check:web`,
  `pnpm run test:web`, `pnpm exec vite build`, `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace`. Never pipe
  a gate so that its exit code is lost.
- Shell: BSD sed here; scripted edits with `perl -pi -e` or Python, then
  `git diff --stat` and a grep for the old name.
- Every new command is listed in `contract.rs`'s `commands()` and
  `returns`, registered in `lib.rs`, and mirrored in `src/lib/api.ts`;
  every new shape is in `ipc_contract.json` (written by the Rust test,
  read by `contract.test.ts`).
- Another reviewer's appraisal is never served, in any state (design
  §4.3). A reviewer is never deleted (design §2).
- Wording: British spelling, plain words, as the tab's existing labels.

## Review Focus

Each line has its test in the task named.

1. An appraisal id of another reviewer's (a stale webview) sent to any
   appraisal command: refused as *not stored*, before any write (Task 2,
   `another_reviewers_appraisal_is_refused_before_any_write`).
2. A name that differs only by case or outer spaces (`" ÉMILE "` after
   `Émile`): refused as taken; a reviewer renamed to their own name in
   another case is not (Task 1, `names_are_unique_without_case`).
3. The `current_reviewer` setting holding text that is no reviewer's id
   (`"x"`, `"99"`): the tab asks, nothing fails (Task 1,
   `a_setting_naming_no_reviewer_asks`).
4. A database from before this phase with a shown run, an open appraisal
   and a set-aside one on the same paper: the migration succeeds, and the
   first reviewer is not blind on that paper (Task 1,
   `todays_rows_go_to_the_first_reviewer`).
5. A name of 81 characters: refused with the limit named, nothing stored
   (Task 1, `a_name_is_checked`).

---

### Task 1: Reviewers in the store

**Files:**
- Modify: `crates/studyanalyzer-core/src/schema.rs` (migration 18)
- Modify: `crates/studyanalyzer-core/src/config.rs`
- Create: `crates/studyanalyzer-core/src/reviewers.rs`; `lib.rs` (`pub mod`)

**Interfaces — produces:**

```rust
// config.rs
pub const EXPERTISE_LEVELS: [&str; 4] = ["student", "trainee", "specialist", "methodologist"];
pub const REVIEWER_NAME_MAX_CHARS: usize = 80;
pub const CURRENT_REVIEWER_KEY: &str = "current_reviewer";
pub const CHOOSE_REVIEWER_FIRST: &str = "Choose who is appraising first.";

// reviewers.rs
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reviewer {
    pub id: i64,
    #[serde(skip)] pub uuid: String,   // never sent to the webview
    pub name: String,
    pub expertise: String,
    pub created_at: String,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewersView { pub reviewers: Vec<Reviewer>, pub current: Option<i64>, pub ask: bool }

pub fn add_reviewer(db: &mut dyn Db, name: &str, expertise: &str) -> Result<i64, StoreError>;
pub fn update_reviewer(db: &mut dyn Db, id: i64, name: &str, expertise: &str) -> Result<(), StoreError>;
pub fn reviewers(db: &mut dyn Db) -> Result<Vec<Reviewer>, StoreError>;          // oldest first
pub fn current_reviewer(db: &mut dyn Db) -> Result<Option<i64>, StoreError>;
pub fn choose_reviewer(db: &mut dyn Db, id: i64) -> Result<(), StoreError>;
pub fn reviewers_view(db: &mut dyn Db, confirmed: bool) -> Result<ReviewersView, StoreError>;
pub fn appraising(db: &mut dyn Db, confirmed: bool) -> Result<i64, StoreError>;
#[cfg(test)] pub(crate) mod tests { pub(crate) fn me(c: &mut Connection) -> i64; }  // the first reviewer, added if none
```

Migration 18, `"reviewers, and what each was shown"`, in this order:

```sql
CREATE TABLE reviewers (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, expertise TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  consented_at TEXT, consent_version INTEGER,
  name_in_export INTEGER NOT NULL DEFAULT 0 CHECK (name_in_export IN (0, 1)))
ALTER TABLE evidence_appraisals ADD COLUMN reviewer_id INTEGER REFERENCES reviewers(id)
ALTER TABLE evidence_appraisals ADD COLUMN expertise_at_start TEXT
DROP INDEX evidence_appraisals_open
CREATE UNIQUE INDEX evidence_appraisals_open
  ON evidence_appraisals(paper_id, reviewer_id) WHERE set_aside_at IS NULL
CREATE TABLE evidence_shown_marks (
  run_id INTEGER NOT NULL REFERENCES evidence_runs(id) ON DELETE CASCADE,
  reviewer_id INTEGER REFERENCES reviewers(id), first_shown_at TEXT NOT NULL,
  UNIQUE (run_id, reviewer_id))
INSERT INTO evidence_shown_marks (run_id, first_shown_at)
  SELECT id, first_shown_at FROM evidence_runs WHERE first_shown_at IS NOT NULL
```

Task 2 appends the migration's last statement, `ALTER TABLE evidence_runs
DROP COLUMN first_shown_at`, when it moves the column's readers and writers
to the marks; until then they keep using the column.

Rules the signatures do not say:

- `add_reviewer` / `update_reviewer` refuse (`StoreError::Invalid`, the
  message for the user) a blank name (*A reviewer needs a name.*), one over
  the limit (*A reviewer's name can be at most 80 characters.*, the number
  from the constant), a taken one (*There is already a reviewer named
  ‹name›.*, the stored spelling) and an expertise outside
  `EXPERTISE_LEVELS`. `update_reviewer` on no such reviewer is `NotFound`.
- `add_reviewer` makes the UUID (`Uuid::new_v4()`, its lower-case
  hyphenated text). When it adds the **first** reviewer it also, in the
  same transaction, sets `reviewer_id` on every appraisal and mark that has
  none and makes that reviewer current. A later add changes neither.
- `current_reviewer`: the setting's id when it names a stored reviewer;
  otherwise `None`, with a `log::warn!` when the setting holds anything.
- `reviewers_view`: `ask` is `current.is_none() || (reviewers.len() > 1 &&
  !confirmed)`. `appraising` returns the current id, or
  `Invalid(CHOOSE_REVIEWER_FIRST)` exactly when `ask` would be true.

- [ ] **Step 1: the failing tests** (`reviewers.rs`, and the migration's in
  `evidence_store.rs` beside `migrations().into_iter().take(16)`):
  - `a_reviewer_is_added_and_listed`: fields as given, `uuid` 36 characters
    and equal to its own lower case, two reviewers' UUIDs differ, listed
    oldest first.
  - `a_name_is_checked`: `""`, `"   "`, 81 × `"a"`, expertise `"guru"` are
    `Invalid` and store nothing; 80 × `"a"` and `"  Ada  "` (stored `Ada`)
    are taken.
  - `names_are_unique_without_case`: after `Émile`, `" ÉMILE "` is
    `Invalid` naming `Émile`; `update_reviewer(id, "ÉMILE", …)` on Émile's
    own id succeeds; renaming a second reviewer to `émile` is `Invalid`.
  - `the_first_reviewer_is_current_and_later_ones_are_not`.
  - `a_setting_naming_no_reviewer_asks`: with the setting `"x"`, then
    `"99"`: `current_reviewer` is `None`, `reviewers_view(…, true).ask`.
  - `the_gate`: none → `Invalid(CHOOSE_REVIEWER_FIRST)`; one →
    its id with `confirmed` false; two, unconfirmed → `Invalid`; two,
    confirmed → the current id; `choose_reviewer(99)` → `NotFound`.
  - `todays_rows_go_to_the_first_reviewer`: migrate to 17; store a paper
    with a run whose `first_shown_at` is `'2026-11-25 09:05:00'`, a
    set-aside appraisal and an open one; migrate to 18: one mark with that
    time and no reviewer, both appraisals with no reviewer and no
    `expertise_at_start`; add `Ada`: all three rows are hers; add `Ben`:
    still hers.
- [ ] **Step 2:** run `cargo test -p studyanalyzer-core reviewers` and the
  migration test; they fail to compile.
- [ ] **Step 3:** implement the migration (update `versions_are_sequential`),
  the constants and `reviewers.rs`; make the workspace compile again.
- [ ] **Step 4:** `cargo test --workspace` passes.
- [ ] **Step 5:** commit (`feat(evidence): reviewers in the store, shown marks per run`).

### Task 2: Blinding per reviewer, in the core and the commands

**Files:**
- Modify: `crates/studyanalyzer-core/src/schema.rs` (the drop),
  `evidence_store.rs`, `appraisal_store.rs`, `appraisal_view.rs`, `evidence_view.rs`,
  `appraisal_rows.rs` (the stored appraisal's reviewer), and the tests of
  `evidence.rs` that start appraisals
- Modify: `src-tauri/src/state.rs`, `evidence_commands.rs`,
  `appraisal_commands.rs`, `commands.rs` (test helpers), `contract.rs`
  (its fixture builders)

**Interfaces — consumes** Task 1's `reviewers::appraising` and `tests::me`.
**Produces** (every `reviewer: i64` is a stored reviewer's id):

```rust
// evidence_store.rs
pub fn mark_shown(db: &mut dyn Db, run_id: i64, reviewer: i64) -> Result<bool, StoreError>;
pub fn shown_at(db: &mut dyn Db, run_id: i64, reviewer: i64) -> Result<Option<String>, StoreError>;
pub fn any_shown(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<bool, StoreError>;
pub fn is_hidden_from(db: &mut dyn Db, run_id: i64, reviewer: i64) -> Result<bool, StoreError>; // not servable
pub fn latest_run(db: &mut dyn Db, paper: &PaperId, canonical_id: i64, reviewer: i64) -> Result<Option<i64>, StoreError>; // servable
pub fn runs(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<Vec<EvidenceRunSummary>, StoreError>; // listed
// is_hidden(db, run_id) stays as it is: the driver's check that a paired run is its appraisal's to continue.

// appraisal_store.rs
pub fn start_appraisal(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<i64, StoreError>;
pub fn open_appraisal(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<Option<i64>, StoreError>;
pub fn reviewer_of(db: &mut dyn Db, appraisal_id: i64) -> Result<Option<i64>, StoreError>; // NotFound: no such appraisal

// appraisal_view.rs / evidence_view.rs
pub fn opening_appraisal(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<(Option<AppraisalSummary>, Option<DamagedAppraisal>), StoreError>;
pub fn evidence_run_view(db: &mut dyn Db, run_id: i64, reviewer: i64) -> Result<EvidenceRunView, StoreError>;
pub fn evidence_view(db: &mut dyn Db, paper: &PaperId, reviewer: i64) -> Result<EvidenceView, StoreError>;

// src-tauri/src/state.rs
pub reviewer_confirmed: AtomicBool,   // a reviewer was chosen this launch

// src-tauri/src/commands.rs
/// The reviewer appraising now (`reviewers::appraising` with the launch's flag).
pub(crate) fn appraising(s: &AppState, db: &mut dyn Db) -> Result<i64, CommandError>;
```

Rules:

- Migration 18 gains its last statement (Task 1), and
  `StoredEvidenceRun.first_shown_at` goes; the migration test also asserts
  that `evidence_runs` has no `first_shown_at` column.
- *Servable* and *listed* are the two rules of this plan's decisions, each
  one SQL condition on `evidence_runs` beside `NOT_HIDDEN`.
- `mark_shown(run, r)` inserts r's mark when r has none on the run and a
  domain step is done, and returns whether it did. Marking an unpaired run
  clears `blind` on **r's** open, unrevealed appraisal of that paper, first
  (as today), and on no one else's.
- `any_shown(paper, r)`: r has a mark on any run of the paper, paired or
  not (a reveal marks the paired run, so r's next appraisal is not blind).
- `start_appraisal` stores the reviewer and their expertise now as
  `expertise_at_start`; *one open appraisal* is per paper and reviewer.
- `evidence_run_view` is `NotFound` for a run `is_hidden_from` the reviewer.
  `EvidenceRunView.first_shown_at` is `shown_at(run, reviewer)`;
  `EvidenceView.appraisal`, `appraisal_error` and `any_shown` are the
  reviewer's.
- Commands: `evidence`, `evidence_run` and `run_evidence` take the reviewer
  from `appraising` first and pass it down (`served`, `paper_view`,
  `evidence_model`). Every appraisal command that names an appraisal first
  checks `reviewer_of(appraisal) == Some(appraising)`; any other is
  `invalid_input(APPRAISAL_NOT_STORED)`, logged, before any read of the
  appraisal or write (`after`, `appraisal_with`, `edit_appraisal` before
  `from_webview`, `set_aside_with`, `run_appraisal_with`).
  `start_appraisal` passes the reviewer. `served` takes it for the mark.

- [ ] **Step 1: the failing tests.** Core (two reviewers `a` = `me`, `b`
  added as `Ben`):
  - `evidence_store`: `a_mark_is_one_reviewers` (a run with D1 done, marked
    for `a`: `shown_at` and `any_shown` true for `a`, `None`/false for `b`;
    a second `mark_shown(run, a)` is false and keeps the time; `b` can mark
    it too); `showing_a_run_unblinds_only_that_reviewers_appraisal` (both
    have a blind open appraisal; `mark_shown(unpaired, b)` leaves `a`'s
    blind); `what_another_reviewer_was_shown_is_not_listed` (`a`'s marked
    unpaired run, `a`'s revealed paired run, a run with only its design
    done: `runs(p, a)` has all three, `runs(p, b)` only the last;
    `latest_run(…, b)` is the newest unpaired one; `is_hidden_from(paired,
    b)`, not from `a`).
  - `appraisal_store`: `one_open_appraisal_per_paper_and_reviewer` (`a` and
    `b` each open one; a second for `a` is `Invalid`);
    `blind_is_judged_per_reviewer` (run marked for `a`: `a` starts not
    blind, `b` blind); `an_appraisal_keeps_its_reviewers_expertise_at_start`
    (started as `student`, the reviewer then made `specialist`: the row
    still says `student`); `reviewer_of` (the id; `NotFound` for 99).
  - `evidence_view`: `the_view_is_the_reviewers` (`a` has an open appraisal
    and a mark: `evidence_view(p, b)` has no appraisal, `any_shown` false,
    and `current` is the unpaired run with `first_shown_at` `None`;
    `evidence_run_view(a's revealed paired run, b)` is `NotFound`).
  - Commands: `the_tab_needs_a_reviewer` (no reviewer: `evidence_with` is
    `invalid_input` with `CHOOSE_REVIEWER_FIRST`; two reviewers and the
    flag unset: the same; flag set: a view);
    `another_reviewers_appraisal_is_refused_before_any_write` (`a`'s
    appraisal, `b` current: `appraisal_with`, an edit, save, reveal, close,
    set aside and run are each `invalid_input(APPRAISAL_NOT_STORED)`, and
    the appraisal's row and its version's rows are unchanged, read by SQL);
    `opening_beside_another_reviewers_mark_offers_the_choice` (run marked
    for `a`; as `b`, `evidence_with` leaves the run unmarked for `b` and
    `any_shown` false; `evidence_run_with` then marks it for `b` only).
- [ ] **Step 2:** they fail to compile.
- [ ] **Step 3:** implement; thread `me(&mut c)` (core tests) and a
  get-or-add reviewer in the command tests' and `contract.rs`'s helpers
  through the existing call sites. Existing tests that set
  `first_shown_at` by SQL insert a mark instead.
- [ ] **Step 4:** `cargo test --workspace`, clippy and `cargo doc` pass;
  `ipc_contract.json` is unchanged (`git diff --stat src/lib/fixtures`).
- [ ] **Step 5:** commit (`feat(evidence): blinding per reviewer`).

### Task 3: The reviewer commands and the IPC contract

**Files:**
- Create: `src-tauri/src/reviewer_commands.rs`; register in `lib.rs`
- Modify: `src-tauri/src/contract.rs`, `src/lib/fixtures/ipc_contract.json`
  (by the test), `src/lib/api.ts`, `src/lib/contract.test.ts`

**Interfaces — produces** (each returns `ReviewersView`):

```rust
#[tauri::command] pub async fn reviewers(app) -> Result<ReviewersView, CommandError>;
#[tauri::command] pub async fn add_reviewer(app, name: String, expertise: String, choose: bool) -> …;
#[tauri::command] pub async fn choose_reviewer(app, reviewer_id: i64) -> …;
#[tauri::command] pub async fn update_reviewer(app, reviewer_id: i64, name: String, expertise: String) -> …;
```

```ts
export interface Reviewer { id: number; name: string; expertise: string; created_at: string }
export interface ReviewersView { reviewers: Reviewer[]; current: number | null; ask: boolean }
export const reviewers = () => invoke<ReviewersView>("reviewers");
export const addReviewer = (name: string, expertise: string, choose: boolean) => …;
export const chooseReviewer = (reviewerId: number) => …;
export const updateReviewer = (reviewerId: number, name: string, expertise: string) => …;
```

Rules: `choose_reviewer`, and `add_reviewer` with `choose`, make that
reviewer current and set `reviewer_confirmed`; the first reviewer added is
current and confirmed whatever `choose` says. Both are refused
(`invalid_input`, `SWITCH_WAITS`: *Stop the machine's assessment, or wait
for it, before changing who is appraising.*) while `evidence_stop` is busy
and the current reviewer would change. What the core refuses is
`invalid_input`; no such reviewer is `invalid_input` (*That reviewer is not
stored.*).

- [ ] **Step 1: failing tests** in `reviewer_commands.rs`:
  `the_first_reviewer_is_chosen` (add with `choose` false: `current` set,
  `ask` false); `a_second_reviewer_asks_until_one_is_chosen` (in a state
  whose flag is unset: `ask` true; `choose_reviewer`: false, and the gate
  passes); `adding_with_choose_switches`; `a_switch_waits_for_a_run` (the
  slot claimed with `try_begin`: choose and add-with-choose refused, the
  current reviewer unchanged; add without choose succeeds);
  `what_the_store_refuses_is_invalid_input` (a blank name, reviewer 99).
  In `contract.rs`: the four commands with their argument kinds, the
  `ReviewersView` return, and a `reviewers_view` fixture (two reviewers,
  the second current, `ask` false). In `contract.test.ts`: `SameKeys` for
  `ReviewersView` and `Reviewer`.
- [ ] **Step 2:** they fail.
- [ ] **Step 3:** implement; regenerate the fixture the way `contract.rs`'s
  header says.
- [ ] **Step 4:** the Rust gates and `pnpm run check:web`,
  `pnpm run test:web` pass.
- [ ] **Step 5:** commit (`feat(evidence): the reviewer commands`).

### Task 4: The tab and Settings

**Files:**
- Create: `src/lib/reviewers.ts`, `src/lib/reviewers.test.ts`,
  `src/components/Reviewers.svelte`
- Modify: `src/lib/appraisalTab.svelte.ts` (+ its test),
  `src/components/Interrogator.svelte`, `src/components/Settings.svelte`

**Interfaces — produces:**

```ts
// reviewers.ts
export const EXPERTISE_LABELS: Record<string, string>; // student: "Student", trainee: "Doctor in training",
                                                       // specialist: "Specialist", methodologist: "Methodologist (systematic reviews)"
export const EXPERTISE_LEVELS: string[];               // the four slugs, in that order
export const REVIEWER_LABELS: { who: "Who is appraising?", first: "Before you appraise, tell the app who you are.",
  add: "Add reviewer", switch: "Switch", appraising: "Appraising:", current: "appraising now", choose: "Choose",
  save: "Save", name: "Name", expertise: "Expertise" };
export function expertiseLabel(slug: string): string;            // the label, or the slug itself when unknown
export function currentReviewer(v: ReviewersView): Reviewer | null;
export function canSwitch(v: ReviewersView): boolean;            // more than one reviewer
// appraisalTab.svelte.ts
reset(): void;   // forgets the appraisal shown (view, text, focus, counts, notice, mark, draft); only called when idle
```

`Reviewers.svelte` props: `view: ReviewersView`, `edit: boolean` (Settings:
each row's name and expertise can be changed and saved), `busy: boolean`,
`onchange: (v: ReviewersView) => void` (after every command that returned a
view), `onerror`, and `oncancel?: () => void` (the tab's *Switch*, shown as
*Cancel*). Rows: name, expertise label, *appraising now* or *Choose*. Below:
name, expertise and *Add reviewer*; in the tab the add passes `choose` true.

The host (`Interrogator.svelte`):

- Opening the Evidence tab reads `api.reviewers()` first. While `ask`, the
  tab's side shows only `REVIEWER_LABELS.first` (no reviewer) or `.who`,
  and `Reviewers` with `edit` false; nothing of the paper's evidence is
  loaded.
- Otherwise a line above the tab: *Appraising: ‹name›*, and *Switch* when
  `canSwitch`, disabled unless the tab is idle (no run, load, write or set
  aside). *Switch* shows the same prompt with *Cancel*.
- After a choice: `machineChosen` and `machineRuns` false,
  `appraisal.reset()`, then the first open (`evidence.open` …) when the
  view was never loaded, else `reloadEvidence()` and `openAppraisal()`.

`Settings.svelte` gets a *Reviewers* section after the paper library:
`Reviewers` with `edit` true, the view read on mount.

- [ ] **Step 1: failing vitest:** `reviewers.test.ts` (`expertiseLabel` of
  each slug and of `"guru"` → `"guru"`; `currentReviewer` with `current`
  null, set, and naming no row; `canSwitch` for 1 and 2);
  `appraisalTab.test.ts`: `reset forgets the appraisal shown` (after an
  open with a draft and a focus: every field of the interface line above
  is null, and `open` of another id then loads it).
- [ ] **Step 2:** they fail.
- [ ] **Step 3:** implement.
- [ ] **Step 4:** `pnpm run check:web`, `pnpm run test:web`,
  `pnpm exec vite build` pass.
- [ ] **Step 5:** commit (`feat(evidence): who is appraising, and Settings' reviewers`).

### Task 5: Docs

- [ ] `docs/DECISIONS.md`: a section *Evidence weight reviewers (plan
  `2026-12-05-evidence-tab-4b-reviewers.md`)* with this plan's decisions as
  built.
- [ ] `HANDOVER.md` (state, next: 4a's merge then 4c; owed: the hand check
  below and the sign-off on *Switching waits for a run*) and `ROADMAP.md`.
- [ ] This plan's *Changed while building*.
- [ ] All gates, then commit, push, PR.

**Hand check owed** (HANDOVER; no agent has a window): first open of the
Evidence tab asks for a name and expertise; the header names the reviewer;
with a second reviewer added in Settings, the next launch asks *Who is
appraising?*; as B, a paper A was shown offers the choice, lists none of
A's shown runs, and *Appraise it yourself first* is blind; A's appraisal
never shows for B, and B's own opens beside A's; *Switch* is disabled while
a run goes; a rename and an expertise change in Settings show in the
header; an existing database's appraisals and shown runs are the first
reviewer's.

## Changed while building

- **The *listed* rule** (Task 2's review). As planned, an unpaired run
  with a domain step done was listed only for a reviewer with a mark on
  that run, so a run nobody was marked on (an upgraded database's run
  never displayed, on an older text) could not be reached again, and A's
  older shown runs stayed hidden from B for ever. Now such a run is listed
  once the reviewer has a mark on **any** run of the paper: they are no
  longer blind on it, so nothing is unblinded. `LISTED` in
  `evidence_store.rs`; test
  `once_shown_a_reviewer_lists_the_papers_unpaired_runs`.
- **Migration 18 in two steps.** Task 1 left `first_shown_at` in place and
  Task 2 appended the drop with the readers' move, so no interim code read
  marks with no reviewer.
- **A switch resets the run state too** (Task 4). The plan reset only the
  appraisal and reloaded the view, which left the previous reviewer's run
  (and its highlights) on screen until the reload landed, and for good if
  it failed. `RunTab.reset()` was added; after a choice the host resets
  both and takes the first-open path.
- **`appraisal_rows.rs` did not change.** `appraisal_store::reviewer_of`
  reads the one column, which also works for a damaged appraisal; 4c adds
  a field when the export needs it.
- **`owned` runs the gate first**, so with no reviewer chosen an appraisal
  command answers *Choose who is appraising first.*, not *not stored*.
- **Continue needs a listed run.** `run_evidence` with a run to continue
  checks it against the reviewer's listed runs; the tab offers Continue
  only on a run it has served, which marks it.
- **Labels.** `REVIEWER_LABELS` gained `cancel` and `heading` (Settings).
- **The final review's fixes.** The reviewer who appraised last had no
  *Choose* at the launch prompt (`appraisingNow`); the paper kept the
  previous reviewer's marks while the prompt showed (now bare); a switch
  was possible while an appraisal write was queued (`AppraisalTab.writing`
  is part of idle, and `reset()` has a generation guard like `RunTab`'s).
- **`AppraisalTab.reset()` keeps the step 1–2 draft.** The plan cleared
  it. It is keyed by its appraisal's id, so only its own reviewer sees it,
  and a switch and back loses nothing typed.
- **The blind guard per reviewer is tested in Rust** (`evidence_store`,
  `evidence_view` and the command tests), not in vitest as design §9 has it:
  the webview never holds another reviewer's rows to guard. It does hold an
  unpaired run the reviewer was never shown (the opening view's `current`),
  so the mode that keeps it off the screen is now `shownMode`, with vitest
  tests (#176).
- **The `/finalcheck` review's fixes.** `add_reviewer_with` chose and
  confirmed a new reviewer whenever the setting named none, a damaged
  setting included, and added and chose in two commits on two connections:
  now `add_chosen_reviewer` does both in one transaction, and only the first
  ever or a chosen add is confirmed. A switch Rust stored but could not
  answer left the previous reviewer's tab on screen behind *Cancel* or a tab
  change: the tab now reads who is appraising on every open and on *Cancel*,
  and resets when it changed. `is_hidden` is `pub(crate)`; a mistyped
  `reviewer_id` is `Corrupt`; `EXPERTISE_LEVELS` is in the contract fixture.
  Tests added: the gate on every evidence and appraisal command, a read as B
  after A's reveal, A's writes against B's rows, an update's expertise.
  Deferred: #176 and #177.
