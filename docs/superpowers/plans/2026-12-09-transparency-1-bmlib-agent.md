# Transparency 1: bmlib's transparency agent — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** bmlib can judge, in Rust and Python on par, how fully a paper
reports five statements. The statements are funding, conflicts of
interest, data availability, author contributions and registration. Each
judgement is backed by quotes located in the paper. Beside the judgements
it lists the funders, declared conflicts, data level and registry IDs. It
re-checks one statement on its own over a digest condensed for it.

**Architecture:** this is a new agent beside the outcome agent, on the
shared full-text base (Rust `full_text_agent.rs`: `condense_once`,
`ask_until_readable`, `check_stop`; Python `_FullTextAgent`). It reuses
PRISMA's `Judgement` and `shown_judgement`, PICO's `verify_quotes` and
`PicoCitation`, and the design agent's `ProposalError`. There are two
calls, `assess` (all five statements) and `recheck` (one), and the caller
stores each. No storage, no loop, no UI: those are StudyAnalyzer's
(plan Transparency 2). The JATS converter gains CRediT roles (Task 5).
The API-based `bmlib.transparency` analyzer is not touched, except that
Python's industry-funder rule becomes public.

**Tech Stack:** bmlib Rust crate (`rust/bmlib`) and Python package
(`bmlib/`); `regex` / `re`; serde_json; pytest. No new dependency.

**Spec:** StudyAnalyzer `docs/superpowers/specs/2026-12-09-transparency-design.md`
(§3, §4). Port source: bmlibrarian
`src/bmlibrarian/agents/transparency_agent.py` and `transparency_data.py`.
The five statements, the rubric and `TRIAL_REGISTRY_PATTERNS` are ported.
The 12,000-character cut, the model's scores and confidences, batch,
export, statistics and enrichment are **not**.

## Global Constraints

- **Where the work happens:** a bmlib **worktree** on its own branch, never
  the shared `~/src/bmlib` checkout. Check `git worktree list` for a live
  session first. Use `~/src/bmlib-transparency` on
  `feat/transparency-agent`, based on bmlib `main` (`3fc591d3` at the time
  of writing). Follow bmlib's HANDOVER.md and `docs/SESSION-RULES.md`.
- **Gates, every commit**, with `set -o pipefail` in chains:
  - Python: `uv run pytest tests/ -v`, `uvx ruff@0.15.20 check .`,
    `uvx ruff@0.15.20 format --check .`, `uv run mypy`.
  - Rust, from `rust/`: `cargo test`,
    `cargo clippy --all-targets --all-features -- -D warnings`,
    `cargo fmt --check`,
    `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`.
- **Parity:** Rust and Python land in one PR, held together by these shared
  fixtures:
  - `tests/fixtures/registry_ids.json` (Task 1);
  - `tests/fixtures/transparency_replies.json`, written by
    `scripts/make_transparency_replies.py` as `make_outcome_replies.py`
    writes `outcome_replies.json`, holding the prompts too (Tasks 2–3);
  - the JATS canonical fixture's new case (Task 5).
- **No truncation.** A paper over `max_context_chars` is condensed or
  refused, never cut.
- **No number from the model.** The reply holds no score, quality or
  confidence, and none is read.
- **Words, exactly, in both languages and the reply:**
  - statements: `funding`, `conflicts_of_interest`, `data_availability`,
    `author_contributions`, `registration`, in that order;
  - judgements: `reported`, `partly_reported`, `not_reported`,
    `not_applicable` (PRISMA's `Judgement`; `reported_elsewhere` is refused
    in this reply);
  - data levels: `open`, `on_request`, `restricted`, `not_available`.
