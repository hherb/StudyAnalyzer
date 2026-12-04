# Evidence tab 4a: the appraisal file (bmlib) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** bmlib reads, validates and writes the appraisal file
(`bmlib.rob_appraisals`, format version 1) in Python and Rust on par, so
StudyAnalyzer can export reviewers' appraisals and the senior reviewer app
can read them.

**Architecture:** One module per language, `bmlib/quality/appraisal_file.py`
and `rust/bmlib/src/quality/appraisal_file.rs`: wire types, a strict reader
that walks the decoded JSON with a path and refuses the first fault with
`<path>: <reason>`, and a writer that runs the same checks on what it is
about to write. A shared contract fixture, `tests/fixtures/appraisal_file.json`,
built by `scripts/make_appraisal_file.py`, holds valid files and refusals
with their exact messages; both languages assert every one.

**Tech Stack:** Python 3 (stdlib `json`, `re`, `dataclasses`, `enum`),
Rust (`serde_json`, `regex`, `chrono`, all already in `rust/bmlib/Cargo.toml`;
no new dependency).

**Spec:** `docs/superpowers/specs/2026-12-04-evidence-reviewers-export-design.md`
(StudyAnalyzer), §6 and §9 item 1. It builds on EW §8
(`2026-11-09-evidence-weight-design.md`).

## Global Constraints

- Work in a bmlib worktree on its own branch (`feat/appraisal-file`), never
  in the shared `~/src/bmlib` checkout; another session may be live there
  (`git worktree list` first).
