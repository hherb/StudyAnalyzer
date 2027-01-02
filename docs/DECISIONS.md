# Calls later work builds on

The settled decisions each merged phase left behind, which later work must
respect. They moved here from `HANDOVER.md` on 2026-11-25; their history
before then is in that file's. Add a call here when a phase lands; what is
in flight and what is owed stays in `HANDOVER.md` (the hand checks in
`docs/HAND-CHECKS.md`).

## Phase 2a: storage and intake (plan `2026-10-29-phase2a-scaffold-and-intake.md`)

- **Identifiers** are stored canonical (PMID digits without leading zeros or
  `PPR`+digits; DOI lower-cased; `PMC`+digits). A JATS source's own
  identifiers are recorded too, so one paper opened by PMID and by DOI is
  one paper. An identifier another paper holds is skipped with a notice;
  `attach` refuses a JATS naming another paper (`OpenError::WrongPaper`).
  `open` refuses a document contradicting the stored paper
  (`store::contradiction`, `OpenError::Mismatch`; a lookup keeps the reason
  in `papers.refusal`); the debugging setting `KEEP_MISMATCHED_KEY` opens it
  elsewhere instead, with a notice.
- **The same document again stores no copy** (`open::persist`); an older
  converter's reading of it gets the new text and keeps the confirmation. A
  file or paste without identifiers finds its paper by its bytes
  (`store::holder_of_source`).