- **Naming:** the modules are `quality/transparency_models` and
  `quality/transparency_agent`. Their module docs say they are the model's
  reading of the paper, and that `bmlib.transparency` is the API analyzer.
  They are reached by module path, not re-exported at the `quality` root,
  to avoid name clashes (as PRISMA's).
- **Errors:** every refusal carries a kind and a message. A tolerated
  mismatch, such as a fact for a statement not asked, is logged at WARN
  (surface diagnostics while developing).

## Review Focus

1. **"Reported" with a paraphrase.** No quote is located, so the shown
   judgement is `not_reported`, unbacked, and the model's word is kept.
   Test: Task 2, contract case `unbacked`.
2. **`not_applicable` where it may not be.** On any statement but
   registration, or on registration with no located quote, it shows as
   `not_reported`, unbacked. Test: Task 2, contract cases
   `na_outside_registration` and `na_registration_unquoted`.
3. **A bad or a bare registry ID.** A model-named `NCT123` is listed in
   `refused_ids`, never as a registry ID. A bare `CRD42020123456`
   (PROSPERO, no prefix) is accepted. Tests: Task 1 fixture rows
   `short_nct` and `bare_crd`, and Task 2 contract case `refused_id`.
4. **A long paper whose digest drops the end-matter.** `recheck` condenses
   with that statement's own query, and the quotes are located in the
   paper, not the digest. Tests: Task 3 `recheck_condenses_with_statement_query`
   and `quotes_located_in_whole_text`, both languages.
5. **IDs only the patterns found, among other papers' IDs.**
   `registry_ids_found` returns code-point spans, skips the spans the
   caller passes (the References section), and leaves out IDs the model
   named. Test: Task 1 `found_skips_and_excludes`, on a text with
   non-ASCII before the ID.

---

### Task 1: Registry IDs

**Files:**
- Create: `bmlib/quality/registry_ids.py`, `rust/bmlib/src/quality/registry_ids.rs`
- Create: `tests/fixtures/registry_ids.json`
- Modify: `rust/bmlib/src/quality/mod.rs` (the module)
- Test: `tests/test_registry_ids.py`, `rust/bmlib/tests/registry_ids_contract.rs`

**Interfaces:**
- Produces, in Rust:
  - `pub struct RegistryMatch { pub id: String, pub start: usize, pub end: usize }`.
    Offsets are code points, end exclusive.
  - `pub fn is_registry_id(candidate: &str) -> bool`: the whole stripped
    string matches one pattern.
  - `pub fn find_registry_ids(text: &str) -> Vec<RegistryMatch>`: every
    match in text order, each distinct ID once, at its first span.
  - `pub fn registry_ids_found(text: &str, named: &[String], skip: &[(usize, usize)]) -> Vec<RegistryMatch>`:
    `find_registry_ids`, minus matches overlapping a `skip` span, minus IDs
    equal to a `named` one after normalising (upper case, whitespace
    removed).
- Produces, in Python: the same names. `RegistryMatch` is a frozen
  dataclass.

- [ ] **Step 1: Write the fixture.** It holds `{"patterns": [...], "cases": [...]}`.
  - The patterns are bmlibrarian's 15 `TRIAL_REGISTRY_PATTERNS`, with
    PROSPERO's widened to `(?:PROSPERO\s*)?CRD\d{11}` (the bare
    `CRD42020123456`, as cited), plus `INPLASY\d{9,10}`,
    `osf\.io/[a-z0-9]{5}` and the EU CTR `\d{4}-\d{6}-\d{2}-\d{2}`. Both
    languages pin their pattern list to `"patterns"`.
  - Cases are `{name, text, named, skip, find: [[id, start, end]…], found: [...], is_id: {candidate: bool}}`.
  - Include `short_nct` (`NCT123` is not an ID), `bare_crd`, `eudract`,
    `two_ids_once` (the same ID twice gives one match),
    `found_skips_and_excludes` (`é` before the ID, one ID in a skip span, one
    named), and `inplasy`.
- [ ] **Step 2: Write the failing tests** in both languages:
  `fixture_cases`, `patterns_match_fixture`, and
  `offsets_are_code_points` (the `é` case).
- [ ] **Step 3: Run them.** Expected: FAIL (no module).
- [ ] **Step 4: Implement** both modules as constant pattern lists. In
  Rust, map byte offsets to code points as `find_passage` does.
