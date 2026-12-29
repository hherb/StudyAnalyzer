# Agreement between raters: design

_2026-12-28. Status: approved by the maintainer 2026-12-29. Step 5 of the
Evidence weight tab (EW §11, item 4, *the agreement view*). It builds EW §7
of [the evidence-weight design](2026-11-09-evidence-weight-design.md) (cited
as EW) on [the reader's appraisal](2026-11-26-evidence-appraisal-design.md)
(APP), [reviewers and the appraisal file](2026-12-04-evidence-reviewers-export-design.md)
(REV) and [the Overview](2026-12-07-overview-radar-design.md) (OV). It
amends REV §2 and §4.3 and EW §2 (§10 here). The main design's rules (bmlib
first, one canonical text, persist everything, sandbox) all apply._

## 1. Intent

A senior reviewer wants to see how far raters of the same trials reach the
same answers: **humans with humans, machines with machines, and machines
with humans** (maintainer, 2026-12-27). The purpose is to uncover
**systematic** problems in either kind of rater: a model that reads one
domain stricter than every human, a question two humans never agree on, a
reviewer who overrides the rules often. It does not score single papers;
compare (APP §6) and the Overview already do that for one paper.

No rater is gold (EW §7). So the view never says who is right, only where
two raters differ, how often and in which direction.

## 2. Goals, non-goals, anti-goals

**Goals**

- An agreement measure in bmlib, Rust and Python on par, over appraisal
  files (§5).
- Importing other reviewers' appraisal files into StudyAnalyzer (§6).
- An *Agreement* screen over the imported files and this install's own
  records (§7, §8), which marks what its reader has seen (§9).
- Everything the measure leaves out is listed with its reason (§4.7).

**Non-goals (first build)**

- **A senior reviewer role**, a login or a passphrase. Whoever holds the
  files is the senior reviewer (maintainer, 2026-12-27; §3).
- **Another reviewer's appraisal straight from this install's database.**
  Other people come in only through their exported file, even on a shared
  device (maintainer, 2026-12-27).
- **Kappa or any other chance-corrected figure** (*my call*). The counts
  table of §4.5 shows where and in which direction raters differ, and it is
  what such a figure would be computed from. Add one when the number of
  papers makes it meaningful.
- Agreement on the **design label, the choice of outcomes and the ladder**.
  The reader confirms the machine's proposed design and outcomes, so those
  are anchored, not blind. Unmatched outcomes are counted (§4.7).
- Agreement on appraisals that are **not blind**, on after-reveal revisions
  and on set-aside appraisals (EW §5.2, APP §3; they are counted as left
  out).
- PRISMA and Transparency runs. The appraisal file holds RoB 2 alone.
- Writing the report to a file. bmlib's Python function gives the same
  figures from the same files.
- Joining one person's two reviewer IDs (REV §2, accepted).
- Phones (no import or export there yet).

**Anti-goals**

- **A blind record that is not blind.** This install contributes only
  what the current reviewer's own export would hold (§7), and opening the
  screen over imported files marks their papers for that reviewer (§9).
- **Comparing someone who has not consented.** A reviewer is compared only
  through a file they exported, which consent precedes (REV §5).
- **A figure that hides what it rests on.** Every percentage stands beside
  its counts, and nothing is dropped silently.
- **An imported record leaking into another tab.** The Evidence tab,
  compare, the run picker, the Overview and the export never read an
  imported file.

## 3. Approaches

Who may compare (decided: A, maintainer, 2026-12-27):

- **A. Other people only by file.** No role and no password; consent is
  always in place; REV §4.3 changes by one sentence. A teaching-room
  reviewer must export before being compared.
- **B. A senior role behind a passphrase**, reading the device's reviewers
  directly. An exception to REV §2's *no passwords*, and no answer for
  reviewers who never consented. Not chosen.
- **C. A senior tick on trust.** Switching the current reviewer is free, so
  any student could open it under the senior's name. Rejected.

How it is built (decided: 1, maintainer, 2026-12-28):

- **1. The appraisal file as the one shape.** Imported files are kept as
  received. This install's side is turned into the same records by the
  export's mapping. One pure bmlib function takes appraisal files and
  returns the report, computed each time the screen opens.
