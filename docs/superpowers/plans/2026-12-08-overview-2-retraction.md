# The Overview, step 2: retraction status: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A paper-level retraction axis on every Overview radar, decided by bmlib's `retraction_status` from the Retraction Watch export (downloaded once and kept in the shared paper library), Crossref's `updated-by` relations and PubMed's label.

**Architecture:** Three new core modules: `retraction_store.rs` (the rows: a paper's Crossref answer and publication types, the copy in use, the last failed download), `retraction_watch.rs` (the export: which folder, choosing and accepting a copy, the download, the refresh) and `retraction.rs` (a paper's check and its `RetractionView`). The Overview's reader takes the paper's `RetractionView` and appends the axis to every radar. Tauri holds the built index in memory, refreshes it off the main thread at launch and on an Overview open, and tells the webview by an event; the tab asks for the paper's Crossref check itself (`check_retraction`) and reloads.

**Tech Stack:** Rust (studyanalyzer-core, Tauri 2), Svelte 5 + TypeScript, vitest; bmlib re-pinned to `057cd3dd` (PR #852: `bmlib::library::{ExportStore, ExportCopy, RETRACTION_WATCH_DIR, …}`; `bmlib::publications::retraction_status::{RetractionIndex, retraction_status, crossref_retraction_requests, parse_crossref_retraction_response, CrossrefResult, RetractionVerdict, RetractionEvidence}`).

**Spec:** `docs/superpowers/specs/2026-12-08-overview-retraction-design.md` (cited as §n), step 2 of `2026-12-07-overview-radar-design.md` (cited as O§n). Read both, then `docs/DECISIONS.md` (*Overview*) and bmlib's manual *library*, *The Retraction Watch export*.

## Global Constraints

- CLAUDE.md's coding rules: a doc comment on every item; no magic numbers (constants in `config.rs`); every outward-facing item tested; every error handled, logged and reported in words; nothing truncated (the whole export is indexed); retries with backoff on network calls (`retry::with_backoff`, `RETRIEVAL_ATTEMPTS`, `RETRY_BASE_DELAY`).
- Constants (`config.rs`), values from §5: `RETRACTION_WATCH_URL = "https://api.labs.crossref.org/data/retractionwatch"` (sent with `?mailto=<email>`, URL-encoded); `RETRACTION_WATCH_MAX_AGE_DAYS: i64 = 35`; `RETRACTION_WATCH_MIN_KEEP_RATIO: f64 = 0.95`; `RETRACTION_WATCH_RETRY_HOURS: f64 = 24.0`; `RETRACTION_WATCH_IDLE_SECONDS: u64 = 120` (lite's download timeout, per read); `CROSSREF_CHECK_MAX_AGE_DAYS: f64 = 7.0`; settings keys `RETRACTION_WATCH_IN_USE_KEY = "retraction_watch_in_use"` and `RETRACTION_WATCH_FAILED_KEY = "retraction_watch_failed"`.
- Never *clear* without the export consulted and Crossref's answer for the DOI (§2): a missing export is never read as empty; a failed Crossref request is never *not known*.
- *Unchecked* is a gap on the axis, never a point (§2, O§2). Categories worst → best: `retracted`, `concern`, `clear` (§5.5), at (*i*+1)/*n*.
- While no index is built this launch the axis is a gap reading *Waiting for the Retraction Watch database to download…*, with no verdict at all (§5.5).
- A shrunken (< 95 % of the copy in use) or unbuildable copy never replaces the one in use (§5.2). Only superseded export copies are ever removed, by bmlib's `remove_unused` (§4.3); nothing under `papers/` is touched.
- No path from the network is followed: copy names come from bmlib (§6).
- Gates (CLAUDE.md § Gates) pass before each commit: `pnpm run check:web`, `pnpm run test:web`, `pnpm exec vite build`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace`.

## Changed from the design (builder's calls, recorded in DECISIONS)

- **Publication types are looked up at the first retraction check**, not saved at open (§5.3): one code path for papers old and new (a paper opened before the migration needs this path anyway), and `open.rs` stays untouched. A lookup that does not fully answer stores nothing and is asked again at the next check.
- **A stale copy is used while its successor downloads**, and a refused or failed download keeps it in use (§5.1 keeps the old copy): the axis then shows a verdict with its *data as of* date. *Waiting…* is only for a launch with no usable copy yet.

## Changed while building

The Interfaces below are the plan as written; the code differs as follows.

- Signatures gained `attempts` and `base_delay` (`download`, `refresh`, `check_paper`), `email_set` (`retraction_view`); `Places` has `in_library`; `Unanswered` has `NoEmail` and `LabelNotLookedUp`. Only 408, 429 and 5xx (and transport failures) are retried; a 404 is not.
- `check_paper` returns the record lookup's failure in words, which `check_retraction` reports; a lookup bmlib refuses settles as no types. While the types are not stored, *clear* is withheld.
- The slot's field is `index`, and it has `waits_on_email`; `RetractionWatchStatus` has no `downloading`. `wants_refresh` refreshes `NoEmail` only once an email is set, `Unusable` and a stale copy only after `RETRACTION_WATCH_RETRY_HOURS`, or a stale copy kept for want of an email at once once one is set.
- Once a library copy is in use the app's own `retraction-watch/` folder is removed whole (not `remove_unused` on it). A download that cannot be saved is used this launch but not put in use.
- `checkOnce` was built as `shouldCheck(view, checked): boolean`; `ipc_requests.json` is untouched (the argument keys are pinned in `contract.rs` and `contract.test.ts`). The tab says *Checking the retraction sources…*.
- Identifiers are read with `paper_identifiers` (not `stored_ids`).

## Review Focus

1. **A 65 MB body**: bmlib's `get()` reads through `read_to_vec`, which `ureq` caps at 10 MB. The download must use `get_with_headers_stream` and read the stream whole (Task 3 test `a_large_body_is_read_whole`, 11 MB through a fake stream).
2. **The same failure every launch**: a failed download is not tried again for 24 h, across relaunches (stored, not in memory) (Task 3 test `a_recent_failure_is_not_retried`).
3. **A copy another app saved that is broken or short** (digest mismatch, a cut-off CSV): it is skipped and the next copy used, never the bytes (Task 3 test `a_broken_newest_copy_falls_back`).
4. **The paper's DOI changed since its Crossref answer** (a record identifier replaced by the document's): the stored answer is for another DOI, so it is due again and not used (Task 2 test `an_answer_for_another_doi_is_not_the_papers`).
5. **A check that keeps failing**: the tab asks once per mount, so a failed Crossref request reads *Crossref could not be reached: …* and does not loop (Task 5 vitest `checks_once_per_mount`).

---

### Task 1: Re-pin bmlib

**Files:** Modify `Cargo.toml` (`rev`), `Cargo.lock`.

- [ ] **Step 1:** Set `rev = "057cd3dd"` (bmlib PR #852's merge, which also carries #848, a JATS document's encoding). Run `cargo update -p bmlib`, then every Rust gate. Expected: all pass; fix any API change at its caller.
- [ ] **Step 2: Commit** `chore: re-pin bmlib to 057cd3dd (the Retraction Watch export in the library)`.

### Task 2: The stored rows

**Files:**
- Create: `crates/studyanalyzer-core/src/retraction_store.rs` (register in `lib.rs`)
- Modify: `crates/studyanalyzer-core/src/schema.rs` (migration 21), `crates/studyanalyzer-core/src/config.rs` (constants above)

**Interfaces:**
- Produces:
  - `pub struct StoredCrossref { pub doi: String, pub asked_at: String, pub fresh: bool, pub answer: Result<(u16, Vec<u8>), String> }` (`fresh`: younger than `CROSSREF_CHECK_MAX_AGE_DAYS` **and** not a failure, computed in SQL with `julianday`).
  - `pub fn crossref_answer(db: &mut dyn Db, paper: &PaperId, doi: &str) -> Result<Option<StoredCrossref>, StoreError>`: `None` when none is stored **for this DOI** (normalised with bmlib's `normalize_doi` on both sides).
  - `pub fn save_crossref(db, paper, doi: &str, answer: Result<(u16, &[u8]), &str>) -> Result<(), StoreError>`: replaces the paper's row.
  - `pub fn publication_types(db, paper) -> Result<Option<Vec<String>>, StoreError>`; `pub fn save_publication_types(db, paper, types: &[String]) -> Result<(), StoreError>`.
  - `pub struct InUse { pub sha256: String, pub notices: usize }`; `pub fn export_in_use(db) -> Result<Option<InUse>, StoreError>`; `pub fn set_export_in_use(db, &InUse) -> Result<(), StoreError>` (JSON under `RETRACTION_WATCH_IN_USE_KEY`; unreadable JSON is `Corrupt`).
  - `pub fn recent_failure(db) -> Result<Option<String>, StoreError>`: the stored reason when the failure is younger than `RETRACTION_WATCH_RETRY_HOURS`; `pub fn set_failure(db, reason: &str)`; `pub fn clear_failure(db)` (JSON `{"at": datetime('now'), "reason": …}` under `RETRACTION_WATCH_FAILED_KEY`).
  - `pub fn today(db) -> Result<String, StoreError>`: SQLite's `date('now')`.

- [ ] **Step 1: Write the failing tests** (in `retraction_store.rs`, on `open_memory_store()` and a paper from `create_paper`):
  - `a_saved_answer_reads_back_fresh`: `save_crossref(…, "10.1/X", Ok((200, b"{}")))`; `crossref_answer(…, "10.1/x")` is `Some` with `fresh == true`, `answer == Ok((200, b"{}".to_vec()))`.
  - `a_failed_answer_is_never_fresh`: saved `Err("timed out")` → `fresh == false`, `answer == Err("timed out")`.
  - `an_old_answer_is_not_fresh`: after `UPDATE crossref_checks SET asked_at = datetime('now', '-8 days')` → `fresh == false`.
  - `an_answer_for_another_doi_is_not_the_papers`: saved for `10.1/a`, asked for `10.1/b` → `None`.
  - `types_round_trip`: `None` before; `save_publication_types(&["Journal Article", "Retracted Publication"])` → `Some(that)`; an empty list saved is `Some(vec![])`.
  - `in_use_and_failure_round_trip`: `export_in_use` `None`, then set/get; `recent_failure` `None`, `set_failure("x")` → `Some("x")`; the stored `at` moved back 25 h → `None`; `clear_failure` → `None`.
  - `schema::tests::versions_are_sequential` expects `1..=21`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core retraction_store` → FAIL (no module).
- [ ] **Step 3: Implement.** Migration 21, `"retraction checks: Crossref answers and publication types"`:
  ```sql
  CREATE TABLE crossref_checks (paper_id TEXT PRIMARY KEY REFERENCES papers(id) ON DELETE CASCADE,
    doi TEXT NOT NULL, asked_at TEXT NOT NULL DEFAULT (datetime('now')),
    http_status INTEGER, body BLOB, error TEXT,
    CHECK ((error IS NULL) = (http_status IS NOT NULL AND body IS NOT NULL)))
  CREATE TABLE publication_types (paper_id TEXT PRIMARY KEY REFERENCES papers(id) ON DELETE CASCADE,
    types_json TEXT NOT NULL, looked_up_at TEXT NOT NULL DEFAULT (datetime('now')))
  ```
  The raw response is stored, parsed again when read (§5.3).
- [ ] **Step 4: Run** `cargo test -p studyanalyzer-core` → PASS. **Commit** `feat(retraction): store Crossref answers, publication types and the export in use`.

### Task 3: The export

**Files:** Create `crates/studyanalyzer-core/src/retraction_watch.rs` (register in `lib.rs`).

**Interfaces:**
- Consumes: Task 2; bmlib's `ExportStore`, `ExportCopy`, `Installation`, `RetractionIndex`; `library::Configured`, `library::installation` (make it `pub`).
- Produces:
  - `pub struct Places { pub write: ExportStore, pub read_also: Option<ExportStore>, pub who: Installation }` and `pub fn places(configured: &Configured, data_dir: &Path, who: Installation) -> Places`: `None` and `Unreachable` write to `ExportStore::at(data_dir.join(RETRACTION_WATCH_DIR))` (§5.1, §5.4); `Ready` writes to `library.retraction_watch()` and reads the app's own as `read_also`.
  - `pub struct LoadedExport { pub index: RetractionIndex, pub copy: ExportCopy, pub sha256: String, pub from_library: bool }`.
  - `pub fn days_between(earlier: &str, later: &str) -> Option<i64>`: two `YYYY-MM-DD` dates (days-from-civil; `None` for anything else).
  - `pub fn accept(notices: usize, in_use: Option<&InUse>, sha256: &str) -> Result<(), String>`: refused below `RETRACTION_WATCH_MIN_KEEP_RATIO` of `in_use.notices` when the digest differs; the reason names both counts.
  - `pub fn download(http: &dyn HttpClient, email: &str) -> Result<Vec<u8>, String>`: GET `RETRACTION_WATCH_URL?mailto=…` with `get_with_headers_stream`, the body read whole; a non-2xx status or a transport error retried with backoff; the reason in words.
  - `pub struct Refreshed { pub loaded: Option<Arc<LoadedExport>>, pub no_email: bool, pub error: Option<String>, pub problems: Vec<String> }`.
  - `pub fn refresh(db: &mut dyn Db, places: &Places, http: &dyn HttpClient, email: Option<&str>, on_loaded: &mut dyn FnMut(Arc<LoadedExport>)) -> Result<Refreshed, StoreError>`.

- [ ] **Step 1: Write the failing tests** (temp dirs; a fake `HttpClient` whose `get_with_headers_stream` serves given bytes or a status; a tiny valid export CSV built from bmlib's fixture columns — copy the header from `bmlib/tests/fixtures/retraction_status.json`'s index cases):
  - `days_between_counts_days`: `("2026-11-03", "2026-12-08") == Some(35)`, across a leap day `("2028-02-28", "2028-03-01") == Some(2)`, `("x", "2026-12-08") == None`.
  - `places_follow_the_setting`: `None` and `Unreachable` → `write.dir()` under `data_dir`, `read_also` `None`; `Ready` → `write.dir()` under the library, `read_also` the app's.
  - `accept_refuses_a_shrunk_copy`: `accept(94, Some(&InUse{sha256:"a", notices:100}), "b")` is `Err`; `95` is `Ok`; the same digest `Ok` whatever the count; no `in_use` `Ok`.
  - `a_large_body_is_read_whole`: the fake serves 11 MB → `download` returns all 11 MB.
  - `a_fresh_library_copy_is_used_without_download`: a copy saved in the library dated today; `refresh` makes no request (the fake panics on any), `loaded.from_library`, this installation's record names it, `export_in_use` is set.
  - `a_stale_copy_is_used_then_replaced`: a copy dated 40 days ago; `on_loaded` is called with it first, then the download is saved, recorded, `on_loaded` called again with the new one, the old copy removed (`remove_unused`).
  - `a_broken_newest_copy_falls_back`: the newest copy's bytes changed on disk → the older copy is loaded and the problem listed in `problems`.
  - `a_refused_download_keeps_the_old_copy`: the download holds half the notices → `error` names the shrink, the old copy stays in use, `recent_failure` is set.
  - `a_recent_failure_is_not_retried`: `set_failure("x")` and no copy → no request, `error == Some("x")`.
  - `no_email_downloads_nothing`: no copy, `email == None` → no request, `no_email`.
  - `the_own_copy_goes_once_the_library_holds_one`: a library set, a fresh copy in the app's own folder and one saved in the library → the library's is used and the app's own folder holds no copy after.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core retraction_watch` → FAIL.
- [ ] **Step 3: Implement.** `refresh`: (1) list `write` then `read_also`, newest first by `downloaded_on`; the first copy that reads (digest-checked), builds (`RetractionIndex::build(bytes, downloaded_on)`) and passes `accept` is loaded and handed to `on_loaded`; each skipped copy is a line in `problems`; (2) loaded and `days_between(downloaded_on, today) <= RETRACTION_WATCH_MAX_AGE_DAYS` → finish; (3) no email → `no_email`; (4) `recent_failure` → that as `error`; (5) `download`, build, `accept`, `write.save(bytes, today)`, finish with it, `clear_failure`; a failure at any point is `set_failure(reason)`, logged, and the `error`. *Finish*: `record_use`, `set_export_in_use`, `remove_unused(keep)` (its `failed` and `withheld` become `problems`), and when it came from the library, `remove_unused` on the app's own store too, its own record removed first. A non-empty `unknown_natures` is used and listed in `problems` (§5.2). Log each step at info.
- [ ] **Step 4: Run** `cargo test -p studyanalyzer-core` → PASS. **Commit** `feat(retraction): the Retraction Watch export, kept in the library and refreshed`.

### Task 4: A paper's status, and the axis

**Files:**
- Create: `crates/studyanalyzer-core/src/retraction.rs` (register in `lib.rs`)
- Modify: `crates/studyanalyzer-core/src/overview.rs` (the axis), `crates/studyanalyzer-core/src/overview_view.rs` (`OverviewView.retraction`, the axis on every radar)

**Interfaces:**
- Consumes: Tasks 2–3; `retrieval::FullTextSource` (its `lookup`).
- Produces:
  - `pub enum IndexState { Waiting, NoEmail, Unusable(String), Ready(Arc<LoadedExport>) }` (here; Tauri holds it).
  - `pub enum Unanswered { NoCopy { why: String }, NoIdentifier, UnreadNotice { source: String }, NoDoi, NotAsked, CrossrefUnreachable { why: String }, CrossrefNotKnown }`, serde `tag = "kind"`, snake_case.
  - `pub enum RetractionState { Waiting, NoEmail, Judged { status: String, deciding: Option<RetractionEvidence>, unanswered: Vec<Unanswered> } }`, serde `tag = "kind"`, snake_case.
  - `pub struct RetractionView { pub value: AxisValue, pub state: RetractionState, pub data_as_of: Option<String>, pub check_due: bool }`.
  - `pub fn retraction_view(db: &mut dyn Db, paper: &PaperId, index: &IndexState) -> Result<RetractionView, StoreError>`.
  - `pub fn check_paper(db: &mut dyn Db, paper: &PaperId, source: &dyn FullTextSource, http: &dyn HttpClient, email: &str) -> Result<(), StoreError>`: asks Crossref when its answer is missing or not fresh and the paper has a DOI, and looks the record up for its publication types when none are stored and it has a PMID or DOI; stores both (§5.3). A lookup not fully answered stores no types.
  - `overview::retraction_axis() -> AxisSpec` (key `retraction`, categories `["retracted", "concern", "clear"]`); `overview_view(db, paper, reviewer, reveal, retraction: RetractionView)`; `OverviewView.retraction: RetractionView`.

- [ ] **Step 1: Write the failing tests** (in `retraction.rs`; an index built from a two-notice CSV; a fake `FullTextSource` and `HttpClient` counting calls):
  - `waiting_gives_no_verdict`: `IndexState::Waiting` → `state == Waiting`, `value == NotAssessed`, even with a stored Crossref answer that retracts.
  - `a_retraction_in_the_export_is_retracted`: the paper's DOI in the index, Crossref served nothing → `status == "retracted"`, `value` category `retracted` at `1/3`, `deciding.source` the export, `data_as_of` the copy's date.
  - `clear_needs_both_lookups`: index has nothing, Crossref served the DOI with no relations → `clear` at `1.0`; with Crossref not asked → `unchecked`, `NotAsked`, `value == NotAssessed`, `check_due`.
  - `unanswered_in_words`: no DOI → `[NoDoi]` (and `check_due` only with a PMID and no types); a stored failure → `CrossrefUnreachable { why }`; served for no item → `CrossrefNotKnown`; `IndexState::Unusable("x")` → `NoCopy { why: "x" }`.
  - `the_label_retracts`: stored types `["Retracted Publication"]`, export and Crossref clear → `retracted`.
  - `check_paper_asks_only_what_is_due`: a fresh answer and stored types → no request; an old answer → one Crossref request; no types and a PMID → one record lookup; a lookup with a source unreached stores no types.
  - In `overview_view.rs`: `every_radar_has_the_retraction_axis_last`: a paper with an Evidence run and a PRISMA run → each radar's last axis is `retraction` and every shape's last value is the view's `retraction.value`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer-core retraction` → FAIL.
- [ ] **Step 3: Implement.** `retraction_view` reads the paper's DOI and PMID (`stored_ids`), `crossref_answer`, `publication_types`; parses a stored answer with `parse_crossref_retraction_response(status, body, &[doi])` (an error is `Unreachable`); `index.lookup(doi, pmid)`; `retraction_status(…)`; maps `verdict.unanswered` to `Unanswered` (export: `NoCopy`, or `NoIdentifier` when `lookup` gave `None`, or `UnreadNotice`; Crossref: `NoDoi`, `NotAsked`, `CrossrefUnreachable`, `CrossrefNotKnown`, or `UnreadNotice`). `check_paper` sends Crossref's one batch through `http.get` with backoff on transport errors, 429 and 5xx (`HTTP_RETRYABLE_CLIENT_ERRORS`, `HTTP_SERVER_ERROR_MIN`); a DOI bmlib lists as `unsendable` is stored as the failure *this DOI cannot be sent to Crossref*.
- [ ] **Step 4: Run** `cargo test -p studyanalyzer-core` → PASS (fix the Overview tests that build `overview_view` to pass a view). **Commit** `feat(retraction): a paper's retraction status and its Overview axis`.

### Task 5: Tauri and the tab

**Files:**
- Modify: `src-tauri/src/state.rs` (`AppState.retraction: RetractionSlot`), `src-tauri/src/lib.rs` (launch refresh, handler), `src-tauri/src/overview_commands.rs`, `src-tauri/src/contract.rs`, `src/lib/fixtures/ipc_contract.json`, `src/lib/fixtures/ipc_requests.json`
- Modify: `src/lib/api.ts`, `src/lib/overview.ts`, `src/lib/overview.test.ts`, `src/components/OverviewTab.svelte`, `src/components/Radar.svelte`, `src/App.svelte`

**Interfaces:**
- Consumes: Tasks 3–4.
- Produces:
  - `RetractionSlot { state: Mutex<IndexState>, running: AtomicBool, last_try: Mutex<Option<Instant>>, status: Mutex<RetractionWatchStatus> }`; `fn refresh_retraction_watch<R: Runtime>(app: &AppHandle<R>)`: single flight (`running`), off the main thread, sets `state` through `on_loaded` and at the end, emits `RETRACTION_WATCH_EVENT = "retraction-watch"` (no payload) on each change. Started at launch, and by `overview` when the state is `Waiting`/`NoEmail`/`Unusable`, or `Ready` with a stale copy and no try in the last `RETRACTION_WATCH_RETRY_HOURS`.
  - `RetractionWatchStatus { downloading: bool, error: Option<String>, problems: Vec<String> }` (serde); command `retraction_watch_status() -> RetractionWatchStatus`.
  - Command `check_retraction(paper_id: String) -> Result<(), CommandError>`: `check_paper` with `build_service`'s sources and a plain `UreqClient`; no contact email → `invalid_input`.
  - TS: `RetractionView`, `RetractionState`, `Unanswered`, `RetractionWatchStatus`; `checkRetraction(paperId)`, `retractionWatchStatus()`, `onRetractionWatch(cb)`; in `overview.ts`: `retractionLine(r: RetractionView): string` and `retractionStatusLine(s: RetractionWatchStatus): string | null`, `axisLabel("retraction") === "Retraction"`, `valueLabel` for its categories (*Retracted*, *Expression of concern*, *Clear*).

- [ ] **Step 1: Write the failing tests.** Rust (`overview_commands.rs`): `the_view_waits_while_no_index_is_built` (a fresh `temp_state` → `view.retraction.state` is `Waiting`). vitest (`overview.test.ts`):
  - `retractionLine` for `waiting` → `"Waiting for the Retraction Watch database to download…"`; `no_email` → `"Set a contact email in Settings to check retractions"`; `judged` retracted with a deciding export notice dated `2021-03-04` → contains `"Retracted"`, `"Retraction Watch"`, `"2021-03-04"` and `"Retraction Watch data as of 2026-12-08"`; unchecked with `[{kind:"no_doi"},{kind:"crossref_unreachable", why:"timed out"}]` → contains `"no DOI"` and `"Crossref could not be reached: timed out"`.
  - `retractionStatusLine`: `{downloading:false, error:"x", problems:[]}` → `"The Retraction Watch database: x"`; nothing to say → `null`.
  - `checks_once_per_mount`: a helper `checkOnce(view, checked, run)` (exported from `overview.ts`) calls `run` only when `view.retraction.check_due && !checked`.
- [ ] **Step 2: Run** `cargo test -p studyanalyzer` and `pnpm run test:web` → FAIL.
- [ ] **Step 3: Implement.** The commands and contract entries (`"check_retraction": {"paperId": "string"}`, `"retraction_watch_status": {}`; regenerate the fixture as the contract test says; requests in `ipc_requests.json`). The tab: a line *Retraction: ‹retractionLine›* above the radars (shown even with no radar); while `checkRetraction` runs, *Checking Crossref…*, then reload; reload on `onRetractionWatch`. `Radar.svelte` and the table: the `retraction` axis label and row open nothing (§5.5: no tab behind it). `App.svelte`: the status line shows `retractionStatusLine`, read on mount and on the event.
- [ ] **Step 4: Run all gates** → PASS. **Commit** `feat(overview): the retraction axis, the export's refresh and the paper's Crossref check`.

### Task 6: Docs and the PR

- [ ] **Step 1:** `docs/DECISIONS.md` *Overview*: the two changes above, the slot's refresh rule, *Waiting* only without a usable copy. `HANDOVER.md`: State (the pin, step 2 merged), the hand check owed (a first launch downloads; a second app's copy is used; Wi-Fi off; a retracted paper, e.g. DOI `10.1016/S0140-6736(20)31180-6`; no contact email; no DOI), test counts. `ROADMAP.md`: step 2 out. The design's status line: *built*. Reflow; run every gate.
- [ ] **Step 2: Commit, push, open the PR** against `main`, naming the design, bmlib #852 and lite #854.