- [ ] **Step 5: Run the tests and both gate sets.** Expected: PASS.
- [ ] **Step 6: Commit** `feat(quality): registry IDs, Rust and Python`.

### Task 2: The reply and the strict-evidence rule

**Files:**
- Create: `bmlib/quality/transparency_models.py`, `rust/bmlib/src/quality/transparency_models.rs`
- Create: `scripts/make_transparency_replies.py`, `tests/fixtures/transparency_replies.json`
- Modify: `bmlib/transparency/analyzer.py`: rename `_is_industry_funder`
  to public `is_industry_funder`, keeping the old name as an alias for its
  callers.
- Test: `tests/test_transparency_replies_contract.py`, `rust/bmlib/tests/transparency_replies_contract.rs`

**Interfaces:**
- Consumes: `verify_quotes`, `PicoCitation`, `PicoContradictedQuote`
  (PICO); `Judgement`, `shown_judgement` (`prisma2020_models`);
  `is_industry_funder` (Rust `transparency::analyzer`, Python as above);
  `is_registry_id` (Task 1).
- Produces, in Rust (Python the same, as `StrEnum`s and dataclasses with
  `to_dict` / `from_dict`):
  - `pub enum Statement { Funding, ConflictsOfInterest, DataAvailability, AuthorContributions, Registration }`
    with `as_str`, `parse`, `ALL: [Statement; 5]`, and
    `condense_query(self) -> &'static str`.
  - `pub enum DataLevel { Open, OnRequest, Restricted, NotAvailable }`
    with `as_str` and `parse`.
  - `pub struct Quoted { pub citations: Vec<PicoCitation>, pub quotes_not_found: Vec<String>, pub quotes_contradicted: Vec<PicoContradictedQuote>, pub quotes_dropped: usize }`
    with `unbacked(&self) -> bool` (true when `citations` is empty).
  - `pub struct StatementAssessment { pub statement: Statement, pub model_judgement: Judgement, pub judgement: Judgement, pub unbacked: bool, pub explanation: String, pub data_level: Option<DataLevel>, pub quoted: Quoted }`.
  - `pub struct Funder { pub name: String, pub industry: bool, pub quoted: Quoted }`.
  - `pub struct Conflict { pub author: Option<String>, pub declared: String, pub quoted: Quoted }`.
  - `pub struct RegistryId { pub id: String, pub quoted: Quoted }`.
  - `pub struct TransparencyReply { pub statements: Vec<StatementAssessment>, pub funders: Vec<Funder>, pub conflicts: Vec<Conflict>, pub registry_ids: Vec<RegistryId>, pub refused_ids: Vec<String>, pub condensed_from_chars: Option<usize> }`
    with `to_json` / `from_json`.
  - `pub fn read_transparency_reply(data: &Value, asked: &[Statement], text: &str, min_similarity: f64) -> Result<TransparencyReply, String>`.