- **A lookup** asks for the record first (`retrieval::resolve` → bmlib
  `lookup_record`); typed identifiers win (`request_for`,
  `identifiers::check_fetched`). The record's valid identifiers for the
  fields the typed ones lack are stored on the paper too
  (`Resolved.record_ids`, `store::add_record_identifiers`), marked as the
  record's (`papers.record_ids_json`, migration 12): they find the paper
  but never refuse a document (`contradiction`), and a document's own,
  typed or handed-off identifier replaces one, with a notice (#39). A PPR
  sits in `Identifiers.pmid` (a `shortcut:`; `retrieval::split_pmid`). "No
  free full text" is told from an outage by bmlib's types
  (`retrieval::faulted_exhaustion`). `limit::Limit` (`RETRIEVAL_DEADLINE`,
  120 s) and `LimitedClient` give a total limit and a Cancel that stores
  nothing (`OpenError::Cancelled`).
- **Re-derive** only while nothing points into the text
  (`open::needs_rederive`); a failure is recorded and not retried until the
  converter changes. HTML over 2 M code points or 30 s is
  `IntakeError::Html`; `PdfError::is_the_documents` says whether another
  file helps.
- **Notices** (the paper banner) are stored with the source and shown on
  every open of a text derived from it.
- **`retry::with_backoff`** blocks its thread (`spawn_blocking`); PICO's
  `chat()` calls go through it while **bmlib #561** stands.
- **Hardening**: a newer app's database is refused; a chosen file is read at
  most one byte past `MAX_PDF_BYTES`; `view::span_to_utf16` and
  `utf16_offsets` are the only code-point → UTF-16 conversion.
- **The Rust↔TS contract**: `src-tauri/src/contract.rs` writes every shape
  `src/lib/api.ts` mirrors into `src/lib/fixtures/ipc_contract.json`;
  `contract.test.ts` checks keys and types. A new shape is a key in
  `contract()` plus `SameKeys` rows; a new command goes in `lib.rs`'s
  `handler()`, `commands()`, `api.ts` and the vitest call list together.
  After a deliberate change: `UPDATE_CONTRACT=1 cargo test -p studyanalyzer
  contract`, review the diff, rerun. Requests go the other way (#171):
  `appraisalTab.test.ts` writes what the tab's builders send (the note and
  the cleared mark as literals mirroring `AppraisalDomain.svelte`) to
  `src/lib/fixtures/ipc_requests.json` (`pnpm exec vitest run -u` rewrites
  it), and `contract.rs`'s `webview_requests_decode` decodes each request
  and checks that it reads back unchanged. A request whose spans are UTF-16
  is its own type (`AppraisalEdit<Utf16Span>`; only a `WebviewSpan` reads
  from JSON), converted in the command.

## Releases

- **The macOS download is signed ad hoc, without the entitlements**:

  ```sh
  pnpm tauri build --bundles app,dmg --config \
    '{"bundle":{"macOS":{"signingIdentity":"-","entitlements":null}}}'
  ```

  Without `signingIdentity` only the binary is signed, not the bundle (v0.2.0
  was built so), and `codesign --verify` fails on it. With
  `Entitlements.plist` the app is sandboxed and its data moves to
  `~/Library/Containers`, so a reader who upgrades finds no papers. A
  sandboxed release (App Store, or Developer ID) needs that move solved first.
- The version is in `Cargo.toml`, `package.json` and
  `src-tauri/tauri.conf.json`; `cargo update --workspace --offline` carries it
  to `Cargo.lock`. The tag goes on the merge commit.

## Phase 2b: the Interrogator (plan `2026-11-02-phase2b-interrogator.md`)

- **The log file** takes INFO and above from every crate, DEBUG from bmlib
  and this app only, and no TRACE (`is_logged`, `src-tauri/src/lib.rs`): the
  HTTP client traces each request as sent, the provider's API key in its
  header included, and a key never goes in a plain file. Do not raise a
  level for `ureq` or `ureq_proto`. A file is set aside at `LOG_FILE_BYTES`,
  and `LOG_FILES_KEPT` earlier ones are kept.
- **Dependents**: a text with a conversation turn or a PICO citation is
  never re-derived (`open::has_dependents`); a new analysis that stores
  spans adds its check there. Chunk sets are keyed by text id and only the
  latest text's is kept (`store::save_canonical`,
  `drop_superseded_chunk_set`). A set dropped between an ask's indexing and
  its search is `PassageError::TextReplaced`, "ask again" (#65).
- **Quotes**: the model writes `<q>…</q>` inline; `answer::parse_answer`,
  then `answer::locate` runs `find_passage` on the whole text. An unlocated
  quote keeps its place with `number: None` and its near miss
  (`closestNote`); the shown wording is always the paper's span. An answer
  with no `<q>` has its `“…”` of at least `FALLBACK_QUOTE_MIN_WORDS` (3)
  words taken instead (deepseek-flash ignores the format); an unmatched `“`
  stays text, and an unfound one keeps its words in the answer (#157).
  **`MIN_QUOTE_SIMILARITY` is 0.98** (0.99 before bmlib #651), set by
  `tests/quote_threshold.rs` on `tests/fixtures/quotes.json` (126 cases):
  bmlib's guard refuses any replaced or moved word (the maintainer's call of
  2026-12-23: the wrong arm named once scored 0.993), so the threshold only
  parts a dropped small word from a longer one. Since bmlib #946 a word
  replaced at the quote's very start or end is refused too (*All ... events
  were observed* for the paper's *No ...* scored 0.990 and was cited). An
  article added at the start is let by, unless the paper's word there is a
  number, a negation or a direction (*The ...* for *No ...*, bmlib #949; not
  covered: one further off, *The* for *Not all*). **A quote that starts just
  past a negation and reads as a whole sentence is refused** (bmlib #950, the
  maintainer's call of 2026-12-23, over leaving it and over refusing every
  such quote): the paper's own *Prespecified ... were observed in either
  group.*, from just past its *No*, was an exact match and cited. It reads as
  a sentence when it ends on a full stop (an ellipsis is none) or opens with a
  capital the paper lacks there; a clause without either (*did not*
  `<q>differ significantly</q>`) is cited. The cost, accepted: that clause with
  a closing full stop, the paper's or the answer's own, loses its citation,
  visibly (`quotes.json` labels one such case `expected: false`). So the
  chat's note says a quote could not be *cited from* the paper, not *found in*
  it (design §6.3's example): the refused words may be the paper's own. **A
  quote that runs the paper's exponent into its number is refused** (`103` for
  `10³`, bmlib #528, reason `number`); the reverse is cited, since the paper's
  text may have lost the exponent itself: a PDF's, a MathML power, and a JATS or
  HTML text stored before `jats-8` or `html-2` that something points into (since
  bmlib #952 a `<sup>` or `<sub>` of digits is otherwise printed as `10³`,
  `H₂O`). **A quote may leave out a superscript citation mark** (`mortality.¹²`
  without its `¹²`; bmlib #954, the maintainer's call of 2026-12-26), after
  punctuation, a closing quote mark or bracket, a percent sign, or a word of
  four letters or more. Where the text cannot tell a mark from a value it stays
  refused as a changed number: after a digit or a shorter word (`10³`, `m²`, so
  `RCT¹²` too), and a lone `²` or `³` after any word (`height²`, so
  `mortality²` too). Chinese and Japanese have word lists of their own (the
  maintainer's call of 2026-12-23), written from the languages and not yet
  measured on real papers; Thai, Lao, Khmer and Myanmar refuse any changed
  letter. The cost, accepted: a quote that respells a word (`tumor`) loses its
  citation, visibly.
  A reason bmlib adds goes into `pico_store::CONTRADICTIONS` by hand, or a run
  that stores it reads back as corrupt. A refused quote's reason is stored
  (`quotes.contradiction`) and shown (`contradictionNote`); PICO keeps it too
  (`pico_parts.quotes_contradicted_json`).
- **The Original tab's PDF beside JATS** (PR #105): a looked-up JATS paper
  keeps the PDF bmlib found with it (`sources.pdf_beside`,
  `save_pdf_beside`); `original_pdf` serves it; a failed one leaves a notice
  (`PDF_SEARCH_FAILED`, "may be a passing one" when
  `pdf_failure_may_pass`). A reopen never looks the paper up again. Bot
  screens (MDPI, Europe PMC) answer 403; impersonating a browser was
  refused; PMC's AWS bucket (bmlib #749) covers papers with a PMC ID. An
  "add the PDF you downloaded" route is not built (the maintainer's call).
  A JATS that cannot be read is replaced by the PDF beside it, with a
  notice; when that PDF could not be had or read, the reason adds why, and
  a fault of ours on it leaves the paper waiting (`open_by_identifiers`,
  #106).
- **`interrogate::ask`** returns the conversation id; a stopped or broken
  stream is stored as `Stopped` / `Failed`; an answer cut at `reply_tokens`
  is `Complete` with a notice in `error` (read `status`). `AskError` maps
  through `CommandError::from_ask` (`from_chat`: 401/403 `needs_api_key`,
  404 `invalid_input`).
- **Events** go over a Tauri `Channel` (`AnswerEvent`, `DownloadProgress`,
  `PicoEvent`); the frontend drops events from a run no longer live.
  `StopSlot` gives every run a fresh `AtomicBool`; `api.stopWhilePending`
  re-sends a stop Tauri handled before its command registered (#61). A
  client that wraps another must forward `post_json_stream_with_cancel`.
  A DB connection per command, never held behind a lock while streaming.
- **The Interrogator always shows** a paper with text; an unconfirmed text
  shows earlier conversations and `askBlockedNote`. `paper_view_at` shows
  the text an earlier conversation was held on.
- **The embedder** (`embedder.rs`, `ModelSlot`): the pinned `EMBEDDING_MODEL`
  (F16, 1.1 GB; Q8_0, 0.6 GB on a phone or tablet), downloaded with backoff,
  unloaded on `RunEvent::Exit` and, while idle, on an iOS memory warning;
  `needs_embedder` is the authority. The `embed` feature pulls llama.cpp and
  CMake into every target (phase 4).
- **Keys**: bmlib's `KeyBundle::keyring(KEYCHAIN_SERVICE)`, one item
  `api-keys`, read once per launch; env var fallback
  (`llm_settings::key_source`); `keychain_advice(kind)` says what helps.
- **The window**: `prompt::running_window`; `FIT_CHARS_PER_TOKEN` (3);
  `prompt::reply_tokens` (a quarter of the window, 4096–32768, never above
  the model's output limit) is every call's `max_tokens`. Unknown window and
  no setting → retrieval mode (`UNKNOWN_WINDOW_FIT_TOKENS`,
  `RETRIEVAL_PASSAGES`). A prompt that does not fit is refused, never cut.
  Temperature 0 (none to Anthropic); per-model parameters wait for a need
  (ROADMAP *Later*; #49 closed).
- **The model picker** lists the provider's models (`list_models`), with
  *Other…*; a failed listing is a note under the field.

## Phase 2c: the PICO tab (plan `2026-11-03-phase2c-pico.md`)

- **Storage** (`pico_store.rs`): `pico_runs` → four `pico_parts` →
  `pico_citations` (spans only). `save_run` refuses a shape its check
  contradicts; `run()` reads a contradiction back as `Corrupt`. Every run
  is kept; `latest_run` is the newest on a text.
- **Budget, never a cut** (`pico::budget_chars`): over it the paper is
  condensed once (`prepare`), whole or failed; quotes are located in the
  whole text. Progress comes as `PicoEvent`s (`runningNote`).
- **Retry and stop**: `RequestFailed { retryable: true }` is retried by
  `with_backoff`, never once stopped; a refused key maps by its status. The
  stop is read after every call and before `save_run`. `run_pico` claims
  `AppState.pico_stop` (`StopSlot::try_begin`) and frees it in
  `commands::with_claim`.
- **The tab host keeps the run's state** (`Interrogator.svelte`): auto-run
  once per mount (`shouldAutoRun`), *Extract PICO* by `offerRun`, errors by
  `runFailure`. The card shows each part's confidence, *Mean confidence*
  and the check's `findingsNote`.

## PRISMA 2020 (plan `2026-11-20-prisma-2-tab.md`)

- **Storage is part by part** (`prisma_store.rs`, migration 13): `prisma_runs`
  → `prisma_parts` → `prisma_items` → `prisma_citations` (spans only). Every
  checklist item is shown from exactly one row, the one a non-`recheck` part
  stored; `prisma_store::run` (and so the view) shows no item row of a
  `recheck` part. A text with a PRISMA citation is never re-derived
  (`open::has_dependents`).
- **`save_part` does the follow-ups in its own transaction**, so a crash can
  never skip one and still let the run complete. Items a reply left out get a
  pending `missing` part; when that part's reply leaves some out again, a
  `missing` part is added already failed, naming them. On a condensed paper,
  each key item judged *not reported* gets a pending `recheck` part. A
  `recheck` part's answer is swapped with the item's shown row there too: the
  shown row takes the re-check's answer, the re-check's row keeps the one it
  replaced, and `Recheck.first_judgement` keeps the first. A re-check still
  missing its item gets a failed `recheck` follow-up. A failed part holds no
  items.
  Whether a part was condensed is its assessment's `condensed_from_chars`
  (`save_part` takes no separate flag).
- **Continue** first sets the run's failed parts back to pending
  (`reset_failed`; each keeps its error until it is saved or split, and the
  view still names it as failed), then runs every pending part, on the run's own text and
  model (`continue_uses_run_model` tests the command's choice). It is offered
  for any shown run that is incomplete, not only the current one. A part that
  is still missing items does not stop the drive: the rest runs and the run
  stays incomplete, with the failed part's error naming the items. A stop on
  the last part finishes the run. Opening the tab starts no run while an
  earlier run is incomplete (`earlierIncomplete`).
- **The budget covers the suitability check too**: `budget_chars` takes the
  longer of the longest part prompt and the check's prompt, because the check
  may send the whole paper. A halved `missing` part stays a re-ask.
- **`Part.of` grows** when a part is halved, re-asked or re-checked, so
  `index <= of` always holds. There is no `PRISMA_MISSING_REASKS`: the single
  re-ask is the part's kind.
- **PICO and PRISMA share one run-tab lifecycle**: `runTab.svelte.ts`
  (frontend; PRISMA reloads the view after a failed or stopped run) and
  `stop_slot`, `event_sink` and `stored_view` in `src-tauri`. A third tab
  should use them too.
  `contract.rs`'s `OPTIONAL_ARGS` lists the commands' optional arguments.
- **What the model did besides the checklist** (#152, surface diagnostics):
  the run view's `left_out` (the ids of every `missing` part), `halved` (the
  labels of `split` parts) and `unasked` (each part's `unasked_json`,
  migration 14, from bmlib #808), worded by `prisma.ts`'s `omissionNotes`
  above the notes.
- **Types** (#153): the stored words are `PartKind`, `PartStatus` and
  `RunStatus` (`as_str`/`parse`/`ALL`, serialised as the same words; TS's
  `RUN_STATUSES`); a part's error is `Option<PartError>` (a failed part
  without one, or a done or split part with one, is `Corrupt`), a shown
  item's re-check `Option<Recheck>`, which must name a `recheck` part of the
  same run. The run view's check carries `from_abstract` and `variant`;
  `FailedPartView`'s fields are plain strings. `create_run` takes a partial
  plan (tests); `run_prisma` plans all 42.
- **Continue in the frontend** is `RunTab.continueRun` (an earlier run stays
  shown, also after a stopped or failed Continue); `showRun` drops a stale
  run or text fetch when a later run was chosen (#154). `RunTab.open`
  called while the first load still goes resolves when that load ends, so
  a run opened after it (an Overview click) is never replaced by the
  view's own (#197). A load that a `reset` overtook (the reviewer changed)
  shows nothing, so an `open` made after that reset loads afresh (#195).
- **Continue refuses a model that is not the run's** (`continue_prisma`,
  and `continue_transparency` likewise; `Internal`, #195): the command
  passes the run's own, and no part is stored under a model that did not
  answer it.

## Evidence weight (plan `2026-11-25-evidence-tab-2-tab.md`)

- **Storage is step by step** (`evidence_store.rs`, `evidence_rows.rs`,
  migration 15). A run starts with one pending `design` step. Saving the
  design adds the `outcomes` step, or ends the run as *not covered*. Saving
  the outcomes adds `plan_rob2(n)`'s steps, or ends the run as *no primary
  outcome*. So the driver (`evidence.rs`) runs only what is pending, as in
  PRISMA.
- **A failed step:** a design or outcomes failure ends the call. A failed
  domain or escalation ends the call only when it came from a request (the
  failure is `retryable`, or has an HTTP status): the next step would meet
  the same server. Any other failure (an unreadable reply, a failed
  condensation without a request fault) is stored, and the run goes on.
- **Budget:** one function measures the design prompt, the outcome prompt,
  D1's prompt and the D2-D5 prompts of every outcome known so far. The
  design and outcomes steps use it with no outcomes. The RoB 2 steps use it
  with the run's stored outcomes, so one `Rob2Digests` serves every RoB 2
  step of one call (a Continue condenses again). The design and outcome
  digests are not reused by the domains.
- **Continue on a run made under earlier rules** (any stored version, or
  the ladder settings, differing from the pinned bmlib's) is refused. Such a
  run is shown in full with *Re-run* only: rules must never mix within one
  run.
- **Continue first checks every done escalation** of a current-rules run:
  its outcome's domains are rebuilt and combined with the stored escalation,
  and an error or an overall that differs from the stored one is
  `Store(Corrupt)`, before anything is reset. The check runs only on
  current-rules runs, so old runs stay readable.
- **A step set back to pending loses its stored result** (a D5 with a failed
  second look, an escalation whose domains are re-run). It is replaced by
  the new attempt. A failed design, outcomes or domain step holds no
  result. A failed escalation keeps its outcome's row (overall not assessed,
  with the ladder error) until it is set back.
- **A second look that contradicts itself leaves its measurement undecided**
  (bmlib #960, the maintainer's call of 2026-12-26): `found: false` beside a
  quote that is in the paper is refused and asked for again, and refused twice
  it is a failed second look like any other, with the same note
  (`secondLookNote`: D5 may be more lenient). Before, the measurement read
  missing (5.2 PY, High). An error that every reply's refusal made names each
  (`reply 1: …; reply 2: …`, bmlib #958's second option), in every tab; it is
  stored and shown as text, and nothing here compares a whole message.
- **Stored results are read as text for the view** and turned into bmlib
  types only to hand them back to bmlib (an escalation, combining) on a run
  with the current versions. So an old run's view never depends on today's
  rules.
- **Question ids are checked against bmlib's `questions(domain)` only on
  runs with the current versions.** On an earlier-rules run any non-empty id
  is accepted, and the view gives bmlib's question text only for an id that
  `questions(domain)` still knows (else the id alone).
- **Earlier-rules runs are read without today's vocabulary checks.** Their
  designs, layouts, scales, judgements, answers, D5 facts and verdicts, and
  ladder levels and reasons may be any non-empty name, shown as stored
  (spec §6: never re-judged); on a current-rules run each must be a name
  today's bmlib writes. The escalation's three names (this app's own) are
  checked on every run, and the plan check still compares every run with
  today's `plan_rob2`.
- **The paper weight is the largest stored `ladder_weight`** of the run's
  outcomes (it is what bmlib's `paper_weight` is), shown only for a complete
  `assessed` run with every step done. The view never calls `ladders()`; a
  test pins the equality with bmlib on a current run.
- **`first_shown_at`** (since 4b a mark per reviewer in
  `evidence_shown_marks`; see *Evidence weight reviewers*) is set only if
  still empty, when a run with a done domain step is served: by `evidence`,
  `evidence_run` and also by `run_evidence` on the view it returns (what the
  tab renders), so a run shown straight after finishing is marked too. It is
  stamped then even if the user switched tabs meanwhile: this errs towards
  "not blind", the strict-evidence side.
- **Continue sizes its budget with the run's stored outcomes first**, so a
  window too small is `TooLong` with nothing set back.
- **A run stopped as too long for its window is marked `too_long`**
  (migration 16, #166), by `drive` once the outcomes' longer prompts no
  longer fit and by Continue's first sizing. The tab then offers only
  *Re-run* and says a larger window is needed. The window is the smaller of
  the model's and the user's context-window setting, so changing that
  setting clears every mark (`clear_too_long`): Continue is offered again and
  sizes again before any call. A failed mark is logged and the error is
  still `TooLong`.
- **A newest run that cannot be read is held apart** (#165):
  `EvidenceView.current_error` carries its `Corrupt` message (or a
  wrong-typed value's `DbError::Column`; a failing database still fails the
  view), `current` is null, and the earlier runs are still listed. The tab
  shows the error and offers a new run, but never starts one on its own. The
  run stays stored.
- **An earlier run that cannot be read is a note too** (#241, as the
  Transparency tab's, #195): `evidence_run` answers damage (`store::damage`)
  with the error kind `unreadable`, and the tab says *That evidence weight
  run cannot be read: …. It is kept.* until another run shows. The note is
  above the tab's sides, not on the machine's alone: a click in the Overview
  may leave a blind reviewer on the choice or their appraisal, where a note
  on the machine's side would be out of sight. The Overview's click counts
  such a run as opened, so the run shown before decides the side
  (`opensMachineSide`): nothing new is shown to a blind reviewer.
  `RunTab.serveRun` counts it as not served, so *Show the machine's verdict*
  returns to the choice. The reason is the one the banner gave before, on
  any side. `reloadEvidence`'s serve of a run sent by its id alone still
  goes to the banner (the opening view read that run a moment earlier).
- **Rows are read back as they were written**: outcome, D5 measurement and
  ladder-step positions must be 0, 1, 2…; a quote's contradiction is a name
  bmlib writes (any non-empty name on an earlier-rules run); and
  `save_escalation` refuses an `assessed` whose RoB 2 was not combined with
  its escalation (bmlib's `combine_outcome` layout).
- **The commands are in `src-tauri/src/evidence_commands.rs`**, their own
  file, shaped as PRISMA's. One run at a time (`with_claim` on
  `evidence_stop`); Continue uses the run's stored model.
- **The view checks spans itself** (a citation whose span the paper's text
  cannot give is `Corrupt`, not a missing quote), and `DomainView.name` is
  bmlib's full domain title; the card's short labels come from
  `DOMAIN_LABELS` in the frontend.

## Evidence weight appraisal (plan `2026-11-26-evidence-tab-3-appraisal.md`)

- **bmlib's `allowed_answers(question)`** (PR #821, Rust and Python with a
  contract fixture) is how the reader's screen knows RoB 2 refuses NI on
  3.2. Nothing else of bmlib changed.
- **No new run status.** *Waiting for confirmation* is derived: a paired
  run whose outcomes step is done while its appraisal has no
  `confirmed_at`. A paired run takes its design and outcomes from the
  appraisal's confirmed ones (`rob2_design`, `rob2_outcomes`); a re-paired
  run has no design or outcomes step, only `plan_rob2(n)`'s.
- **Rules versions are per version.** A frozen or closed version keeps its
  own `algorithm_version` and `ladder_version`; an editable one is
  re-derived under the current rules by `refresh_editable` on every read.
  An unconfirmed appraisal under earlier rules has nothing to derive: only
  its versions are stamped. Derived values are written on every edit, in
  its transaction; conformance alone is computed on read.
- **Answers are stored as picked.** Not applicable is not stored
  (`applicable_questions` decides on read and derive). Answers to question
  ids bmlib no longer knows are kept on every version, not counted, shown
  as `known: false` and logged. A mark is a span only. A frozen or closed
  version is never written (`Corrupt`).
- **The webview is a trust boundary.** One command, `edit_appraisal`,
  carries every write; the core validates each field, and a refusal is
  `StoreError::Invalid` (`invalid_input`) with nothing written.
- **Where code lives.** `plan_paired` and `covered` (the one coverage rule)
  are in `evidence_store`; readers are in `appraisal_rows.rs`, writers in
  `appraisal_store.rs`. `derived` returns
  `Result<Option<Judgement>, Rob2Error>`; `appraisal_view` takes
  `running_elsewhere: bool`.
- **Blind is decided at start**: only if no run of the paper was shown to
  its reviewer (`first_shown_at`; since 4b a mark per reviewer in
  `evidence_shown_marks`). `save` and `reveal_now` set `revealed_at`; a
  reveal before a save also clears `blind`, and so does an unpaired run
  marked shown (`mark_shown`) while the appraisal is open and not revealed.
- **A hidden run** (paired, no `revealed_at`, a set-aside one too) is left
  out of the view, `latest_run` and `runs`, and refused by `evidence_run`
  and phase 2's Continue. Neutrality holds at three layers: errors
  (`neutral()` turns Corrupt and Internal texts into neutral ones and a
  Request failure's label into `HIDDEN_STEP_LABEL`), stored RoB 2 step
  failures of a paired run (`PAIRED_STEP_FAILED`), and failed-step labels
  before the reveal. The machine's progress reaches the tab only as
  `Progress { done, failed, total }`.
- **Known limits, accepted** (the plan shows progress): the counter at a
  failed run's stop, and its pace (a not-needed escalation step finishes
  at once), can hint whether the machine asked the escalation question for
  an outcome.
- **When a run counts as shown** (`first_shown_at`, since 4b a mark per
  reviewer in `evidence_shown_marks`, so a later appraisal is not blind):
  the opening view marks the current run only when something was already
  shown and no appraisal is open (otherwise a judged run the reviewer was
  never shown goes as its id alone, `unshown_run`, #176, withheld by the
  core's `opening_evidence_view`); a run the reader started is marked
  whether it finished, stopped or failed; *Show the machine's verdict*
  serves, and so marks, the run (a serve that fails returns to the choice,
  so it can be tried again); a paired run is marked only at its appraisal's
  reveal or save.
- **`AppraisalSummary` comes from the appraisal row only.** A damaged row is
  held apart as `appraisal_error`, and the tab offers *set aside*, as
  `current_error` does for a run. Set aside is refused while the paired run
  runs; the tab presses Stop first.
- **Compare's `differs` needs both answers**; otherwise the row reads *Not
  answered* or *Not applicable*.
- **Revising.** *Revise* is offered on the first record after *Done
  revising*; an armed mark is cleared whenever the shown version cannot be
  edited. A change to a closed latest version opens the next *After
  reveal*.
- **Notes** save on an 800 ms idle debounce, on blur and on destroy; the
  step 1-2 draft lives in `AppraisalTab`, so it survives a tab switch.
- *Run the machine again on these outcomes* is offered for earlier
  rules, too long, failed steps (with another model) or a complete run;
  not while running, before confirmation, when not covered, or once set
  aside.
- **Awaiting the maintainer's sign-off:** compare shows the open revision
  by default while one is open (Rust's `pick(None)`); design §6 says the
  first record.

## Evidence weight reviewers (plan `2026-12-05-evidence-tab-4b-reviewers.md`)

- **Reviewers** (migration 18, `reviewers.rs`) have a name (trimmed, 1 to 80
  characters, unique without case by `name_key`), a UUID made once and never
  sent whole to the webview, and an expertise slug (`EXPERTISE_LEVELS`,
  bmlib's file has the same four; text, no enum, shown as stored; the contract
  fixture pins the webview's list to it). None is ever deleted. The current
  one is the setting `current_reviewer`; one that names no reviewer reads as
  none, and the tab asks.
- **The gate is in Rust.** `reviewers::appraising(db, confirmed)` gives the
  current reviewer's id, or refuses when there is none, or two or more and
  the current one is not the one chosen this launch
  (`AppState::confirmed_reviewer`, an id since #177, so a writer other than
  a choice that makes someone current asks again). `evidence`,
  `evidence_run`, `run_evidence` and every appraisal command call it first.
  `ReviewersView.ask` is the same rule, so the webview shows the prompt
  and never meets the refusal.
- **Shown marks.** `evidence_runs.first_shown_at` is gone;
  `evidence_shown_marks` holds run, reviewer and first shown at. A run
  view's `first_shown_at` is the reviewer's own mark. Marking an unpaired
  run clears `blind` only on that reviewer's open, unrevealed appraisal.
- **Today's rows.** Appraisals and marks from before this phase have no
  reviewer until the first one is added, who takes them all in that
  transaction. Every core function that writes one takes a reviewer's id,
  a `ReviewerId` (#177): only the core builds one, from a row or from a
  number the webview sent once `stored_reviewer` finds it stored; it is not
  `Deserialize`, so no command takes one unchecked (it goes out as a bare
  number). `appraisal_view` takes it too and serves only its own
  reviewer's appraisal (`NotFound` otherwise), as `read_run_view` does.
- **Servable and listed.** A run is *servable* to a reviewer (the tab's
  current run, `evidence_run`) when it is unpaired, or paired with a
  revealed appraisal of theirs. It is *listed* (earlier runs, and what
  *Continue* accepts) when it is paired with a revealed appraisal of
  theirs; or unpaired and either no domain step is done, or the reviewer
  has a mark on any run of that paper. Once any verdict of a paper was
  shown to a reviewer they are never blind on it again, so its other
  unpaired runs unblind nothing. Design §4.3 says *only if shown to this
  reviewer*: read to the letter, a run nobody was marked on could never be
  reached again.
- **Ownership.** Every command that names an appraisal checks, before any
  read of it or write, that it is the current reviewer's
  (`appraisal_store::reviewer_of`); any other is *That appraisal is not
  stored.* One open appraisal is per paper and reviewer, and each stores
  its reviewer's expertise at its start.
- **Switching waits for a run.** *Switch* is disabled while anything runs
  or loads, and `choose_reviewer` (or an add that chooses) is refused
  while the evidence slot is busy and the current reviewer would change.
  So a run is never marked shown to, or served to, a reviewer who did not
  start it. Design §3 lets a run go on across a switch.
- **A switch forgets the tab.** After a choice the host clears its side
  flags, `AppraisalTab.reset()` and `RunTab.reset()`, then opens the tab as
  on first open. Nothing of the previous reviewer's stays if that load
  fails, and a view that arrives after a reset is dropped (`AppraisalTab`'s
  generation counter, `RunTab`'s `showCount` and `resetCount`). The step
  1–2 draft is kept: it is keyed by its appraisal's id, so it shows only
  for its own reviewer.
  It is one slot, lost when another appraisal is drafted or the paper is
  left, as in phase 3.
- **Idle includes pending writes.** A choice is offered only when nothing
  runs or loads and no appraisal write is queued (`AppraisalTab.writing`),
  so the note that *Switch* flushes is stored for its own reviewer first.
- **An add that chooses is one transaction** (`add_chosen_reviewer`), and
  each reviewer command reads the view it returns on the connection it wrote
  with; a failure of that read says the change was stored. Only the first
  reviewer ever, or one added with `choose`, becomes current and confirmed:
  with a setting that names no reviewer, an add from Settings chooses nobody
  and the tab goes on asking.
- **The tab checks who Rust serves.** Each open of the Evidence tab, and the
  prompt's *Cancel*, reads the reviewers again. If the current one is not
  the one the tab's runs and appraisal were read for (a switch Rust stored
  but could not answer), the tab is reset as after a choice. If the read
  fails, what was read stays behind the prompt.
- **Which side shows is `shownMode`** (`src/lib/appraisal.ts`, tested): the
  choice stays the choice until it is made, and an appraisal not yet
  revealed shows no machine run. Since #176 the opening view beside the
  choice or an appraisal sends a current run with a RoB 2 result the
  reviewer was never shown as `unshown_run` (its id), `current` null; one
  already shown to them (a revealed paired run) stays `current`. The
  webview serves it (`evidence_run`, which marks it) only once the
  machine's side shows (`machineChoice`, `unshownToServe`), then reads the
  view again, where it is the current run.
- **`is_hidden` is the driver's** (`pub(crate)`): it asks for no reviewer.
  What a reviewer may be served is `is_hidden_from`. A `reviewer_id` that is
  not a number is `Corrupt`, never read as no reviewer.
- **`reviewers_view` reads in one transaction**, so `current` is always
  one of the reviewers listed.
- **A choice waits for the appraisal's writes** (#177 point 4): *Choose*,
  and the tab's *Add* (which chooses), await `appraisalWritesSettled`
  (every write and set aside of any tab, the note flushed as the tab
  unmounts too) before they reach Rust, so each is stored for the reviewer
  who made it. A tab's `open` waits too, so a remounted tab loads the note
  the old one flushed. Nothing is disabled ahead: adding the write flags to
  `busy` would disable *Settings* between a note's blur and the click,
  swallowing that click.
- **While the prompt shows, the paper is bare:** no marks, nothing
  outlined, no sentence to mark, until someone is chosen.
- **Appraising now.** A row reads *appraising now* only for the current
  reviewer once the launch's choice is made (`appraisingNow`); at the
  launch prompt every reviewer has *Choose*, the last one too.
- **Settings edits any reviewer** (rename, expertise): there are no
  accounts to stop it.
- **Consent is 4c's**, with the export; migration 18 already has its
  columns (`consented_at`, `consent_version`, `name_in_export`).
- **Awaiting the maintainer's sign-off:** *Switching waits for a run*, and
  the *listed* rule, both against the design's letter.

## Evidence weight export (plan `2026-12-06-evidence-tab-4c-export.md`)

- **The file is bmlib's.** Every export goes through bmlib's
  `write_appraisal_file` (pin `16b645c2`, bmlib PR #827), which runs the
  reader's checks; the app builds bmlib's types and no JSON. What the
  writer refuses stops the export with its message and nothing is written:
  a file is whole or not made. The format is bmlib's
  `docs/manual/appraisal_file.md`.
- **UUIDs** (migration 19): `evidence_appraisals.uuid` and
  `evidence_runs.uuid`, made by `start_appraisal` and `insert_run`, and
  once by the migration for the rows stored before it. The column is
  nullable with a unique index; a row without one is `Corrupt` at export.
- **Records come from the rows** (`export_map.rs`): an appraisal from
  `appraisal_rows::appraisal`, a run from `evidence_store::run` and each
  done step's own reader, never from bmlib's `EvidenceWeight` JSON. A
  step that is not done carries no result (the format's rule), so a failed
  escalation's kept row is not sent; its `failure` is. A mark's and a
  quote's wording is the span's slice of the record's canonical text. A
  preprint accession kept in `papers.pmid` is the file's `ppr`; an empty
  title is `null`; the text's SHA-256 is of `CanonicalText.text` as UTF-8.
- **A version under other rules is sent as stored.** Its answers are not
  checked against the pinned rules (bmlib's reader lists the record in
  `rules_not_checked`); the app logs it and leaves nothing out.
- **An answer the rules no longer have is left out, and said.** On a
  version stamped with the pinned algorithm version, an answer whose
  question bmlib does not have (or whose answer it does not allow) cannot
  be in the file; `refresh_editable` can leave one after a re-pin. It is
  left out, logged, counted (`left_out`) and named in the export's notice;
  it stays in the database.
- **What an export holds** (`appraisal_export.rs`): the reviewer's
  appraisals with `confirmed_at`; the runs paired with those that are
  revealed; the unpaired runs they have a shown mark on. `paired_runs`
  names every paired run, sent or not; `compared_run` is the latest once
  the appraisal is revealed, else `null`.
- **Incremental by digest.** A record's digest is the SHA-256 of its bmlib
  type as JSON. `evidence_exports` and `evidence_export_records` keep each
  export's records and digests per reviewer; the next incremental export
  holds the records that are new or whose digest differs from the latest
  recorded one. A re-pin that changes bmlib's form resends records (a
  later copy replaces an earlier one). *Export all* holds everything and
  records it too.
- **Recorded after the write.** `export_with` builds the file, asks where
  (Rust's save dialog; the webview never holds the path), writes and syncs
  it, and only then records the export. A cancelled dialog or a failed
  write records nothing; a record that fails after the write says the
  file is written, what it holds, and that it will be sent again. With
  nothing to send no dialog shows. The write goes straight into the chosen
  file (a sandboxed build is granted that file only); one opened but not
  written whole is removed, and the error says so if that fails too; one
  that replaced an earlier file says that file is gone. The suggested
  name carries the time (`YYYY-MM-DDTHHMMSSZ`), so a second export that
  day does not offer to replace the first's file.
  `record_export` takes the reviewer from the `PendingExport`
  (`reviewer_id`), so an export is never recorded for someone else.
- **Consent** (`reviewers.rs`; migration 18's columns): valid when
  `consent_version` is `CONSENT_VERSION` and `consented_at` is set; the
  view gives `consented_at` only then, so a changed text asks again.
  `give_consent` stamps the time on every call, also for a change of the
  name tick: the file's `given_at` is when this text and this tick were
  agreed. `name_in_export` reads true only with a valid consent, so a tick
  given with an earlier text is no tick. Withdrawing clears all three
  columns. A consent to an earlier text reads as `consent_outdated` (#180),
  so Settings says the text changed rather than *No consent given yet*.
  **A rename withdraws a consent with the name** (#179, the maintainer's
  call): the tick covers the name shown when it was given, so a change of
  the trimmed name (case included) clears the consent whole and the next
  export asks again; `given_at` keeps its meaning. A consent without the
  name, or a change of expertise alone, is kept. Settings says so under
  the reviewers when a save withdrew one. A `consent_version` that is not
  a number is damage (`Corrupt`), never read as no consent. The text is
  `config::CONSENT_TEXT`, the design's draft, for the maintainer to edit
  (bump `CONSENT_VERSION` with it).
- **Who exports is the gate's reviewer** (`reviewers::appraising`): no
  export or consent command takes a reviewer id, and all three are refused
  while the tab would ask who is appraising. Settings then shows a line
  saying to choose.
- **The producer's bmlib version is the pin's git revision**, read from
  the root `Cargo.toml` (`config::bmlib_rev`), as a pinned bmlib has no
  release of its own.
- **Phones** refuse the export in words (`cfg(not(desktop))`); the share
  sheet is the main design's phase 4.

## Agreement view: import (plan `2026-12-30-agreement-2-import.md`)

- **An imported file is kept whole, in its row** (`appraisal_import.rs`,
  migration 23, `imported_appraisal_files`): the text as received, its
  SHA-256 (unique) and what the list shows. The list never reads the text.
  Imports refer to no other table and belong to the install: no reviewer
  needs to be chosen to import or remove one.
- **Only the agreement view may read them** (`imported_record_sets`). They
  never reach the Evidence tab, compare, the run picker, the Overview or an
  export.
- **Each chosen file has its own outcome** (`ImportOutcome`): imported,
  already imported on a date (the same bytes), or not imported with the
  reason (bmlib's `<path>: <reason>` when its reader refused the file, else
  the app's own message). One bad file stops none of the others. Settings
  cannot be left while an import or a removal runs, so the outcomes are seen.
- **A stored file that can no longer be read**, or whose text no longer has
  its SHA-256, fails `imported_record_sets` whole, with the times of its
  export (which the list and the removal question show to the minute) and
  its import, so it can be removed by hand. It is never skipped. Its
  reviewer is not named: the message reaches the log.
- **The webview gets a label, not an ID**: the name the file carries, else
  *Reviewer* and the ID's first eight characters, as bmlib's report says.
  File names, labels and reasons are a file's own text, so the list and the
  removal question wrap them in `<bdi>`.
- **This install's side is `own_record_set`** (`appraisal_export.rs`): the
  selection of *Export all* (`reviewer_records`, shared with `build_export`),
  under the local name and with no time, which bmlib takes as the latest. It
  needs no consent and records no export. It goes through bmlib's writer
  (with a stand-in consent; the bytes are dropped), so a record the file
  cannot hold is an error. One the writer refuses is named by its place in
  the file and its paper's title, and the log lists the UUIDs. `left_out`
  counts the answers the rules no longer allow; the screen says it.
- **Outcomes are matched by bmlib's `outcome_key`**, in the Overview too:
  a combining mark stays in its word, and a name of symbols alone is its own
  key.

## Agreement view: the screen (plan `2026-12-30-agreement-3-screen.md`)

- **The mark** (`agreement_marks.rs`, migration 24, `agreement_seen_marks`)
  is a reviewer's, and is one row per distinct reference an imported file
  holds (four identifiers and the text's SHA-256), not one per paper: a paper
  is one by a chain of references, and a local paper may share only a later
  link of it. Compared by bmlib's `same_paper`; never changed or removed, not
  even with its file.
- **Order at opening** (`agreement_view`, one transaction): an open blind
  appraisal withholds the screen; else papers not yet marked are said and
  nothing is marked; `open` marks, then the report is served. A stored import
  that cannot be read fails it all, with no mark.
- **The mark decides blindness only as an appraisal starts**
  (`start_appraisal`). No stored appraisal changes. The Evidence tab's choice
  says that an appraisal will not count as blind
  (`EvidenceView::seen_in_agreement`); its other entry rules do not read it.
- **A paper with no identifier is known by its text's SHA-256 alone** (design
  §4.3), so a mark of one no longer matches once its text is re-derived.
- **Withholding goes by the appraisal's row** (blind, not revealed, not set
  aside), so one with damaged answers withholds too. It names the paper with
  its identifiers. With files imported, an open blind appraisal's paper whose
  text cannot be read is an error naming that paper: the screen stays shut.
- **Only the latest read shows** (`AgreementScreen`): a report read for the
  reviewer before a switch is dropped, since the next one was given no notice
  and has no mark for it.
- **The webview adds nothing up.** Rust sends every table the screen can show,
  pooled and read by bmlib. While all raters are shown: one per machine
  against all humans, one per pair of machines (or a machine repeated), one of
  all human pairs. A rater or a pair chosen shows single pairs. Only the pool
  of human pairs has no direction. A pair nothing could be compared of is in
  no table and no pool; *Left out* says why.
- **Raters go to the webview by label**, never by ID; the reviewer appraising
  is marked as *you*, and a name two raters share is numbered.
- **Own records that cannot be built** are a note in the report, which then
  rests on the imports alone. Only damage is; a failing database is an error.

## Overview (plan `2026-12-07-overview-1-tab.md`)

- **Axes and scales** (`overview.rs`; design §4.2). A trial radar has
  `D1`..`D5` and `overall` (high, some concerns, low), `precision` (−2, −1,
  0 levels lost, from the ladder's `crosses_no_effect`, `small_trial` and
  `no_interval` steps only; `sample_size_unknown` costs nothing) and
  `certainty` (very low .. high). Outward is stronger. Category *i* of *n*,
  from worst, sits at (*i*+1)/*n*, so the centre means nothing.
- **A review's axes** are the PRISMA checklist's sections, valued as the
  share of applicable items reported: `reported` 1, `partly_reported` ½,
  `not_reported` 0; `not_applicable` and `reported_elsewhere` leave the
  denominator. A section with no applicable item, or with one the run never
  answered, is a gap (a share of the answered items alone could look
  stronger than the section is).
- **A gap is never a zero.** An axis nothing assessed has no point, and a
  shape with any gap draws no fill (outline only; a fill across a gap would
  shade unassessed axes). A stored value the axis's scale does not know
  (damaged data, or a newer bmlib's word) is a gap too, but never *Not
  assessed*: the table says *Unreadable: ‹value›* (`AxisValue::Unreadable`,
  #186), and the log names it.
- **Blinding is per paper**, from the reviewer's own `evidence_shown_marks`.
  Each reviewer's blinding setting (default on, Settings → *Reviewers*)
  decides whether a paper never shown to them opens on the choice; every
  showing is recorded either way. An open appraisal not yet saved withholds
  every Evidence run whatever the setting. That is stricter than "not yet
  revealed": it holds after `reveal_now` too, until the appraisal is saved
  or set aside. A damaged newest appraisal withholds too, until set aside,
  and the tab says it cannot be read.
- **The reference** is the reviewer's own saved, not set-aside appraisal, in
  its latest revision (the maintainer's call, 2026-12-07); never another
  reviewer's. A run paired with another reviewer's appraisal is never drawn.
  A damaged reference is a note (*Your appraisal cannot be read, so it is
  not drawn: ‹error›*) and the rest draws. A stored ladder counts as
  damaged by the Evidence tab's rule (`stored_ladder`: whole or not at
  all), never as a quiet gap on precision.
- **Outcome matching is strict** (bmlib's `outcome_key`): NFKC, lower case,
  `< > ≤ ≥ = + − ± %` kept as words of their own (so *HbA1c <7%* is not *HbA1c
  ≥7%*), every other character that is no letter, digit or combining mark a
  space, whitespace collapsed; name and timepoint equal (two absent timepoints
  are equal). A run whose outcomes differ gets a note naming them, never a
  fuzzy match.
- **Every drawn run holding a RoB 2 result is marked shown**, not only when
  the reference needs it: whatever the tab shows of a run is recorded. A
  model listed as hidden draws no older run and gets no note from one. The
  run list is read again when this open's marks are the paper's first, so
  no model vanishes for one open. A model whose newest run has nothing to
  draw yet (stopped, failed or running before any outcome or item) gets a
  note; its older runs are not drawn instead.
- **Colours** are unique within a view, up to the palette's size: each
  model's hashed slot, then probing to the next free one, models taken in
  name order. Stable for the same set of models; a model's colour can
  differ between papers whose model sets differ. The reference is the text
  colour.
- **An axis click** opens the owning tab, on the run when one model's run
  is the radar's only shape; on the Evidence tab it switches to the machine
  side only for a run already recorded as shown.
- **The Overview names the text's version** where it has nothing (#198):
  *No transparency run on this version of the text*, *No assessment of
  this version of the text yet*, as a run on an earlier version is listed
  in its tab and not drawn.

## Overview: retraction status (plan `2026-12-08-overview-2-retraction.md`)

- **The axis** (`retraction` in `overview.rs`) is paper-level and the last
  axis on every radar, the same value on every shape: `retracted`,
  `concern`, `clear`, worst first. *Unchecked* (no copy, no DOI, Crossref
  unreachable or not knowing the DOI, an unread notice) is a gap with its
  reasons, never a point. *Clear* needs both the export consulted and
  Crossref's answer for the paper's own DOI; an answer stored for another
  DOI is due again and not used.
- **Publication types are looked up at the first retraction check**, not
  saved at open (design §5.3): one path for old and new papers, `open.rs`
  untouched. A lookup that does not fully answer stores nothing, is asked
  again at the next check, and its reason is reported; until the types are
  stored the label is unanswered (`Unanswered::LabelNotLookedUp`) and
  *clear* is withheld (unchecked), since only the label may retract the
  paper. A lookup bmlib refuses is not retried and settles as no types.
- **A Crossref answer that is not 200, or not readable for the DOI, is
  stored as a failure**, never as a fresh answer, so a 503 is not trusted
  for 7 days. A check is due when no answer is stored, it failed, it is
  older than `CROSSREF_CHECK_MAX_AGE_DAYS` or no longer reads as an answer
  (bmlib's parsing changed), or the types of a paper with a PMID or DOI
  were never looked up; the tab asks once per paper per
  visit (`shouldCheck`), so a failure shows and does not loop. Without a
  contact email no check is due (it would be refused); the unasked lookup
  reads *set a contact email* (`Unanswered::NoEmail`).
- **One index per launch, in `RetractionSlot`.** The newest usable copy
  (the library's `retraction-watch/` folder, else the app's own) is loaded
  first and used at once, even when stale, while its successor downloads;
  a refused or failed download keeps it. *Waiting…* shows only while no
  usable copy exists. A copy that cannot be built, or holds < 95 % of the
  notices in use, never replaces the one in use. A download that cannot be
  saved (a read-only library, a full disk) is used until the app quits, and
  the status line says so; it is not a failed download.
- **When a refresh starts**: at launch, and when the Overview opens and
  `wants_refresh` says so: nothing built; no contact email before and one
  now; or the index unusable or older than
  `RETRACTION_WATCH_MAX_AGE_DAYS`, once the slot's `retry_at` has come, or
  at once once an email is set when the stale copy was kept for want of
  one (the status line says it is out of date). `retry_at` is 24 h after
  the last refresh started; when a failure stored before held the
  download back, it is the end of that failure's own 24 h (#189). A failed
  download is stored and not retried for 24 h across relaunches. One
  refresh runs at a time; it does not take `library_op` (bmlib writes each
  copy atomically).
- **A refresh that panics is caught** (#189): the index is unusable when
  none was built, the status line names the defect, and the next try
  waits as after any failure, so the Overview does not meet it at every
  open. Every panic is also logged with its place in the code
  (`log_panics`), which a caught one's message does not carry.
- **After a refresh that failed, `retry_at` alone decides the next one**
  (a panic or a database failure; PR #199's review): an index still
  waiting for an email becomes unusable and a stale copy no longer counts
  as kept for want of one. Else a refresh started because an email was
  set would be wanted again at once, and its own event, which reloads the
  Overview, would start it over for as long as the tab is open.
- **A stored failure dated in the future** (the clock was set back) is
  stored again as made now when read, so it holds the download one 24 h,
  not until the clock passes its date.
- **A stored failure that cannot be read is removed and said** (#189): it
  only holds the next download back, so `refresh` drops it, adds a line
  to the status line's problems and downloads. Left as it was, every
  refresh failed until the setting was removed by hand. The copy in use
  (`export_in_use`) is not treated so: a damaged one still fails.
- **The Overview keeps its latest load only** (`latestOnly`, #189): its
  loads overlap (a run ending, the database changing, a check done), and
  an older one that answers late never replaces the newer view or asks
  for a check. The guarded steps are `loadLatest` in `lib/overview.ts`,
  so each guard has a test; a failure is reported whichever load it was.
- **Copies kept**: bmlib's `record_use` and `remove_unused` drop superseded
  copies; once a library copy is in use the app's own `retraction-watch`
  folder is removed whole (only this installation writes there, and bmlib
  cannot remove a record). A library set to the app data folder itself is
  not also read as the app's own, so that folder is never removed. Listing
  problems (stray files, a misnamed record), skipped copies, failed
  removals and removals bmlib withholds are shown in the window's status
  line (`retraction_watch_status`).

## Run progress (plan `2026-12-08-run-progress.md`)

- **Timing is the frontend's.** Each tab controller (`RunTab`,
  `AppraisalTab`) keeps a `RunClock` (`runStatus.svelte.ts`): the start of
  the running call and the latest count. Nothing about timing is stored.
  `RunStatus.svelte` draws it in the run's own tab and, for Evidence, the
  paired run and PRISMA, on the Overview, which loads again when one ends.
- **The counts**: `EvidenceEvent::Step` carries `done`, `failed` and
  `total` (`evidence_store::step_progress`; `total` is `None` until RoB 2
  is planned, read *Step n* with an indeterminate bar); PRISMA's is its
  `Part`'s `index - 1` of `of`; the paired run's is
  `AppraisalEvent::Progress`, sent for every event of the run, condensing
  too, so its silence is measured as the others' is (#202); PICO has none
  (one call). An event with no count keeps the last one.
- **A paired run's count that cannot be read is said** (#202 point 4):
  the sink sends `AppraisalEvent::Unread`, and the bar, in the tab and on
  the Overview, shows `PROGRESS_UNREAD` until the next count comes, so a
  bar standing still for it is not taken for a slow step. The words are
  fixed and the store's reason is only logged: it may quote what the run
  found, which a blind reader must not see.
- **A failed step is settled** (#192): the bar fills to done + failed, the
  count reads *5 of 17 steps, 1 failed* (*Step 3, 1 failed* while the total
  is not known, which no run reaches today; #202 point 5), and the estimate
  counts it as a step finished. PRISMA's and transparency's counts carry no `failed`: a
  failed part or step ends the call and *Continue* asks it again, and a
  PRISMA part stored already failed (items left out twice) is not begun in
  that call, so none is ever counted (#202).
- **The estimate** is the average time of the steps timed in this call
  times the steps left. Steps are timed from the call's first count (not its
  start, so work before the first step, such as PRISMA's suitability check,
  is not step time; #204, the maintainer's call of 2026-12-12), each to when
  the count moved, so the estimate holds still while a step runs: none
  before a step of this call is timed (a *Continue* starts afresh), *about n
  min* in whole minutes, or *under a minute* (no *about*) below one. It
  jumps when a total grows. A step that settles in under a second (an RoB 2
  escalation not needed) asked no model and is left out of the average
  (`MIN_TIMED_STEP_MS`; #206, the maintainer's call of 2026-12-15). One not
  yet reached still counts among the steps left, at the average time, so
  the estimate runs slightly long.
- ***Taking longer than expected*** (#192; the rule is the maintainer's of
  2026-12-11, #202) shows in its place once the running step has taken more
  than 5 times the average step of this call (`OVERRUN_STEPS`), however
  many steps are left; near the end *about … left* therefore stands until
  then. It never shows before 3 minutes (`MIN_OVERRUN_MS`; 2 by #204, raised
  by the maintainer on 2026-12-15, #206), the top of a normal step's range.
  Without an estimate (before a step of this call is timed, Evidence's
  before RoB 2 is planned, every PICO run) it shows once no event of any
  kind has come for 10 minutes (`SILENCE_MS`, the 600 s bmlib waits for one
  answer).
- **The blinded appraisal's bar** shows counts and times only, no note;
  on the Overview it is headed `MACHINE` (`appraisal.ts`).

## Transparency (plan `2026-12-09-transparency-2-tab.md`)

- **A done step stores bmlib's reply whole** (`TransparencyReply::to_json`,
  migration 22: `transparency_runs` → `transparency_steps`, one
  `reply_json` per done step). `from_json` reads the judgements back
  without judging again, so a run is kept as made; a reply a later bmlib
  cannot read is `Corrupt`, never empty.
- **The shown answer is chosen at read time**: each statement takes its
  newest done re-check, else the assess step's answer (the first
  judgement). Its facts come from the same reply: funders with `funding`,
  conflicts with `conflicts_of_interest`, registry IDs with
  `registration`. The run's status is derived (complete when every step
  is done); there is no status column.
- **Steps that make no run are `Corrupt`** (`check_shape` in
  `transparency_store::run`, #195, #198): none at all, a first step that
  is not the question, the question asked twice, a re-check beside a
  question not done, and a done step whose reply lacks a statement it
  asked. Such a run is held apart as any unreadable one (the tab's
  `current_error`, the Overview's *Run cannot be read*) and never scored.
  The run list's summary (`runs`) reads only each step's status, so it
  checks none of this: a run with no step rows still lists as complete
  there, and is `Corrupt` when opened. The reply rule goes by today's
  statements whatever the run's prompt version; a prompt version that
  adds a statement must judge earlier runs by their own list.
- **A step's kind is its statement's** (`StepKind::asking`, #195): a
  re-check holds a statement, the question none. `PendingStep` and
  `StoredStep` hold the statement only and `kind()` derives it, so the two
  cannot disagree in memory; the `kind` column stays, and a row where
  they disagree is `Corrupt` when read.
- **`save_step` adds the re-checks in its own transaction**: a condensed
  assess reply gets one pending re-check per statement shown
  `not_reported`, in `Statement::ALL` order. A save also clears the error
  an earlier failure left on the step.
- **A re-check not done is said** (`StatementView.recheck_owed`, pending
  or failed): the statement reads *Not final*, and the ties line says *Not
  complete* in place of "none declared" while funding's or conflicts' is
  owed. The line also counts the ties left out as unbacked.
- **Continue** resets failed steps and runs the pending ones on the run's
  own text and model; it refuses a complete run, one on an older
  `prompt_version` (`EarlierRules`, *Re-run* only) and a context whose
  model is not the run's (`Internal`, #195). Opening the tab starts
  no run while another is incomplete that Continue can finish (`autoRunHeld`;
  a run summary carries `earlier_rules` for it). A reply that arrives as
  Stop is pressed is kept.
- **A newest run that cannot be read is held apart**
  (`TransparencyView.current_error`, as the Evidence tab's, #165): the tab
  says why, starts no run of its own and still offers one. The stored
  format is bmlib's, so a later bmlib may refuse an old reply.
- **An earlier run that cannot be read is a note too** (#195, the
  maintainer's call of 2026-12-27): `transparency_run` answers damage
  (`store::damage`: `Corrupt`, or a wrong-typed value) with the error kind
  `unreadable`, its message the reason. `RunTab.showRun` keeps it as
  `unreadable` and reports nothing; the tab says *That transparency run
  cannot be read: …. It is kept.* above the run still shown, until another
  run shows. A failing database, and an `unreadable` that a later choice
  overtook, still go to the banner. The Evidence tab's command sends the
  kind too (#241, *Evidence weight*); PICO and PRISMA do not.
- **Unbacked facts** (no located quote) are flagged and never counted in
  `industry_ties`. **A registry ID its located quote does not print** is
  kept and said so (`RegistryIdView.id_in_quotes`, bmlib's
  `RegistryId::id_in_quotes`, bmlib #876; the tab's `registryIdNote`). The
  flag is derived when the run is read, never stored, so earlier runs show
  it too; it changes no judgement and no Overview value. **IDs found in the
  text** are bmlib's `registry_ids_found`, skipping the IDs the model named
  and the reference list (`reference_spans`, sections headed by
  `REFERENCE_HEADINGS`); empty until `registration` is answered. They are
  found when the run is read, not stored, so they follow the pinned bmlib's
  rules (since the pin of bmlib PR #870: no ID cut out of a longer number,
  bmlib #860, #867, #869), for earlier runs too.
- **The tab is the fourth `RunTab`** and reuses the Evidence tab's
  `QuotesView`, `EvidenceQuotes` and `{key, index}` citations (`citeKeys`),
  and PRISMA's judgement words, chips and `FailedPartView`. Each
  statement's facts show beneath it.

## Overview: transparency (plan `2026-12-09-transparency-3-axis.md`)

- **The axis** (`transparency` in `overview.rs`) is paper-level and stands
  before `retraction`, which stays last on every radar. Its value is per
  shape: the disclosure completeness of that model's newest transparency
  run on the latest text, a share (`reported` 1, `partly_reported` ½,
  `not_reported` 0; `not_applicable` leaves the denominator).
- **One share rule** (`overview::share`) serves this axis and PRISMA's
  sections. They differ only in what leaves the denominator: a stored
  `reported_elsewhere` does on a PRISMA axis, and is *Unreadable* on this
  one (bmlib refuses it in a transparency reply, so it is damage).
- **Gaps**: no run of the model on the latest text, a newest run not
  complete, or a complete run with no applicable statement (one with a
  statement unanswered is `Corrupt`, see *Transparency*). An older run is
  never read instead. The reference always has a gap. So a model with no
  transparency run draws no fill on any radar.
- **The Overview carries each run whole** (`OverviewView.transparency`:
  the value and the tab's `TransparencyRunView`, sorted by model). The
  table's words are the tab's own `tiesLine`, so the two never disagree.
  The radars' shapes hold only the value. An entry is made only by
  `OverviewTransparency::of(run)`, so its value is always its run's.
- **The share counts the judgement shown**, so a claim whose quote was not
  found counts as not reported. The cell says how many (*60 % · 2 of its
  claims could not be checked against the paper*), so a low share is not
  read as poor disclosure. A run not complete says *a step failed* when
  one did, and *made with an earlier prompt* (Continue refuses it).
- **The two paper-level axes are in the contract fixture**
  (`overview_paper_axes`): the fixture's radars leave them out, and the
  frontend's wording and clicks hang on their keys.
- **Transparency never makes a shape and is never blinded.** The entries
  are read whatever is hidden or withheld, and nothing is recorded as
  shown. A model with a run and no shape on a radar is listed under it
  (`undrawnTransparency`), and every run on its own when there is no
  radar.
- **A newest run that cannot be read is a note**
  (`OverviewNote::TransparencyUnreadable`) with no entry; its cell reads
  *Run cannot be read*.
- **Clicks**: a cell of the transparency row opens that model's run in
  the Transparency tab. The axis label and the row's heading open the tab,
  on the run when exactly one of the radar's models has one
  (`axisTarget`). The lines under a radar are plain text.

## Phase 2d: the hand-off (plan `2026-11-04-phase2d-handoff.md`)

- **The format** is `docs/handoff-format.md`, pinned by
  `crates/studyanalyzer-core/tests/fixtures/handoff/`; a sender must pass
  them.
- **Grants**: the webview neither chooses nor opens a path; `open_file` /
  `attach_file` take grants, Rust shows the dialog.
- **Arrival → `handoffs` table → `handoff-received` → opened when idle**
  (`nextHandoff`); every route stores the bytes at once; a refused one is a
  refusal row with its reason. `keeps_row` decides when a row goes.
- **Routes**: macOS's `RunEvent::Opened` (files and links, held in
  `EarlyOpened` / `EarlyLinks` before setup, drained by `receive_held`);
  Linux and Windows by the command line and `second_instance`. The app does
  not listen to the deep-link plugin's events on desktop (#94: Tauri 2.12.5
  defers a listener); deep links work only from `/Applications`.
- **`OpenRequest::Handoff`**: `OpenError::HandoffMismatch` for a document
  whose identifiers differ from those sent; without a document it is a
  lookup, and the other identifiers go to the paper found
  (`add_identifiers`). Labels refuse control and bidi characters
  (`config::BIDI_CONTROLS`, #69) and bidi marks, separators and invisible
  characters, tags included, ZWNJ, ZWJ and variation selectors allowed
  (`config::LABEL_INVISIBLES`, #78); `handoffCaption` isolates a title.

## Phase 3: the shared paper library (design `2026-11-13-shared-paper-library-design.md`)

Plans `docs/superpowers/plans/2026-11-1{3,4}-library-*.md`, each with an
*As built* note.
- **bmlib 1a–1c**: the `library` module (#754), `FullTextService` on it
  (#763), and the module through bmlib-ffi (#764; not `with_library`).
  Follow-ups open there: **#755** (items 1 and 4; `FileClash` fixed by
  bmlib #787, item 2 by #798), **#762** (a non-UTF-8 library JATS), **#778**
  (items 2–4; item 1 fixed by #798); #765 closed by bmlib #786, #796 by
  #799.
- **2a, sources by digest** (PR #116): migration 11 moved the bytes to
  `source_bytes`; `sources.place` is `app`, `waiting` or `library`
  (`store::SourcePlace`), `sha256` the reference, `library_note` why a
  source waits or which folder its file was left in. `library::Configured`
  (`None`, `Ready`, `Unreachable`) from the settings `library_path` and
  `library_installation`, per command (`AppState::library`). With a library
  set every new source is stored `waiting` and `open::finish` settles it
  (`library::settle`); reads go through `library::read_source` (digest and
  kind checked). bmlib's `save` refuses a folder whose JATS names another
  paper (#766), passing over one that reads as `Missing`; the source waits
  with bmlib's reason as its note. An empty folder becomes a library only
  the first time it is opened (`library_opened:<folder>`).
- **2b, the setting** (PR #117): `library_setting.rs` (`status`,
  `choose(root, bring)`, `clear(bring)`, `move_in`, each returning `Changed
  { copied, moved, failed }`); commands `library_status`,
  `choose_library(bring)` (the dialog in Rust), `clear_library(bring)`,
  `move_into_library`. `AppState.library_op` lets one change run at a time;
  every open holds it (`with_context`), a lookup through its fetch (a
  change can wait for a slow lookup; deliberate, revisit if it shows in
  use). The launch and focus settle (`settle_waiting` in `lib.rs`, its
  decisions in core's `library::settle_waiting` since PR #128) emits
  `library-settled`; a database failure partway is `SettleFailed`, keeping
  what moved (#129), so the event's `moved` stays true (`settled_event`).
  A file a change leaves in the old folder keeps that folder in
  `library_note` (`note_left_behind`); since PR #128 the setting lists such
  files (`LibraryStatus.elsewhere`) and choosing that folder again clears
  their notes (`store::clear_library_note`), and a database failure after
  the switch is `SettingError::Switched`, keeping `Changed`.
- **2b′, the macOS bookmark** (PR #120): `bookmark.rs` (`create`,
  `resolve` → `Resolved { path, stale, started, access }`). Stored as
  `library_bookmark` in `choose`'s transaction, removed by `clear`.
  `library_setting::resume` at launch follows a moved folder, renews a stale
  bookmark, bookmarks a path set before 2b′, never follows a folder into a
  Trash (`TRASH_FOLDERS`). It never mounts (#126): a library under a
  `/Volumes` volume that is not mounted (absent, or an empty folder an
  unclean eject left: `is_mount_point`, by device) is lost as a drive or
  share *not connected; connect it, then switch back to the app*. While the
  launch lost it, each focus that gets `library_op` resolves again
  (`resume_again` in `lib.rs`); a changed status (regained, or another
  reason) with nothing settled sends a 0/0 `library-settled`, so the status
  line rereads. A stored bookmark that fails is made again from the path
  when the folder there holds bmlib's marker (`remake`, #130; never an empty
  mount point), and a remake that fails too says so in the reason. A start
  that fails in a sandbox (`SANDBOX_ENV`) is lost; what it learnt is written
  in one transaction (PR #127). A failed write or a stale bookmark not
  renewed keeps the access, with why in `Resumed::Held`'s `unsaved`, held in
  `AppState.library_launch_note` (learnt at launch, or by a focus's
  `resume_again`), shown as `LibraryStatus.launch_note` on the status line
  and in Settings, and forgotten once the setting changes (#130). Why a
  bookmark is lost is also stored as `library_bookmark_fault`, read only
  without a launch note. A lost reason is always the launch note (written or
  not; shown while the folder is still usable too). Every report of the
  library takes the note (`configured_with(…, launch_note)`, via
  `AppState::launch_note`): an unreachable reason ends *; at launch: ‹note›*,
  over any stored fault (an earlier launch's, #132), and the status carries
  `launch_note` only while the library is reachable (#134). `resume` fails
  only reading the settings, so its note is the database failure.
  `AppState.library_access` holds the access until exit. Entitlements:
  `files.user-selected.read-write`, `files.bookmarks.app-scope`. Library
  reads turn materialisation off, so an evicted file is `NotDownloaded`
  (bmlib #769).
- **2c, the manual clear** (PR #123): `library_clear.rs` (`list`,
  `remove`); commands `library_papers`, `remove_library_paper`,
  `remove_library_file`, each holding `library_op`; a paper's users are its
  records' (`ListedPaper.used_by`), `users_unknown` when the scan could not
  read one; `LibraryPapers.svelte` with an in-page confirmation. A reopen
  brings a library source's bytes back only when the library does not hold
  the file whole (`library::holds`, PR #125). A record that held a bidi
  control (bmlib #865's `BidiControl`) is read and used, so it is listed as
  odd and leaves the users known; a blank recorded title is no title, and the
  folder's name is shown.
- **Settle reports** (PR #144): what a settle tells before the webview
  listens is held (`SettleInbox` in `lib.rs`, merged) and handed over by
  `library_settle_listening`, which App calls once subscribed; Settings
  rereads on `library-settled`. `choose` stores the folder by its real path
  (`real_folder`; Windows keeps the spelling, a `shortcut:`), and compares
  it with a setting or marker check stored before then as `resume` does
  (`moved`, and the spelling given), so a link remembered earlier is still
  the same folder.
- **A folder that does not answer** (#149): `library::answers` looks at
  the library folder on a thread of its own and gives up after
  `LIBRARY_ANSWER_TIMEOUT` (5 s), first thing in `resume` (lost, *did not
  answer within 5s … check that it is connected, then switch back to the
  app*) and in `configured_with` (unreachable), so a share still mounted
  while its server is gone holds neither the launch's main thread nor
  `library_op` for longer. A caller that finds a look already running waits
  for its answer for what is left of the 5 s (callers without
  `library_op`, such as `library_status`, run beside a settle); one that
  finds it past the 5 s is told at once. No second look starts (one thread
  per such share). The launch's resume stays
  on the main thread: off it, an open could take `library_op` before the
  bookmark's access started. A read after the check can still block if the
  share dies between the two (`shortcut:` the check covers the first look
  only; bound the reads if it shows in use).
- **Left, minor, by choice**: a failing source is tried on every focus (so
  a fix made in Finder is picked up; one scan each); the clear lists folders
  of one paper apart (group them if split papers turn up), shows bmlib's
  `Debug` text for scan problems (surface diagnostics while developing), and
  a reopen puts back only the file the text was read from.

## Phase 4: phones (measured in `spikes/embedder-phone/FINDINGS.md`)

- **Phones use the Q8_0 search model** (`ARCTIC_EMBED_L_V2_Q8_0`; the
  maintainer's decision, 2026-12-31); the desktop keeps F16. Q8_0 is about
  0.5 GB smaller, as a download and in the phone's memory, and its vectors stay
  close to F16's (lowest cosine 0.9995 over one paper). It gets no more out of
  the limit iOS sets, so it does not replace the fix of bmlib #990.
- **Capping the embedder's batch (bmlib #990) does not bump
  `EMBEDDING_RECIPE_VERSION`** (the maintainer's decision, 2026-12-31): stored
  sets stay valid.

### iOS, step 1: the app on the iPhone (plan `2027-01-01-ios-1-app-on-iphone.md`)

The builder's calls unless marked; the design is
`docs/superpowers/specs/2027-01-01-ios-design.md`. **Not measured yet**: the
app's memory on a phone and the hand-off's peak (#70); both are owed
(`docs/HAND-CHECKS.md`).

- **What the Xcode project is generated from is committed, not the project.**
  `src-tauri/gen/apple` holds `project.yml` and the sources; `*.xcodeproj` and
  the generated `Info.plist` are git-ignored, because a device build writes
  the builder's signing team into the first and every build merges
  `Info.ios.plist` into the second. The team id, the provisioning profile and
  the device id never enter the repository.
- **`scripts/ios.sh` builds and signs, not `tauri ios build`.** Tauri's build
  signs automatically, which may register the app in the developer account,
  and refuses the simulator without the runtime of Xcode's own SDK version.
  The script does Tauri's steps (its plist merge and the file types of
  `fileAssociations` included) unsigned, then signs with a profile already on
  the Mac. Whether the account gets an app of its own is the maintainer's to
  decide, before TestFlight at the latest.
- **A framework the Rust code calls is named twice**: in `project.yml` and in
  `bundle.iOS.frameworks`. The static library cannot ask for one itself
  (Accelerate for llama.cpp, Network for the watch on mobile data).
- **Calls into iOS are `objc2` in `src-tauri/src/phone/ios.rs`**; what decides
  is in `phone.rs` and tested on any platform. Network.framework's path
  monitor is declared by hand (no binding crate).
- **The page fills the screen and keeps clear by itself.** The web view's
  scroll view no longer insets its content; `app.css` pads by
  `env(safe-area-inset-*)`, and the height follows `visualViewport`, so the
  keyboard shrinks the layout instead of covering it.
- **A page iOS ended is loaded again**, and what is told once stays told once:
  `take_interrupted` empties its list. The new page says once that it was
  loaded again, and whether an answer is still being written
  (`take_page_reloaded`): that answer goes on and is stored, so asking again
  would pay for it twice.
- **The *Original* tab draws only the pages near the view** and releases the
  rest (`pdfPages.ts`), on every platform.
- **Providers on the same computer are not offered on a phone**
  (`LOCAL_MODELS`); a stored Ollama model says why, in words.
- **Every command that takes a while keeps the screen on while it runs**
  (`blocking` holds `phone::keep_awake`'s guard; the commands that only stop
  or cancel do not go through it), as does the Retraction Watch refresh.
  Leaving the app with work running asks iOS for its extra time. The screen-on
  change is not logged (two lines per command); the extra time and the memory
  warning are.
- **A memory warning unloads the search model unless it is embedding**, and
  the next embedding call loads it again, also inside an answer that had
  begun (`ModelSlot::unload_if_idle`, `SharedEmbedder`). After the exit's
  unload nothing is loaded again (llama.cpp aborts at exit with a model
  loaded).
- **Mobile data.** `phone::network_is_expensive()` is what iOS calls
  expensive. A call waits at most two seconds for iOS's first word; with none,
  the network counts as mobile data, and the log says so. On mobile data the
  model's download asks once more (*Not now* declines). One begun on another
  network stops itself, and says so, once the device is on mobile data: its
  retry would else fetch everything there unasked. Only *Download on mobile
  data* lets a download go on there. A Retraction Watch download that is due
  is held: the index says it waits for a network other than mobile data, which
  comes before an earlier failure; a held refresh waits for the network alone,
  and the next Overview opened off mobile data starts it. Nothing starts it
  unasked when the network changes.
- **Only work that stores nothing until it ends is named after a cut-off**: an
  answer and a PICO run, by a `settings` row each while they run
  (`running_work`). PRISMA and Evidence weight keep their finished parts. The
  question goes back into its paper's box, once. A run that panics is taken
  off the record: the app was not ended. The launch reads the record last and
  forgets it only once all of it is read; a read that fails is shown and does
  not stop the app from starting.
- **A copy iOS made is deleted only where it really lies in an inbox**
  (canonical paths, so not through a link or `..`), as soon as it is read, or
  once its hand-off is stored. A launch clears what is older than an hour by
  the file's change time, since a copy keeps its original's modification
  date. Off iOS there are no inboxes and nothing is deleted.
- **The model's download starts over after a break** (bmlib #1006); on mobile
  data the app says to keep it open. One ended with the app leaves its partial
  file in the models folder for good (bmlib #1008).

### iOS, step 2: bmlib's rule for the library's folder (plan `2027-01-02-ios-2-bmlib-library-folder.md`)

The rule is bmlib's (`Library::open_in`, `Library::find_in`; bmlib #1009), and
its calls are in bmlib's `docs/DECISIONS.md`, *A folder picked on a phone*.
What step 3 builds on:

- **After a pick, `open_in`; at launch and on coming to the front,
  `find_in`.** Only the first may make a library. The bookmark kept is of the
  folder the user picked, not of the library's folder (design §4.3).
- **`Chosen::made` chooses between the design's two messages** (§4.2).
- **A folder inside a library is `NotALibrary`** with bmlib's reason in words;
  there is no error kind of its own to match on.
- **Not refused on a phone**: a folder inside another app's library that
  holds no record (an empty `papers/`), since iOS is expected to hide the
  folders above the picked one. Not seen on a device (`docs/HAND-CHECKS.md`).
- **bmlib reads little of the picked folder**: only `.json` files of at most
  1 MiB (`MAX_RECORD_PROBE_BYTES`), in it and in folders named `records`. The
  app need not guard *On My iPhone*'s other files itself.
