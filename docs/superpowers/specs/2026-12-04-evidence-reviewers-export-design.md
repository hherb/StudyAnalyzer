# Reviewers and the appraisal file in the Evidence weight tab: design

_2026-12-04. Status: approved by the maintainer 2026-12-05. Phase 4 of the
Evidence weight tab, as the [tab design](2026-11-24-evidence-weight-tab-design.md) (§1,
cited as TAB) numbers the phases. It builds EW §6 and §8 of
[the evidence-weight design](2026-11-09-evidence-weight-design.md) (cited
as EW) on [the reader's appraisal](2026-11-26-evidence-appraisal-design.md)
(cited as APP), whose decisions stand. The main design's rules (bmlib
first, one canonical text, verified citations, persist everything,
sandbox) all apply._

## 1. What it is, and why

Reviewers appraise trials in StudyAnalyzer and send their appraisals to
the maintainer as a file. The maintainer sets each reviewer's appraisals
against other reviewers' and the machine's, in a small **senior reviewer
app** of its own, likely in Python, reading the files through bmlib. That
app is a separate project; this phase makes the files it reads.

The why is EW §1's calibration: the pipeline cannot be trusted until its
judgements have been set against human ones on many papers, and the humans
are the maintainer's junior doctors, later colleagues and students. Files
accumulate from many people and many app versions, so the format must be
stable, versioned and documented from the first file (EW §3).

Reviewers work both ways (maintainer, 2026-12-04): **each on their own
device, and several on one shared install** (a teaching room). Today the
app has one unnamed reader per install (APP §11, *Known limits*). This
phase adds named reviewers and keeps each one blind on a shared device.

## 2. Goals, non-goals, anti-goals

**Goals**

- Reviewers on the device: a display name, a stable pseudonymous ID, an
  expertise level, consent with its text's version (§3, §5).
- Choosing who is appraising on a shared install, and blinding per
  reviewer (§4).
- Today's unnamed appraisals going to the first reviewer (§4.4).
- The appraisal file: types, writing and validated reading, in bmlib, Rust
  and Python on par with shared contract fixtures (EW §9 piece 6; §6).
- *Export my appraisals*, incremental by default, full on request, through
  the save dialog (§7).

**Non-goals (this phase)**

- **Import into StudyAnalyzer** (EW §8's import). The files are read by
  the senior reviewer app, through bmlib's Python reader (maintainer,
  2026-12-04). Nothing in StudyAnalyzer reads another person's file.
- The agreement and conformance measures between raters, and any view of
  them (EW §7). They are the senior reviewer app's.
  *Amended 2026-12-28:* both are now designed for StudyAnalyzer, in
  [the agreement design](2026-12-28-agreement-view-design.md) (§10 there).
- The senior reviewer app itself.
- Logins, passwords or accounts. A reviewer is a name on the device (EW §6).
- One person across devices. The pseudonymous ID is per reviewer per
  install (EW §6), so one person on two devices is two reviewers in the
  files, unless the senior reviewer app joins them (accepted).
- Deleting a reviewer. Their appraisals are research data; a reviewer is
  never removed (as no paper file is removed automatically).
- Export on phones (phase 4 of the main design brings the share sheet).

**Anti-goals** (EW §2 and APP §2 hold in full; these are the ones this
phase can break)

- **Anchoring a reviewer through another.** On a shared install, nothing
  another reviewer answered, and no machine verdict shown only to another
  reviewer, reaches the current reviewer's screen before their own reveal.
- **A blind record that is not blind.** Blindness is judged per reviewer:
  an appraisal is blind only if nothing of the machine's RoB 2 judgement
  had been shown *to that reviewer* when it started.
- **A file the reader app cannot trust.** A file the reader accepts is
  whole and checked field by field; a file it cannot read is refused with
  the reason, never half-read.
- **A file that cannot be read later.** Any change to the format's shape
  bumps its version; every bmlib release reads every earlier version.
- **Leaking a name.** The display name leaves the device only if its
  reviewer ticked that it may (EW §6).
- **Losing data.** Nothing a reviewer entered is dropped by the migration,
  a switch of reviewer, or a failed export.

## 3. Reviewers

- A reviewer has a **display name** (unique on the install, compared
  without case; it can be renamed), a **pseudonymous ID** (a random UUID
  made when the reviewer is created, never changed, never shown as a
  name), an **expertise level**, and the time they were added.