- **Reply shape** (the plan's call):
  ```json
  {"statements": [{"statement": "funding", "judgement": "reported",
                   "explanation": "…", "quotes": ["…"],
                   "data_level": null}],
   "funders": [{"name": "…", "quotes": ["…"]}],
   "conflicts": [{"author": "…", "declared": "…", "quotes": ["…"]}],
   "registry_ids": [{"id": "NCT01234567", "quotes": ["…"]}]}
  ```
  Facts belong to a statement: funders to `funding`, conflicts to
  `conflicts_of_interest`, registry IDs to `registration`.

- [ ] **Step 1: Write the generator and the fixture.** It is generated from
  the Python reader, as `make_outcome_replies.py` does: prompts plus cases
  `{name, asked, text, reply, expected | error}`. Cases:
  - `whole`: five statements, all backed.
  - `unbacked`: `reported` with a paraphrase.
  - `na_outside_registration`: `not_applicable` on `funding`.
  - `na_registration_unquoted`
  - `na_registration_quoted`: stands.
  - `refused_id`: `NCT123` goes into `refused_ids`.
  - `industry_funder`: `Pfizer Inc.` is marked industry, a university is
    not.
  - `unbacked_funder`: kept, unbacked.
  - `missing_statement`: refused.
  - `duplicate_statement`: refused.
  - `reported_elsewhere`: refused.
  - `unknown_level`: refused.
  - `fact_not_asked`: asked `[registration]`, with a funder in the reply.
    The funder is dropped and a WARN logged.
  - `level_kept_when_unbacked`: the model's level is kept and the shown
    judgement is `not_reported`.
- [ ] **Step 2: Write the failing contract tests** in both languages. Each
  case gives the expected reply or the error message. The Rust test also
  asserts the WARN in `fact_not_asked` (`tests/common/log_capture.rs`).
- [ ] **Step 3: Run them.** Expected: FAIL.
- [ ] **Step 4: Implement** the reader in both languages:
  - Exactly the asked statements, each once; anything else is `Err` (so
    `ask_until_readable` re-asks).
  - Each quote list goes through `verify_quotes`.
  - The shown judgement is
    `shown_judgement(model, located, statement == Registration)`.
  - A model-named registry ID that `is_registry_id` refuses goes into
    `refused_ids`.
  - `industry = is_industry_funder(name)`.
- [ ] **Step 5: Run the tests, the generator again (no diff), and both
  gate sets.** Expected: PASS.
- [ ] **Step 6: Commit** `feat(quality): read transparency replies under the strict-evidence rule`.

### Task 3: The agent: `assess` and `recheck`

**Files:**
- Create: `bmlib/quality/transparency_agent.py`, `rust/bmlib/src/quality/transparency_agent.rs`
- Modify: `scripts/make_transparency_replies.py` and the fixture (adds the
  prompt constants)
- Test: `tests/test_transparency_agent.py`; Rust unit tests in the module,
  with the fake chat and condenser the outcome agent's tests use.

**Interfaces:**
- Consumes: Task 2; `full_text_agent::{condense_once, ask_until_readable, check_stop, check_similarity, Sampling, LlmQueryCondenser, QueryCondenser, DEFAULT_MAX_TOKENS}`;
  `design_agent::ProposalError`; Python's `_FullTextAgent` and
  `ProposalError` / `ProposalErrorKind`.
- Produces, in Rust:
  - `pub const TRANSPARENCY_PROMPT_VERSION: u32 = 1;`
  - The prompt constants `TRANSPARENCY_SYSTEM_PROMPT`,
    `TRANSPARENCY_TASK_PROMPT` (with `{statements}`, filled with each asked
    statement's definition) and `STATEMENT_DEFINITIONS` (one per
    `Statement`, from spec §4.2's table and the registration rule, quoted
    below).
  - `TRANSPARENCY_CONDENSE_QUERY` (all five), plus each statement's
    `condense_query()` (Task 2). Each asks the digest to keep the
    statement's sentences verbatim, wherever they sit (end-matter, author
    notes, footnotes, methods).
  - `pub fn transparency_prompt_chars(asked: &[Statement]) -> usize`: the
    longest prompt without the paper and title, for the caller's budget.
  - `pub struct TransparencyAgent<'a>`, with `OutcomeAgent`'s builder
    (`new(chat)`, `with_stop`, `with_condenser`, `with_temperature`,
    `with_max_tokens`, `with_max_retries`, `with_condense_config`), and:
    - `pub fn assess(&mut self, title: &str, text: &str, min_similarity: f64) -> Result<TransparencyReply, ProposalError>`:
      asks all five, condensing once with `TRANSPARENCY_CONDENSE_QUERY`
      when over budget.
    - `pub fn recheck(&mut self, title: &str, text: &str, statement: Statement, min_similarity: f64) -> Result<TransparencyReply, ProposalError>`:
      asks that one, condensing with `statement.condense_query()` when over
      budget.
  - Both set `condensed_from_chars`, and locate quotes in `text` as passed.
  - Progress while condensing comes from the condenser, as the outcome
    agent's does: Rust `LlmQueryCondenser::with_progress`, Python the base's
    `condense_progress`. Nothing new.