- Rust and Python land on par in one PR, held together by the contract
  fixture (bmlib#504's precedent; `evidence_weight.json` is the pattern).
- Every message both languages give is the same string, byte for byte.
- No full text, no path and no URL in the file; identifiers only (EW §8).
- Spans are code points into `CanonicalText.text`.
- No new dependency in either language.
- `format` is `"bmlib.rob_appraisals"`, `format_version` is `1`, the size
  cap `MAX_APPRAISAL_FILE_BYTES = 128 * 1024 * 1024`; constants, named in
  both languages.
- A record's RoB 2 rules are checked only when its `algorithm_version`
  equals `ROB2_ALGORITHM_VERSION`; otherwise it is read whole and its UUID
  listed in `rules_not_checked` (spec §6, *Rules are data*).
- Gates (bmlib CLAUDE.md, plus the maintainer's notes): Python `uv run
  pytest tests/ -v`, `uvx ruff@0.15.20 check .`, `uvx ruff@0.15.20 format
  --check .`, `uv run mypy`; Rust (from `rust/`) `cargo test`, `cargo clippy
  --all-targets --all-features -- -D warnings`, `cargo fmt --check`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`. Run gate
  chains with `set -o pipefail`.

## Review Focus

- **A `true` where a whole number is expected.** Python's `bool` is an
  `int`; the reader must say `is not a whole number`, as Rust does. Pinned
  by refusal `outcome index is true` (Task 1).
- **`1.0` for a whole number, `2**60` for an index.** Python parses `1.0` as
  float, Rust's `as_i64` fails too: both `is not a whole number`; a value
  past `2**53 - 1` is `is out of range` in both. Refusals `n_analysed 1.0`,
  `n_analysed huge`.
- **`NaN` in the file.** Python's `json.loads` accepts it, serde refuses it:
  Python must parse with `parse_constant` refusing, so both say `file: is
  not JSON`. Refusal `NaN literal` (a raw-text refusal, Task 1).
- **Two unknown fields in one object.** Rust's map iterates sorted, Python's
  in file order: both report the one that sorts first. Refusal `two unknown
  fields`.
- **A record under rules this reader does not know** (older, or a newer
  reviewer's app) is read, never refused, even with a question id the
  current rules lack. Valid case `earlier rules` (Task 1).

---

## The format (version 1)

Task 1 writes this into `docs/manual/appraisal_file.md`; both readers
follow it field by field. Types: *text* (a JSON string), *text+* (non-empty
text), *int* (a whole number, 0 to 2^53−1), *num* (a JSON number), *bool*,
*time* (`YYYY-MM-DDTHH:MM:SSZ`, a real UTC calendar time), *uuid*
(lower-case `8-4-4-4-12` hex). `?` means `null` is allowed. Every object
refuses unknown fields.

**File**

| field | type |
|---|---|
| `format` | `"bmlib.rob_appraisals"` |
| `format_version` | int, `1` |
| `export` | Export |
| `reviewer` | Reviewer |
| `appraisals` | list of Appraisal |
| `machine_runs` | list of MachineRun |

**Export**: `uuid` uuid; `kind` `incremental` \| `full`; `exported_at`
time; `producer` {`app` text+, `app_version` text+, `bmlib_version` text+}.

**Reviewer**: `uuid` uuid; `name` text+?; `expertise` `student` \|
`trainee` \| `specialist` \| `methodologist`; `consent` {`version` int ≥ 1,
`given_at` time, `name_included` bool}. `name` is text exactly when
`name_included` is true.

**Paper** (in Appraisal and MachineRun): `pmid` text? (`^[1-9][0-9]*$`),
`ppr` text? (`^PPR[0-9]+$`), `doi` text? (`^10\.[0-9]{4,9}/\S+$` and equal
to its lower case), `pmc_id` text? (`^PMC[0-9]+$`), `title` text?, `text`
{`converter_version` text+, `sha256` (`^[0-9a-f]{64}$`, the SHA-256 of
`CanonicalText.text` as UTF-8)}. A paper may have no identifier (a pasted
text); `text.sha256` still lines it up.

**Appraisal**: `uuid` uuid; `paper` Paper; `blind` bool;
`expertise_at_start` expertise?; `started_at` time; `confirmed_at`,
`revealed_at`, `saved_at`, `set_aside_at` time?; `design` text+?;
`rct_layout` text+?; `outcomes` list of Outcome; `paired_runs` list of uuid
(oldest first, no repeats); `compared_run` uuid? (one of `paired_runs`);
`versions` list of Version (may be empty for a draft not yet answered).

**Outcome** (an appraisal's confirmed one): `name` text+; `timepoint`,
`measure` text?; `scale` `ratio` \| `difference`?; `estimate`, `ci_low`,
`ci_high`, `ci_level` num?; `n_analysed` int?; `from_proposed` int? (the
index in the first paired run's outcome proposals).

**Version**: `number` int (equal to its position); `kind` `first_record`
(number 0) \| `after_reveal` (the rest); `algorithm_version` text+;
`ladder_version` text+; `created_at` time; `frozen_at`, `closed_at` time?;
`domains` list of ReaderDomain; `overalls` list of ReaderOverall.

**ReaderDomain**: `domain` `D1`…`D5`; `outcome` int? (null for D1, an index
into `outcomes` for D2–D5; no two entries share `domain` and `outcome`);
`answers` list of ReaderAnswer (no two share `question`); `derived`,
`override` judgement?; `note` text?.

**ReaderAnswer**: `question` (`^[1-9]\.[1-9][0-9]*$`); `answer` `Y` \| `PY`
\| `PN` \| `N` \| `NI`?; `mark` {`start` int, `end` int (> `start`),
`text` text+}?; `used` {`protocol`, `registry`, `supplement` bool}.

**ReaderOverall**: `outcome` int (an index into `outcomes`, no repeats);
`escalate` bool?; `derived`, `override` judgement?; `ladder` Ladder?.

**Ladder**: `start`, `level` level?; `weight` num?; `error` text+?;
`steps` list of {`reason` text+, `judgement` judgement?, `n` int?,
`threshold` int?, `levels` int}. *judgement* is `low` \| `some_concerns` \|
`high`; *level* is `high` \| `moderate` \| `low` \| `very_low`.

**MachineRun**: `uuid` uuid; `paper` Paper; `model` text+; `created_at`
time; `status` `incomplete` \| `complete`; `kind` `not_covered` \|
`no_primary_outcome` \| `assessed`?; `too_long` bool; `versions`
{`design_prompt`, `outcome_prompt`, `rob2_prompt` int; `algorithm`,
`ladder` text+; `ladder_settings` an object, carried as data, its members
unchecked}; `appraisal` uuid? (the appraisal it is paired with); `steps`
list of Step.

**Step**: `kind` `design` \| `outcomes` \| `domain` \| `escalation`;
`domain` domain?; `outcome` int?; `status` `pending` \| `done` \|
`failed`; `condensed` bool?; `failure` {`message` text+, `retryable` bool,
`status` int?}?; `result` object?. Valid (kind, domain, outcome): design
and outcomes with neither; domain with `D1` and no outcome, or `D2`–`D5`
with one; escalation with an outcome and no domain. `failure` is present
on every failed step (a pending one may keep it). `result` is present
exactly when `status` is `done`, and its shape follows `kind`:

- design: `design` text+, `rct_layout` text+?, `reasoning` text, and Lost.
- outcomes: `outcomes` list of {`name` text+, `timepoint`, `measure`
  text?, `scale` scale?, `estimate`, `ci_low`, `ci_high`, `ci_level` num?,
  `n_analysed` int?, `result_error` text+?, and Lost}.
- domain: `judgement` judgement; `ignored` list of question ids;
  `facts_outcome` text+?; `answers` list of {`question`, `answer`
  answer (not null), `reasoning` text, and Lost}; `d5` {`facts` list of
  {`fact` text+, `claimed` bool, `verdict` text+, and Lost},
  `measurements` list of {`label` text+, `second_look` {`asked`,
  `retryable` bool, `error` text+?, `status` int?}, and Lost}, `analysis`
  {`differs` bool, and Lost}?}? (only on D5).
- escalation: `escalation` `not_needed` \| `asked` \| `failed`;
  `escalate` bool?; `reasoning` text?; `overall` judgement?; `ladder`
  Ladder?.

**Lost** (fields merged into the object that has them): `quotes` list of
Quote; `quotes_not_found` list of text+; `quotes_contradicted` list of
{`quote` text+, `contradiction` text+}; `quotes_dropped` int.
**Quote**: `role` `quote` \| `named` \| `result` \| `second_look` \|
`planned` \| `reported`; `text` text+; `start`, `end` int (`end` > `start`);
`similarity` num in [0, 1]; `exact` bool.

**Across the file**: no two appraisals, and no two machine runs, share a
`uuid`. A run's `appraisal` and an appraisal's `paired_runs` may name a
record not in the file (an incremental export sends each once). A later
file's copy of a record (same uuid, later `export.exported_at`) replaces
an earlier one's.

**Rules** (only for a version or run whose algorithm version is
`ROB2_ALGORITHM_VERSION`): each answer's `question` is one of
`questions(domain)`, and a non-null `answer` is in
`allowed_answers(question)`.

### Messages

`<path>: <reason>`. A path is the field's place from the top, members by
name and list items by index: `appraisals[0].versions[1].domains[2].answers[0].answer`.
Faults of the file as a whole use the path `file`. The reader checks an
object's unknown fields first (reporting the one that sorts first by code
point), then its fields in the table's order, then its cross-field rules;
list items in order; the first fault ends the read. Reasons, exactly:

| fault | reason |
|---|---|
| bytes over the cap | `is larger than 134217728 bytes` (path `file`) |
| not UTF-8 / not JSON / NaN or Infinity | `is not UTF-8` / `is not JSON` (path `file`) |
| top level not an object | `is not an object` (path `file`) |
| field absent | `is missing` |
| unknown member | `has an unknown field <name>` (path: the object) |
| wrong JSON type | `is not text` / `is not a whole number` / `is not a number` / `is not true or false` / `is not a list` / `is not an object` |
| empty text+ | `is empty` |
| int below 0 / above 2^53−1 | `is negative` / `is out of range` |
| enum value | `is not one of <a>, <b>, …` (the table's values, in its order) |
| `format` | `is not bmlib.rob_appraisals` |
| `format_version` > 1 | `<n> is newer than this reader's 1; update bmlib` |
| `format_version` < 1 | `is not a known version` |
| uuid / time / sha256 | `is not a UUID` / `is not a UTC time (YYYY-MM-DDTHH:MM:SSZ)` / `is not a lower-case SHA-256` |
| pmid / ppr / doi / pmc_id | `is not a PMID` / `is not a preprint accession` / `is not a lower-case DOI` / `is not a PMC ID` |
| question id | `is not a question id` |
| a repeat (uuid, paired run, domain+outcome, question, overall outcome) | `repeats <path of the first>` |
| `name` vs `name_included` | `must be text exactly when consent.name_included is true` (path `reviewer.name`) |
| `compared_run` | `is not one of paired_runs` |
| version `number` / `kind` | `is not <i>` / `must be first_record` or `must be after_reveal` |
| ReaderDomain/Step `outcome` | `must be null for D1` / `must be an outcome index` / `is not an index into outcomes` (Step: no index check) |
| Step combination | `is not a valid step (kind, domain, outcome)` (path: the step) |
| Step `result` / `failure` | `must be present exactly when status is done` / `is missing on a failed step` |
| `d5` on a domain other than D5 | `is only for D5` |
| mark / quote `end` | `is not after start` |
| `similarity` | `is not between 0 and 1` |
| rules: question / answer | `is not a question of <D>` / `is not allowed for <question>` |

### The API (both languages, same names)

- `read_appraisal_file(data: bytes) -> AppraisalFileRead`; Python raises
  `AppraisalFileError(message)`, Rust returns `Result<AppraisalFileRead,
  AppraisalFileError>` (`Display` is the message).
- `AppraisalFileRead`: `file: AppraisalFile`, `rules_not_checked: list of
  uuid` (appraisals with any version, and runs, under unknown rules; file
  order, appraisals first).
- `write_appraisal_file(file: AppraisalFile) -> bytes`: builds the wire
  form, runs the reader's checks on it (the same error on a fault), and
  returns UTF-8 JSON (Python `json.dumps(..., ensure_ascii=False,
  indent=2)`; Rust `serde_json::to_vec_pretty`). Byte equality between the
  languages is not promised; equality of the decoded value is.
- Types, one per table above, fields as named there:
  `AppraisalFile`, `ExportInfo`, `Producer`, `Reviewer`, `Consent`,
  `PaperRef`, `TextRef`, `Appraisal`, `AppraisalOutcome`, `AppraisalVersion`,
  `ReaderDomain`, `ReaderAnswer`, `Mark`, `SourcesUsed`, `ReaderOverall`,
  `LadderRecord`, `LadderStepRecord`, `MachineRun`, `RunVersions`, `RunStep`,
  `StepFailure`, `StepResult` (a tagged union by step kind:
  `DesignResult`; `OutcomesResult` with `OutcomeRecord`; `DomainRecord`
  with `MachineAnswerRecord` and `D5Record`, which holds `FactRecord`,
  `MeasurementRecord` with `SecondLook`, and `AnalysisRecord`;
  `EscalationResult`), `Lost`, `QuoteRecord`, `ContradictedRecord`; new
  enums `ExportKind`, `Expertise`, `VersionKind`, `RunStatus`, `RunKind`,
  `StepKind`, `StepStatus`, `EscalationState`, `QuoteRole`. Reuse bmlib's
  `Answer`, `Judgement`, `Domain` (`rob2_algorithm`), `Level` and
  `EffectScale` (`evidence_ladder`). `ladder_settings` is a JSON object
  (`dict[str, Any]` / `serde_json::Map<String, Value>`); times, uuids and
  identifiers stay text, validated.
- Python: `from_dict` / `to_dict` on each type, as `evidence_weight.py`.
  Rust: `from_json(&Value, path)` / `to_json()` as `evidence_weight.rs`.

---

### Task 1: The manual page and the shared fixture

**Files:**
- Create: `docs/manual/appraisal_file.md` (the format above, the API, a
  ten-line Python example reading a folder of files and keeping the latest
  copy of each record by uuid)
- Modify: `docs/manual/quality.md`, `docs/manual/index.md` (a link each)
- Create: `scripts/make_appraisal_file.py`
- Create: `tests/fixtures/appraisal_file.json`

**Interfaces:**
- Produces: the fixture, `{"cases": [{"name", "file", "rules_not_checked"}],
  "refusals": [{"name", "change", "error"}], "raw_refusals": [{"name",
  "text", "error"}]}`. A refusal's `change` applies to `cases[0].file` as in
  `make_evidence_weight.py`'s `apply_change` (`path`; `set` or `remove`).
  `raw_refusals` are whole files as text (not-JSON, NaN, top level a list).
  The size cap is tested in each language's unit tests, not in the fixture.

- [ ] **Step 1: Write `scripts/make_appraisal_file.py`**

It builds the cases as literal dicts (it does not import the module under
test) and writes the fixture with `ensure_ascii=False, indent=1`. Cases:
1. `full export`: a named reviewer; appraisal A (saved, blind, versions 0
   and 1 under `ROB2_ALGORITHM_VERSION`, D1 and D2–D5 for one outcome,
   one mark, one sources tick, an override, a note, an overall with a
   ladder of two steps, two paired runs with the second compared);
   appraisal B (set aside, confirmed, no versions); run R1 (complete,
   assessed, paired with A: a design step, an outcomes step, D1–D5 steps
   with D5's facts, measurements and analysis, an escalation step with a
   ladder; quotes of three roles, a not-found and a contradicted quote);
   run R2 (incomplete, unpaired, a failed D3 step with its failure and a
   pending step after it). `rules_not_checked`: `[]`.
2. `incremental, nameless`: `name` null, `name_included` false, one
   appraisal whose `paired_runs` names a run not in the file, no runs.
   `rules_not_checked`: `[]`.
3. `earlier rules`: one appraisal whose version has
   `algorithm_version` `"rob2-2019-08-22/assignment/parallel/0"` and an
   answer to question `9.9` in D1, and one run under the same version.
   `rules_not_checked`: both uuids, appraisal first.

Refusals (each with its exact message, written from the Messages table),
at least: every row of the Messages table once; and by name `outcome index
is true`, `n_analysed 1.0`, `n_analysed huge` (2^60), `two unknown fields`
(`zz` and `aa` added to `export`: reports `aa`), `uuid upper case`, `time
without Z`, `time 2026-02-30T00:00:00Z`, `doi upper case`, `pmid leading
zero`, `repeated appraisal uuid`, `repeated question in a domain`,
`compared run not paired`, `version 1 numbered 2`, `D1 with an outcome`,
`D3 outcome past outcomes`, `result on a pending step`, `failed step
without failure`, `d5 on D3`, `mark end before start`, `similarity 1.5`,
`NI to 3.2 under current rules`, `question 1.9 in D1 under current rules`,
`format_version 2`, `format_version 0`, `name without consent`. Raw:
`not JSON`, `NaN literal`, `a list at the top`.

- [ ] **Step 2: Run it and check the fixture**

Run: `uv run python scripts/make_appraisal_file.py && python -c "import json; d=json.load(open('tests/fixtures/appraisal_file.json')); print(len(d['cases']), len(d['refusals']), len(d['raw_refusals']))"`
Expected: `3 N 3`, N at least 45.

- [ ] **Step 3: Write `docs/manual/appraisal_file.md` and the two links**

The format section above, verbatim apart from headings, plus the API and
the example. Reflow to the manual's width.

- [ ] **Step 4: Commit**

```bash
git add scripts/make_appraisal_file.py tests/fixtures/appraisal_file.json docs/manual/
git commit -m "docs(quality): the appraisal file's format and its shared fixture"
```

### Task 2: Python

**Files:**
- Create: `bmlib/quality/appraisal_file.py`
- Modify: `bmlib/quality/__init__.py` (export what `evidence_weight` exports
  alike, if it re-exports)
- Test: `tests/test_appraisal_file.py`, `tests/test_appraisal_file_contract.py`

**Interfaces:**
- Consumes: `Answer`, `Judgement`, `Domain`, `questions`, `allowed_answers`,
  `ROB2_ALGORITHM_VERSION` (`bmlib.quality.rob2_algorithm`); `Level`,
  `EffectScale` (`bmlib.quality.evidence_ladder`).
- Produces: the API above, `FORMAT = "bmlib.rob_appraisals"`,
  `FORMAT_VERSION = 1`, `MAX_APPRAISAL_FILE_BYTES`.

- [ ] **Step 1: Write the contract test**

```python
@pytest.mark.parametrize("case", CONTRACT["cases"], ids=lambda c: c["name"])
def test_case_reads_and_writes_back(case):
    read = read_appraisal_file(json.dumps(case["file"]).encode())
    assert read.rules_not_checked == case["rules_not_checked"]
    assert json.loads(write_appraisal_file(read.file)) == case["file"]

@pytest.mark.parametrize("refusal", CONTRACT["refusals"], ids=lambda r: r["name"])
def test_refusal(refusal):
    wire = copy.deepcopy(CONTRACT["cases"][0]["file"])
    apply_change(wire, refusal["change"])
    with pytest.raises(AppraisalFileError) as e:
        read_appraisal_file(json.dumps(wire, ensure_ascii=False).encode())
    assert str(e.value) == refusal["error"]

@pytest.mark.parametrize("raw", CONTRACT["raw_refusals"], ids=lambda r: r["name"])
def test_raw_refusal(raw): ...  # read_appraisal_file(raw["text"].encode()) raises raw["error"]
```

`apply_change` is imported from the script, as the evidence-weight
contract test does.

- [ ] **Step 2: Write the unit tests in `tests/test_appraisal_file.py`**

`test_over_the_cap_is_refused` (`b" " * (MAX_APPRAISAL_FILE_BYTES + 1)` →
`file: is larger than 134217728 bytes`), `test_not_utf8_is_refused`
(`b"\xff"` → `file: is not UTF-8`), `test_writer_refuses_what_the_reader_refuses`
(a `Reviewer` with a name and `name_included=False` →
`reviewer.name: must be text exactly when consent.name_included is true`),
`test_writer_output_is_utf8_unescaped` (a title `"Lösung"` appears as
UTF-8 bytes, not `ö`).

- [ ] **Step 3: Run them to see them fail**

Run: `uv run pytest tests/test_appraisal_file.py tests/test_appraisal_file_contract.py -v`
Expected: FAIL, `ModuleNotFoundError: bmlib.quality.appraisal_file`.

- [ ] **Step 4: Implement `bmlib/quality/appraisal_file.py`**

Frozen dataclasses with `from_dict(data, path)` / `to_dict()`; a small
private reader (`_Obj(path, dict)` with `text`, `text_plus`, `int_`, `num`,
`bool_`, `enum`, `obj`, `list_`, each with an `optional` form) that
produces the Messages table's reasons. `json.loads(text,
parse_constant=_refuse)` for NaN/Infinity; `isinstance(v, bool)` is
checked before `int`; a time is checked with the regex then
`datetime.strptime(v, "%Y-%m-%dT%H:%M:%SZ")`.

- [ ] **Step 5: Run the tests to see them pass**

Run: `uv run pytest tests/test_appraisal_file.py tests/test_appraisal_file_contract.py -v`
Expected: all PASS.

- [ ] **Step 6: Run the Python gates**

Run: `set -o pipefail; uv run pytest tests/ -q && uvx ruff@0.15.20 check . && uvx ruff@0.15.20 format --check . && uv run mypy`
Expected: exit 0.

- [ ] **Step 7: Commit**

```bash
git add bmlib/quality/ tests/test_appraisal_file.py tests/test_appraisal_file_contract.py
git commit -m "feat(quality): read and write the appraisal file (Python)"
```

### Task 3: Rust

**Files:**
- Create: `rust/bmlib/src/quality/appraisal_file.rs`
- Modify: `rust/bmlib/src/quality/mod.rs` (`pub mod appraisal_file;`)
- Test: `rust/bmlib/tests/appraisal_file_contract.rs`; unit tests in the
  module

**Interfaces:**
- Consumes: `rob2_algorithm::{Answer, Judgement, Domain, questions,
  allowed_answers, ROB2_ALGORITHM_VERSION}`, `evidence_ladder::{Level,
  EffectScale}`.
- Produces: the API above with Rust signatures:
  `pub fn read_appraisal_file(data: &[u8]) -> Result<AppraisalFileRead, AppraisalFileError>`,
  `pub fn write_appraisal_file(file: &AppraisalFile) -> Result<Vec<u8>, AppraisalFileError>`,
  `pub struct AppraisalFileError { pub message: String }`,
  `pub const FORMAT: &str`, `pub const FORMAT_VERSION: u64`,
  `pub const MAX_APPRAISAL_FILE_BYTES: usize`. StudyAnalyzer's export
  (plan 4c) builds an `AppraisalFile` and calls the writer.

- [ ] **Step 1: Write the contract test**, the three loops of Task 2 Step 1
  over `include_str!("../../../tests/fixtures/appraisal_file.json")`, with
  `apply_change` written as in `evidence_weight_contract.rs`; a case
  asserts `rules_not_checked` and that
  `serde_json::from_slice::<Value>(&write_appraisal_file(&read.file)?)` equals
  the case's `file`.

- [ ] **Step 2: Write the unit tests**: `over_the_cap_is_refused`,
  `not_utf8_is_refused`, `writer_refuses_what_the_reader_refuses`, as in
  Task 2 Step 2.

- [ ] **Step 3: Run them to see them fail**

Run: `cd rust && cargo test appraisal_file`
Expected: FAIL to compile, `appraisal_file` not found.

- [ ] **Step 4: Implement `rust/bmlib/src/quality/appraisal_file.rs`**

Structs with pub fields and doc comments; a private path-carrying reader
over `serde_json::Value` producing the Messages table's reasons;
`to_json()` building a `Value` (every `None` written as `null`, never
skipped). Whole numbers: `as_u64` within `MAX_SAFE_INT = (1 << 53) - 1`,
a negative `as_i64` is `is negative`, a float is `is not a whole number`.
Unknown fields: the first key in the map's (sorted) order not in the
object's field list. Times: the regex, then
`NaiveDateTime::parse_from_str(v, "%Y-%m-%dT%H:%M:%SZ")`.

- [ ] **Step 5: Run the tests to see them pass**

Run: `cd rust && cargo test appraisal_file`
Expected: all PASS.

- [ ] **Step 6: Run the Rust gates**

Run: `cd rust && set -o pipefail && cargo test && cargo clippy --all-targets --all-features -- -D warnings && cargo fmt --check && RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`
Expected: exit 0.

- [ ] **Step 7: Commit**

```bash
git add rust/bmlib/src/quality/ rust/bmlib/tests/appraisal_file_contract.rs
git commit -m "feat(quality): read and write the appraisal file (Rust)"
```

### Task 4: Changelogs, handover, PR

**Files:**
- Modify: `CHANGELOG.md`, the Rust crate's changelog, `HANDOVER.md`,
  `ROADMAP.md` (bmlib); in StudyAnalyzer, this plan's *Changed while
  building* and `HANDOVER.md`.

- [ ] **Step 1: Changelog entries** (Unreleased, both): the appraisal file,
  format version 1, its reader and writer, the manual page.
- [ ] **Step 2: bmlib HANDOVER and ROADMAP**: the piece landed (EW §9
  piece 6); StudyAnalyzer's plans 4b and 4c consume it.
- [ ] **Step 3: Run every gate of both languages once more**, as Task 2
  Step 6 and Task 3 Step 6. Expected: exit 0.
- [ ] **Step 4: Commit, push, open the PR** against bmlib `main`, naming
  StudyAnalyzer's design and this plan, and listing the refusals' count.
- [ ] **Step 5: Record in this plan's *Changed while building*** anything
  that moved, and the PR number in StudyAnalyzer's HANDOVER.

## Changed while building

Built on bmlib branch `feat/appraisal-file` (subagent-driven, a review
after each task and a whole-branch review). The committed manual,
`docs/manual/appraisal_file.md`, is the format's text; where it and the
format section above differ, the manual holds. What moved:

- **Top-level order** (R5): `format`, then `format_version`, are checked
  before unknown fields, so a newer file always says to update bmlib.
- **A Step's outcome faults** (R4) give only the combination message; the
  `outcome` messages are ReaderDomain's, except an unpaired run's index
  check (R14).
- **JSON is read as serde_json reads it** (R7): integers only within
  u64 / i64, `-0` and others are floats, a non-finite number, a lone
  surrogate or nesting 128 deep is `file: is not JSON`; the last duplicate
  key wins. Python mirrors serde with `parse_int` / `parse_float` hooks and
  a walk after parsing.
- **The writer re-reads its own bytes** (R8) and writes *num* fields as
  floats.
- **DOI suffix** (R9): no whitespace and no control character, checked by
  hand (Python's and Rust's `\S` differ on U+001C–U+001F).
- **New refusals** (R10): a done step with a failure; year 0000; second 60.
- **Machine-side meaning** (R14): a paired run's step `outcome` indexes the
  appraisal's confirmed outcomes, an unpaired run's its own outcomes step
  (range-checked when that step is done).
- **Quote roles are text** (R15), not a closed enum; the remaining closed
  enums are shape, and a new value bumps `format_version`.
- **Unknown field names are quoted as JSON** in messages (R16), never
  truncated.
- **Repeated machine answers and steps are refused** (R18).
- **Rust API** (R12, R20): a private path-carrying reader and a
  serde-derived writer (no public `from_json` / `to_json`);
  `AppraisalFileError` has `path`, `reason` and `message`; `Lost` is
  `Default`. Rust's `serde_json` has `float_roundtrip` on, which Cargo's
  feature unification turns on across StudyAnalyzer's workspace once 4c
  re-pins. Rust also exports `MAX_WHOLE_NUMBER`, `MIN_SIMILARITY`,
  `MAX_SIMILARITY` and `MIN_CONSENT_VERSION`.
- **Python's error** is `AppraisalFileError(path, reason)`; `str(error)`
  is `<path>: <reason>`. `bmlib.quality` re-exports the reader, the writer
  and the types, not `FORMAT` / `FORMAT_VERSION` (import them from
  `bmlib.quality.appraisal_file`).
- **Two more message rows**: `consent.version` below 1 is `is not a known
  version`; a ReaderOverall `outcome` past `outcomes` is `is not an index
  into outcomes`.
- **The fixture** holds 3 cases, 107 refusals and 12 raw refusals after the
  finalcheck review (Step 2 expected 3 N 3).
- **DOI case is ASCII only** (finalcheck review): a DOI is refused for an
  A–Z capital, never for a capital elsewhere, since case mapping follows
  each runtime's Unicode tables (U+A7CB split Python 3.13 from Rust 1.98).
- **The contract suite** runs with `cargo test --test
  appraisal_file_contract` (a name filter skips it).
- **Left as known limits:** a run's `appraisal` and an appraisal's
  `paired_runs` are not cross-checked; no multi-fault refusals pin the
  cross-field order (the manual's *Check order* does).