- *My call:* expertise is one of `student`, `trainee` (a doctor in
  training), `specialist` and `methodologist` (experienced in systematic
  reviews), stored as these slugs and labelled in words. It can be changed;
  each appraisal stores the level its reviewer had when it started, so a
  file says how experienced the reviewer was at the time.
- **Where:** Settings gets a *Reviewers* section: the list, *Add reviewer*
  (name and expertise), rename, change expertise, consent (§5), and the
  export actions (§7).
- **Who is appraising.** The current reviewer is a setting. The Evidence
  tab's header names them, with *Switch* beside the name when the install
  has more than one reviewer.
  - *My call:* with two or more reviewers, the first time the Evidence tab
    opens in a launch it asks *Who is appraising?* (the list and *Add
    reviewer*) before it shows anything, so on a shared device nobody
    appraises under the last person's name by accident. With one reviewer
    it never asks.
  - With no reviewer yet, the Evidence tab asks for a name and expertise
    before it shows anything (§4.4).
- **Switching** is allowed at any time outside a running save. A machine
  run in progress goes on (runs belong to the paper, §4); the tab reopens
  on the new reviewer's state of the paper.

## 4. Blinding per reviewer

What APP §3 decides per paper becomes per paper **and reviewer**. Machine
runs stay the paper's, shared on the install; what is shown, and to whom,
becomes the reviewer's.

### 4.1 Shown marks

Today `evidence_runs.first_shown_at` records that a run's verdict was
shown, on the install. It becomes a table of **shown marks**: run,
reviewer, first shown at. Every place that sets `first_shown_at` today
(`evidence_store::mark_shown`, the reveal in `appraisal_store`) sets the
current reviewer's mark instead. Every read that decides blindness or
entry (`evidence_store::any_shown` and its callers: the blind-at-start
check in `appraisal_store`, `evidence_view`) reads this reviewer's marks.
Whatever stands for `first_shown_at` afterwards (§10) records only the
earliest mark on the install and decides nothing for a reviewer.

### 4.2 Entering the tab

APP §3's rules, read with *this reviewer*:

- **No run of the paper has been shown to this reviewer and they have no
  appraisal of it:** the two buttons (*Show the machine's verdict* /
  *Appraise it yourself first*). Another reviewer's marks and appraisals
  do not count.
- **A run has been shown to this reviewer:** phase 2's view and *Appraise
  it yourself* (not blind), as now.
- **This reviewer has an open appraisal:** the tab opens on it.
- **Set aside** works as now, per reviewer. *At most one open appraisal
  per paper* becomes *per paper and reviewer*.

### 4.3 What a reviewer can see of the others

- **Another reviewer's appraisal is never shown in the app**, in any
  state, not even after both have revealed. It leaves the device only in
  its own reviewer's export.
  *Amended 2026-12-28:* it is never shown in the Evidence tab, compare
  or the Overview; the Agreement screen shows it, and only from a file
  that reviewer exported
  ([the agreement design](2026-12-28-agreement-view-design.md), §9, §10).
- **The run picker** (*runs ▾*) and `evidence_view` list a run only if it
  is unpaired and shown to this reviewer, or paired with one of this
  reviewer's revealed appraisals. A run paired with another reviewer's
  appraisal is never listed or served.
- An unpaired run that was shown only to someone else is not listed
  either: this reviewer gets the choice first, and *Show the machine's
  verdict* then shows the newest run (or starts one) and marks it.
- Each reviewer's blind appraisal keeps its own paired run, as APP §4
  built it, so three reviewers on one paper make three paired runs
  (accepted cost, maintainer, 2026-12-04).
- **Accepted limit** (*my call*): the other tabs (Interrogator, PICO,
  PRISMA) stay the paper's, shared on the install. A conversation another
  reviewer had about the paper is visible to all; it is not the machine's
  RoB 2 judgement, which is what blinding guards.

### 4.4 Today's data

The migration adds the reviewer to appraisals and shown marks with no
reviewer set (the unnamed reader). Each existing `first_shown_at` becomes
a mark with no reviewer. When the **first reviewer** is created, every
row without a reviewer becomes theirs, in the same transaction. Until a
reviewer exists, the Evidence tab asks for one before anything else (§3),
so no new row is ever written without one. Each existing appraisal's
expertise at start is left empty (*unknown*), never guessed.

## 5. Consent

- Before a reviewer's **first export**, the export asks for consent: the
  consent text, a tick *My display name may be included* (off by
  default), and *I agree* / *Not now*. *Not now* exports nothing.
- Stored per reviewer: consented at, the consent text's version, and the
  name tick. Both can be changed in Settings; a changed text version asks
  again before the next export.
