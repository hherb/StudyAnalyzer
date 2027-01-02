# iOS 2: the rule for the library's folder (bmlib) Implementation Plan

**Goal:** bmlib says which folder is the paper library when the user picks a
folder on a phone, the same in Rust, Python and `bmlib-ffi`, so StudyAnalyzer
and MedicalFactChecker come to the same folder from the same pick.

**Spec:** `docs/superpowers/specs/2027-01-01-ios-design.md`, §4.1, §4.3 and
§9 step 2 (section numbers below are its). bmlib issue #1009.

**Architecture:** Two calls beside `Library::open`, in the `library` module's
`open.rs` and `library.py`, with no new module and no new dependency.
`open_in` is for a fresh pick and may make a library; `find_in` is for a
folder remembered from an earlier pick and never makes one. A new section of
the shared fixture `tests/fixtures/library_cases.json` holds both to one
behaviour, run by the Rust, Python and FFI suites.

## Global Constraints

- Work in the bmlib worktree `~/src/bmlib-library-folder`, branch
  `feat/library-folder-rule`; never the shared `~/src/bmlib` checkout.
- Rust, Python and `bmlib-ffi` in one PR, held by one fixture section.
- `Library::open` / `open_library` (the desktop's rule) does not change.
- bmlib's gates (its CLAUDE.md, plus `uv run mypy` and `uvx ruff@0.15.20`).

## The builder's calls

- **Two calls, not a flag**, so an app cannot make a library at launch by
  passing the wrong value (§4.3: resuming never makes one).
- **A damaged or newer marker is not passed over**: a picked folder whose
  marker is refused fails, and no `Paper library` is made beside it.
- **A folder inside a library is refused as `NotALibrary`** with its reason in
  words, not as a new error kind. It is tested only when a library would be
  made.
- **How the inside of a library is known**: a folder above the picked one
  (links resolved) holds a marker; or a record a library writes shows the
  picked folder to be a `records/`, a paper's folder, the Retraction Watch
  folder, or a library's `papers/`. A name alone (`papers`, `records`) is not
  evidence.
- **Other apps' files are barely read**: only `.json` files of at most
  `MAX_RECORD_PROBE_BYTES` (1 MiB), in the picked folder and in folders named
  `records`.
- **`find_in` makes a missing `papers/`** in the library it finds, as `open`
  does. It makes no marker and no `Paper library`.

## Tasks

- [x] **1. The fixture.** A section `open_in` in `library_cases.json`: a tree
  of entries, the picked path, the call (`open_in` or `find_in`), what is
  expected (the library's path and `made`, or the error and its reason), and
  the tree afterwards, so a refusal and `find_in` are shown to make nothing.
- [x] **2. Rust.** `LIBRARY_FOLDER`, `Chosen`, `Library::open_in`,
  `Library::find_in`; `open` refactored onto a private `open_at(root, make)`.
  The contract test in `tests/library_contract.rs`.
- [x] **3. Python.** `LIBRARY_FOLDER`, `Chosen`, `open_library_in`,
  `find_library_in`; the contract test in `tests/test_library_contract.py`.
- [x] **4. `bmlib-ffi`.** `library_open_in` (a `ChosenLibrary` record) and the
  constructor `PaperLibrary::find_in`; the fixture through the FFI.
- [x] **5. Docs.** Both manuals, both changelogs, bmlib's DECISIONS, HANDOVER,
  ROADMAP and CLAUDE.md, and the FFI's README.

## As built

bmlib PR #1010, in two commits: the rule, then what its review found.

**Changed by the review** (an independent pass before the PR):

- The first cut read every file in any `records/` folder whole to look for a
  library's record: 1 GB of memory for another app's 1 GB recording. Hence
  the limit on what is read, above.
- A library's own `records/` and its Retraction Watch folder were not known
  as the inside of a library, and a link into a library skipped the look
  above the folder. Both are refused now.
- The refusal named the library's folder, which read differently in Rust and
  Python for a path with `..`; the reason is now the same words in both.
- The fixture pins each refusal's reason and the folder it names, and the
  FFI's runner checks the tree afterwards as the other two do.

The fixture section has 27 cases; two more tests in each language cover the
size limit at its boundary and a link into a library. 16 mutants of the Rust
rule and 13 of the Python one each fail a test.

**Not seen on a phone**: that iOS hides the folders above a picked one. The
code expects it (a folder that cannot be examined is no evidence), so on a
phone a folder inside another app's library with no record in it (an
**empty** `papers/`) is not refused and gets a library of its own; the app's
*Made a new paper library* line (§4.2) is what tells the user. The hand check
is the first entry of `docs/HAND-CHECKS.md`, owed once step 3 is built.

**Accepted**: a paper's folder copied out of a library into the picked folder
reads as a library's `papers/` and is refused. **Not tested**: a picked folder
that cannot be listed.