- **2. Import into the app's tables**, agreement queried from them. A
  migration, a second writer into tables the blinding rules guard, and
  imported rows to keep out of every other tab and of every export. Not
  chosen.
- **3. All of it in the separate Python app** (REV §1). Not wanted: the
  view belongs in StudyAnalyzer.

## 4. What is compared

All of §4 is bmlib's (§5). *My call* throughout, unless marked.

### 4.1 Raters

- **A human rater** is a reviewer, by the file's pseudonymous
  `reviewer.uuid`. An imported reviewer is labelled by the display name
  when the file carries it, otherwise *Reviewer* and the ID's first eight
  characters (there is no other handle). This install's reviewer is
  labelled by their local name; their ID still never reaches the webview
  (DECISIONS, *Evidence weight reviewers*).
- **A machine rater** is a model under one RoB 2 prompt version (`model`
  and `versions.rob2_prompt`), so a prompt change shows as a new rater.
  Machines are a rater class of their own (maintainer, 2026-12-28).

### 4.2 Records

- **A human's record** of a paper is the first record (frozen) of an
  appraisal that is blind and not set aside. A reviewer with two such
  appraisals of one paper counts the earliest; the other is left out.
- **A machine's record** is a run. Each domain step that has a result
  counts; a step that failed or never ran is *not assessed* and enters no
  comparison (EW §2).
- **One record, many files.** A record is the same record in every file
  that carries its UUID; the latest `exported_at` wins (REV §6). This
  install's own records (§7) count as the latest.
- **Rules.** Records are compared within one RoB 2 algorithm version,
  each by its own (a human's by its first record's, whatever its later
  revisions carry). Under the version this bmlib knows, all three levels
  of §4.5 are tallied. Under any other, only the verdict levels are, from
  the verdicts as stored: bmlib keeps no past rules (REV §6), so it cannot
  tell which answers applied. **Accepted cost:** once the algorithm
  version changes, question-level agreement on earlier records is no
  longer shown; their verdict-level agreement stays.

### 4.3 The same paper

Two records are of the same paper when they share a PMID, DOI, PMC ID or
preprint ID. A paper with no identifier is matched by its text's SHA-256.
Records of one paper on different canonical texts (a PDF here, JATS there)
are compared, and the tally counts how many such comparisons it holds.

### 4.4 The same outcome

D1 is judged per paper; D2 to D5 and the overall verdict per outcome. Two
outcomes are the same when name and timepoint, normalised, are equal: OV
§4.3's rule, moved into bmlib. A human's outcomes are the appraisal's. An
unpaired run's are its own; a paired run's are its appraisal's, so a paired
run whose appraisal is in no file is left out.

Which records meet:

- **Two different raters**, on one paper and outcome: the human's one
  record; for a machine, its **newest run** on that paper, under the same
  rules, that names the outcome (as OV §4.1 takes the newest). What that
  run did not assess is a gap, not filled from an older run.
- **One machine rater with itself** (repeatability): every pair of its runs
  on one paper.

### 4.5 Levels and the tally

Three levels: each **signalling question** (`Y`, `PY`, `PN`, `N`, `NI`),
each **domain verdict** and the **overall verdict** (Low, Some concerns,
High). A human's verdict is the override when there is one, otherwise the
derived verdict. A human's first record keeps answers to questions that
their other answers made not applicable (stored as picked, not counted;
DECISIONS, *Evidence weight appraisal*), and the file carries them. So
bmlib applies `applicable_questions` to each human record first, and such
an answer is no value. A machine's are already set apart (`ignored`).

For a pair of raters and one item of a level, the result is a **tally**: a
table of counts, rater A's value by rater B's value, with the number of
papers and of comparisons, and how often only one of the two gave a value
(a question that one rater's earlier answers made not applicable). Every
figure shown is read off the tally:

- **agreement**: the same value; for questions also the collapsed form
  (`Y` with `PY`, `PN` with `N`);
- **direction**: for verdicts, who gave the higher risk. For questions,
  who answered towards risk while the other answered away from it, by a new
  table in bmlib of which answer to each question points to risk (taken
  from the RoB 2 guidance; a question it gives no direction for has none).
  `NI` against an answer is counted on its own.

Tallies add up, so any group (one model against all humans, all human
pairs) is the sum of its pairs. Direction is not shown for a group pooled
within one class, where A and B are arbitrary.

### 4.6 Conformance

Per human rater, over the records used: how many domain and overall
verdicts carry an override that differs from the derived verdict (EW
§5.5), out of how many. A machine's verdicts conform by construction (APP
§7) and are not listed.