- *My call:* withdrawing consent in Settings stops further exports; the
  text says that files already sent cannot be recalled by the app.
- **The text** (no ethics application, maintainer, 2026-12-04): a plain
  draft, version 1, kept as a constant beside its version number in the
  app's settings module, for the maintainer to edit before the first real
  export. Draft:

  > Your appraisals, and the machine's runs paired with them, are written
  > to a file you choose and send yourself. They are used to compare human
  > and machine judgements of trial quality, and to improve the method.
  > The file names you by a random ID, not your name, unless you tick
  > below. It holds no paper text, only identifiers, your answers and
  > short quotes. You can stop exporting at any time; files already sent
  > cannot be recalled by this app.

## 6. The appraisal file (bmlib)

One JSON document per export, UTF-8. *My call* on the container: plain
JSON (no zip), since a file holds no full text and stays small, and the
senior reviewer app reads it with the standard library. Its shape, in
outline (the builder fixes the field names):

- `format`: `"bmlib.rob_appraisals"`, `format_version`: 1.
- `export`: its UUID, `kind` (`incremental` or `full`), `exported_at`, and
  the producer (app name and version, bmlib version).
- `reviewer`: the pseudonymous ID, the display name only with the tick,
  the expertise now, and consent (version, at).
- `appraisals`: each with a **UUID** made when the appraisal starts (never
  the row id), the paper's identifiers (PMID, DOI, PMC ID, as validated
  today) and title, the canonical text's converter version and SHA-256,
  started / confirmed / revealed / saved / set aside times, blind,
  expertise at start, the confirmed design and outcomes (each linked to
  the machine's proposal it came from, if any, with its result), the
  UUIDs of **every** run paired with it (APP §4's re-pairing keeps earlier
  ones) with the one compare used marked, and every version: number, kind
  (*first record* or *after reveal*), algorithm and ladder versions,
  times, and per domain
  and outcome: each answer, its marked sentence (text and code-point span
  into the canonical text, EW §8), the sources tick, the derived verdict,
  the override and the note; per outcome the escalation answer, overall
  verdicts and the ladder.
- `machine_runs`: each with a UUID, the paper as above, model, prompt and
  algorithm versions, status (complete, stopped, failed, waiting, too
  long; *not assessed is its own state*, EW §2; as built in 4a, stopped,
  failed and waiting are read from each step's state, and the manual
  holds), whether the text was
  condensed, the design and outcome proposals with their quotes, each
  domain's answers with quotes (text and span) and reasoning, the D5
  facts, the verdicts, the ladder and the number, and, for a run paired
  with an appraisal, its UUID.

**Rules of the format:**

- **No full text**, no path, no URL beyond the identifiers (EW §8).
- **Spans are code points** into the canonical text, as everywhere in the
  family; the text beside each span lets a reader relocate it with
  `find_passage` when its own canonical text differs (the converter
  version and SHA-256 say when).
- **Strict reading of the shape.** The reader validates every field:
  types, the enums every RoB 2 version shares (answers `Y`/`PY`/`PN`/`N`/
  `NI`, verdicts, domains), a question ID's form, identifier formats
  (bmlib's validators), UUIDs, timestamps, that a version's answers are
  its own outcome's, a size cap, and unknown fields refused. A refusal
  names the field and why. A newer `format_version` than the reader knows
  is refused with a message to update bmlib. Any change to the shape bumps
  `format_version`; the reader keeps every earlier version.
- **Rules are data, not shape** (*my call*, from the builder check).
  Each record names its own RoB 2 algorithm and ladder versions, and they
  change with bmlib releases while the format does not. The reader checks
  a record against RoB 2's rules (which questions exist, which answers a
  question allows, `allowed_answers`) only when it knows that record's
  rule version; a record under rules it does not know (earlier, or newer
  than the reader) is read whole and marked *rules not checked*, never
  refused. So the senior reviewer app is never locked out of a file by a
  reviewer's newer app, and bmlib keeps no store of past rule versions.
  The ladder is carried as data and never rebuilt by the reader (unlike
  `EvidenceWeight::from_json`, which refuses a ladder version not its
  own).
- **A later file replaces an earlier one's copy.** An appraisal or run is
  the same record in every file that carries it (same UUID); the one in
  the latest `exported_at` wins. The format documents this, so an
  incremental export after a revision updates, never duplicates.
- **Writing** (Rust, for StudyAnalyzer) and **reading** (both languages)
  are pure functions over the types; the contract fixtures hold valid
  files (one reviewer, two appraisals with an after-reveal version, a set
  aside one, paired and unpaired runs, a stopped run) and refused ones
  (each rule above), and both languages must agree on every one.
- **Documented** in bmlib's manual, the way the senior reviewer app will
  read it.

## 7. Export (StudyAnalyzer)

- In Settings → *Reviewers*, for the current reviewer: **Export my
  appraisals** (incremental) and **Export all** (full). After consent
  (§5), the save dialog asks where; *my call:* the suggested name is
  `studyanalyzer-appraisals-YYYY-MM-DD.json`, never the reviewer's name.
  Rust writes the file to the place the dialog granted; the webview never
  holds the path (as the file grants of phase 2d).
- **What a reviewer's export holds:**
  - every appraisal of theirs that has been confirmed (steps 1 and 2
    give labels worth having even before a save), with its state; a
    draft's answers are included and marked as a draft;
  - every paired run of each **revealed** appraisal (re-pairing keeps
    the earlier ones; the appraisal names the one compare used). A paired
    run of an unrevealed appraisal is left out, so a reviewer cannot read
    the machine's answers in their own file before the reveal. An
    incremental file may name a run sent in an earlier file without
    carrying it again;
  - every unpaired run shown to them.
- **Incremental** (EW §8): the app records, per export, each record's
  UUID and a digest of its exported form. The next incremental export
  holds the records whose digest changed or that are new. *Full* holds
  everything above. Either way the export is recorded only after the file
  is written and closed; a failed write records nothing and says why.
- Nothing to export since the last one: *Nothing new since your last
  export (date)*, and no dialog.
- Every export writes `format_version` 1 through bmlib's writer; the app
  does not build the JSON itself.

## 8. Approaches

How to build it (decided: A, maintainer, 2026-12-04):

- **A. The file format in bmlib first, then StudyAnalyzer in two PRs.**
  bmlib's PR (format, Rust and Python, fixtures, manual); then reviewers,
  consent and per-reviewer blinding; then export on the re-pinned bmlib.
  The format settles before the app depends on it, and the senior
  reviewer app has a tested Python reader from the start.
- **B. Reviewers first, the format later.** Reviewers are independent of
  the file and could be hand-checked sooner, but nothing leaves the
  device until the end, and blinding per reviewer is easier to judge once
  it is clear what leaves. Not chosen.
- **C. Export a slice of the database** (one reviewer's rows as a SQLite
  file). Least code, but the senior reviewer app would read StudyAnalyzer's
  internal tables, and every migration would break older files: the
  opposite of EW §8's stable format. Rejected.

## 9. Where the code goes

1. **bmlib** (its own branch and PR, a worktree; Rust and Python on par):
   the file's types, writer, reader and validation, its contract fixtures,
   the manual's page. Nothing app-specific: no SQLite, no reviewer store.
2. **StudyAnalyzer, reviewers:** a migration (reviewers, the reviewer and
   expertise on appraisals, shown marks, the open-appraisal index per
   reviewer, consent); a reviewer store; `first_shown_at`'s writers moved
   to marks; the tab's entry rules, run picker and `evidence_view` read
   per reviewer; the header, the *Who is appraising?* prompt, Settings'
   *Reviewers*; commands and the IPC contract fixture; tests (the store's
   shape tests, the blind guard per reviewer in vitest, the migration of
   today's rows).
3. **StudyAnalyzer, export:** the re-pin; a UUID on appraisals and runs
   (backfilled by the migration); the export record; mapping stored rows
   to bmlib's types; consent; the save dialog and the write; tests (a
   stored appraisal and run round-trip through the exported file and
   bmlib's reader).
4. **Docs:** HANDOVER, ROADMAP, `docs/DECISIONS.md`, and a line in TAB §1,
   EW §11 and APP §2 pointing here.

Each has its own plan in `docs/superpowers/plans/`.

## 10. Left to the builder

- Field, table, column, command and component names; the file's exact
  field names within §6's outline.
- How a stored run maps onto the file (phase 2's step rows or bmlib's
  `EvidenceWeight` JSON form), as long as nothing stored is dropped and the
  status says what is missing.
- The file's size cap and the digest used for incremental export.
- What the canonical text's SHA-256 is computed over (it is not stored
  today); one definition, in the format's documentation.
- Where the UUIDs of existing appraisals and runs come from in the
  migration (made then, once).
- The exact wording of the prompts and notices, the expertise labels, and
  the consent text's final draft (the maintainer edits it).
- Whether `first_shown_at` stays as a column or becomes a read of the
  earliest mark.