- Produces, in Python: the same names. `TransparencyAgent(_FullTextAgent)`
  has `assess` and `recheck`, raising `ProposalError`.
- **The registration rule** goes into `STATEMENT_DEFINITIONS[Registration]`
  as spec §4.2 words it:
  - Registration applies to trials (a trial registry) and to systematic
    reviews (a protocol registry: PROSPERO, OSF, INPLASY; PRISMA 2020 item
    24a).
  - For any other design it is `not_applicable`, quoting the sentence that
    shows the design.
  - A registration that is reported counts as reported whatever the
    design.

- [ ] **Step 1: Write the failing tests** in both languages:
  - `assess_whole_paper`: a fitting text, so no condensation and the
    prompt holds the text.
  - `assess_condenses_once`: the query is `TRANSPARENCY_CONDENSE_QUERY`.
  - `recheck_condenses_with_statement_query`
  - `recheck_asks_one_statement`: the prompt names only that one, and a
    five-statement reply is unreadable.
  - `quotes_located_in_whole_text`: a citation's offsets index the paper,
    not the digest.
  - `never_cut`: a 200,000-character text with a small budget is condensed.
    No sent message holds a prefix of the input shorter than it.
  - `stopped_before_call_sends_nothing`
  - `empty_input`, `invalid_similarity`, `partial_digest_is_refused`
    (`condensation_failed`).
  - `prompts_match_fixture`: the constants equal the fixture's.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** both agents. Mirror `OutcomeAgent::propose`
  (Rust) and `OutcomeAgent.propose` (Python) for the flow and the stop.
- [ ] **Step 4: Run the tests, the generator again (no diff), and both gate
  sets.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(quality): transparency agent, Rust and Python on par`.

### Task 4: Docs, and the PR's first half checked

**Files:**
- Modify: bmlib `CHANGELOG.md`, `ROADMAP.md` (a row under *Quality*),
  `HANDOVER.md`, and the module table in `rust/bmlib/src/quality/mod.rs`'s
  doc.

- [ ] **Step 1: Write the entries.** The CHANGELOG names the new modules,
  `is_industry_funder` made public, and the widened PROSPERO pattern.
  HANDOVER says StudyAnalyzer's plan Transparency 2 consumes these.
- [ ] **Step 2: Run both gate sets.** Expected: PASS.
- [ ] **Step 3: Commit** `docs: the transparency agent`.

### Task 5: CRediT roles in JATS canonical text

**Files:**
- Modify: `bmlib/fulltext/jats_parser.py`, `rust/bmlib/src/fulltext/jats_reader.rs`
  (read `<role>` inside the article's own `<contrib>`), `bmlib/fulltext/models.py`
  and `rust/bmlib/src/fulltext/models.rs` (`JATSAuthorInfo.roles`),
  `bmlib/fulltext/canonical/jats.py` and `rust/bmlib/src/fulltext/canonical/jats.rs`
  (an `Author contributions` section), and the shared JATS canonical
  fixture.
- Test: the canonical JATS contract tests in both languages.

**Interfaces:**
- Produces: `JATSAuthorInfo.roles: Vec<String>` (Python `list[str]`), in
  document order, each the role's text, whitespace normalised.
  `AUTHOR_CONTRIBUTIONS_HEADING = "Author contributions"`.
  `JATS_CANONICAL_VERSION = 2`.

- [ ] **Step 1: Write the failing check first.** Add a fixture case
  holding:
  - two `<contrib>`s with `<role vocab="credit">` (PLOS style);
  - an `<author-notes><fn fn-type="COI-statement">`;
  - a `<back><ack>`;
  - a `<back><sec sec-type="data-availability">`.

  Assert that the canonical text holds all four.
- [ ] **Step 2: Run it.** If the author notes, acknowledgements or data
  section are missing, stop and report: the spec assumed they reach the
  text. The roles are expected to be missing.
- [ ] **Step 3: Implement** the roles in both readers. The converter
  writes one block per author, `‹name›: ‹role›, ‹role›`, under
  `AUTHOR_CONTRIBUTIONS_HEADING`, after `Funding`. An article with no roles
  gets no section. Bump `JATS_CANONICAL_VERSION` to 2 in both languages,
  and update Python's digest pin as its test says.
- [ ] **Step 4: Run the fixture tests and both gate sets.** Expected: PASS,
  and the other JATS cases unchanged except for the version string.
- [ ] **Step 5: Commit** `feat(fulltext): CRediT roles in JATS canonical text (jats-2)`.
  Record in the CHANGELOG that stored `jats-1` texts re-derive.

### Task 6: The PR

- [ ] **Step 1: Run both gate sets on the branch head.** Expected: PASS.
- [ ] **Step 2: Open the PR** on hherb/bmlib. The body names:
  - StudyAnalyzer's spec and this plan;
  - the widened PROSPERO pattern and the added patterns;
  - `is_industry_funder` made public;
  - `jats-2`.

  If Task 5 grew large, it may go in a PR of its own that says "merge #N
  first" (bmlib keeps merged branches).
- [ ] **Step 3: After the merge**, record the merge commit for plan
  Transparency 2's re-pin, and any renames under *Changed while building*
  below.

## Changed while building

Recorded 2026-12-09 from bmlib branch `feat/transparency-agent` at head
`f0cb6a91` (worktree `~/src/bmlib-transparency`), bmlib PR #863. Plan
Transparency 2 uses these; check them against the merged commit.

- **`Statement::condense_query()`** was added in Task 3, not Task 2.
- **The replies fixture** is `{min_similarity, cases, prompts}`. Each case
  carries a `warnings` count, so both languages assert the WARN.
- **Registry IDs.**
  - EudraCT accepts connectors between the word and the number
    (`number:`, `No.`, `-Nr.`, `#`).
  - `is_registry_id` also accepts the bare EudraCT number, through a
    pinned `WHOLE_ONLY_PATTERNS`.
  - A leading PROSPERO or EudraCT word is dropped when IDs are compared.
  - `registry_ids_found` filters `named` and `skip` before deduping.