### 4.7 What is left out

The report lists, with counts and each record's UUID: appraisals not
blind, set aside, or without a frozen first record; a second blind
appraisal of one paper by one reviewer; paired runs whose appraisal is
missing; papers whose two raters have records only under different
rules; question-level comparisons under rules this bmlib does not know;
outcomes that match no outcome of the other rater; and papers grouped by
one identifier whose other identifiers disagree.

## 5. bmlib: `quality::agreement`

A module of pure functions, Rust and Python on par, with no database, no
network and no model. They take **record sets**, not files: a rater's ID
and label, a time, appraisals and runs. An appraisal file gives one; so
does this install (§7), which has no consent to state and needs none.

- merging record sets into one set of records (§4.2);
- the report: raters, a tally for every pair of raters with a common
  paper and every item of §4.5, conformance, and what was left out;
- pooling tallies; reading agreement and direction off a tally;
- the outcome key (§4.4) and the risk-direction table (§4.5), the latter
  beside the algorithm and under its version.

A shared contract fixture holds appraisal files and the report both
languages must give for them, case by case of §4 (each kind of pair, a
repeat, a prompt change, each reason of §4.7). The manual gets a page.

## 6. Import (StudyAnalyzer)

- **Where:** Settings → *Reviewers* → *Imported appraisals*: the list and
  *Import appraisal files…* (several at once).
- **How:** the file dialog grants the files; Rust reads them (the webview
  never holds a path). A file over bmlib's size cap is refused before it
  is read whole. bmlib's reader validates the rest; a refusal shows the
  reader's own `<path>: <reason>`, and nothing of that file is kept.
- **Kept as received:** one row per file with its SHA-256, the whole text,
  the reviewer's ID, name (if carried) and expertise, `exported_at`, the
  counts of appraisals and runs, how many records are *rules not checked*,
  and when it was imported. The same bytes again: *already imported
  (date)*. A later file from the same reviewer is added beside the
  earlier one; §4.2 merges them on read.
- **Never removed automatically.** *Remove* on a row, by hand and after a
  confirmation, deletes this copy; the original stays with its reviewer.
- **Said at import** (*my call*): imported appraisals are visible to
  everyone who uses this install. Imports belong to the install, not to a
  reviewer.
- A file exported from this same install is accepted like any other.

## 7. This install's side

For the current reviewer, the app builds in memory the records *Export
all* would write: the same selection (REV §7: their confirmed appraisals,
the paired runs of their revealed ones, the unpaired runs shown to them)
and the same mapping, as a record set (§5) under their local name. It
needs no consent (nobody else sees it), records no export and is never
written. It joins the imported files' record sets as one more.

- The screen needs a current reviewer, since §9's mark is theirs: it asks
  *Who is appraising?* as the Evidence tab does (REV §3).
- If this install's records cannot be built (a stored record the file
  cannot hold), the screen says so, names the record, and shows the report
  from the imports alone.
- **Accepted cost:** a machine run of this install that the current
  reviewer was never shown is not in the report.

## 8. The screen