- **`data_level`** on a statement other than `data_availability` is
  dropped with a WARN, not refused.
- **The prompt's example** leaves the statement entry as placeholders, so
  it carries no sample judgement; the facts' examples keep illustrative
  values. It says: one entry per listed statement, each once, no others.
  `TRANSPARENCY_PROMPT_VERSION` is 1.
- **`assess` and `recheck` condense and ask in one call**, as the outcome
  agent does, so no digest is returned to store. *Continue* after a stop
  condenses again.
- **`Funder.industry`** comes from `is_industry_funder(name)` whether or
  not the quote was located. The caller leaves unbacked funders and
  conflicts out of the industry ties.
- **`registry_ids_found`** is not called by the agent. The caller calls it
  with the model's IDs and the References section's span as `skip`.
- **Python names** differ from the Rust ones the tasks use:
  `ALL_STATEMENTS` (not `Statement.ALL`); the tests
  `test_quotes_are_located_in_the_whole_text_not_the_digest`,
  `test_nothing_is_cut`, `test_a_stop_set_before_the_call_sends_nothing`
  and `test_empty_input_and_invalid_similarity_send_nothing`. In Rust,
  `STATEMENT_DEFINITIONS` is an array of pairs.
- **Task 5** found that author notes, acknowledgements and data sections
  already reached the text; only `<role>`s were missing.
  - A `<role>` is kept out of a contributor's name.
  - Rust now cuts from a contributor's own name what Python cuts, so the
    `Author contributions` section is identical in both languages.
  - Python's `RENDERER_VERSION` 7 → 8 (Python's cached JATS renderings
    re-render once; Rust has no equivalent, so not StudyAnalyzer's
    concern).
  - `jats-2`; bmlib-ffi's `JatsAuthor` gains `roles`.
- **Follow-ups**, opened as bmlib issues:
  - #860: unanchored registry patterns;
  - #861: `<role>` edge cases;
  - #862: Rust names in the reference list are not cut as Python cuts
    them.