*Agreement* opens from the Papers screen and is a screen of its own, since
it spans papers. A sketch (the layout is the builder's):

```
Agreement              7 files · 4 reviewers · 3 models · 31 papers

Compare  (•) machines with humans  ( ) machines with machines
         ( ) humans with humans              Raters [all ▾]

model-x · prompt 4 – humans   papers compared  agree  A stricter  B stricter
  Overall verdict               14      22      59 %      7           2
  D1 Randomisation              14      14      86 %      1           1
  D2 Deviations                 14      22      55 %      8           2
    2.1 …                       14      22      91 %      1           1
    2.6 …                       14      20      57 %      5           1   ▸
  …

Rules followed   Reviewer 1a2b3c4d: 3 of 70 verdicts depart
Left out         2 appraisals not blind · 1 set aside · 3 outcomes unmatched
```

- The class pair picks the groups; *Raters* narrows to one rater or one
  pair. A row opens (▸) to its counts table, value by value.
- *Left out* opens to §4.7's list, with each paper's identifiers and
  title: the mark of §9 is made before anything is shown.
- Every percentage has its counts beside it. An empty group says what is
  missing (*no paper appraised by two reviewers yet*).
- The report is computed when the screen opens, from the stored files; it
  is never stored (as conformance, APP §7).

## 9. Blinding

- **This install** contributes what the current reviewer's export would
  hold, so the screen shows them nothing of this install they could not
  already see. An open blind appraisal's paired run is not in it.
- **Imported files** are other people's answers and the machine runs they
  met. A tally over one or two papers is those answers, so counts alone
  protect nobody. Hence the mark.
- **The mark at opening** (decided, maintainer, 2026-12-28). When imported
  files cover papers not yet marked for the current reviewer, the screen
  first says how many, and that any of them the reviewer appraises
  afterwards will not count as blind; *Open* or *Back*. Opening records
  each of those papers as **seen in agreement** for that reviewer, with
  the time, before the report is served. A paper is every paper an
  imported file holds a record of, kept by its identifiers and its text's
  SHA-256.
- **Its effect.** An appraisal that reviewer starts afterwards of a paper
  matching a mark (§4.3's rule) is stored as not blind, and the Evidence
  tab says so where it offers *Appraise it yourself first*. The tab's
  other entry rules are unchanged. A mark is never removed, not even when
  its file is.
- **An open blind appraisal withholds the screen** (*my call*, as OV
  §4.4): while the current reviewer has a blind appraisal that is not yet
  revealed, of a paper the imports cover, the screen does not open and
  names the paper to finish or set aside first. No stored appraisal is
  ever turned from blind to not blind.
- With no imported file there is no notice and no mark.
- REV §4.3's other rules stand: nothing imported reaches the Evidence
  tab, compare, the run picker or the Overview.

## 10. Amendments to earlier designs

- **REV §4.3, first bullet** becomes: another reviewer's appraisal is
  never shown in the Evidence tab, compare or the Overview. It is shown in
  the Agreement screen only, and only from a file that reviewer exported.
- **REV §2:** *Import into StudyAnalyzer* and *the agreement measures and
  any view of them* leave the non-goals. The senior reviewer app is no
  longer needed for agreement; bmlib's Python function serves anyone who
  wants the figures outside the app.
- **EW §2:** *an agreement view inside the app* leaves the non-goals.

Each of the three gets a line pointing here.

## 11. Steps, each its own PR and plan

1. **bmlib:** `quality::agreement`, the outcome key, the risk-direction
   table, the fixture and the manual page (§5).
2. **StudyAnalyzer, import:** the re-pin (the Overview then uses bmlib's
   outcome key), the migration and store for imported files, Settings'
   *Imported appraisals*, and this install's record set (§6, §7).
3. **StudyAnalyzer, the screen** (§8) with the mark at opening and the
   blind-at-start check that reads it (§9). Steps 2 and 3 may be one PR.
4. **Case lists:** the papers behind a count, each with both raters'
   values. Later, if wanted; the mark already covers it.

## 12. Left to the builder

- Names of modules, types, tables, columns, commands and components; the
  report's exact shape, as long as tallies add up and nothing in §4.7 is
  dropped.
- Whether an imported file's text sits in SQLite or as a file in app
  storage with its row.
- The screen's layout, wording and colours (style A; the `dataviz` skill
  for anything drawn), and how the counts table is shown.
- The risk-direction table's entries, read from the RoB 2 guidance (the
  maintainer checks it by hand, an owed check).
- How identifiers are normalised for §4.3 (bmlib's validators) and how a
  conflict among them is grouped.
- Ties (two copies of a record with one `exported_at`, two runs with one
  `created_at`), and two outcomes of one record with one key (one is used,
  the other listed as left out).
- The test strategy: bmlib's contract fixture; here the import store's
  shape tests, a round trip (a stored appraisal, exported, imported,
  compared with itself: full agreement), vitest for the screen's reading
  of a tally, and the IPC contract fixture.
