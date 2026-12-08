# The Overview, step 2: retraction status (and the export in the library)

_2026-12-08. Status: approved by the maintainer 2026-12-08; built (plan
`2026-12-08-overview-2-retraction.md`). Step 2 of the
[Overview design](2026-12-07-overview-radar-design.md) §7. Builds on the
[main design](2026-10-21-studyanalyzer-design.md) (bmlib first, persist
everything, sandbox-ready), the
[shared paper library](2026-11-13-shared-paper-library-design.md) and bmlib's
`publications::retraction_status` (bmlib #504, Rust and Python on par)._

## 1. Intent

A reviewer judging a paper must know whether it was retracted or carries an
expression of concern. The Overview gets a **paper-level retraction axis**
on every radar, decided by bmlib's one rule from three sources: the
Retraction Watch export, Crossref's `updated-by` relations and PubMed's
*Retracted Publication* label.

The export (a CC0 CSV, about 65 MB, monthly) is **kept once in the shared
paper library**, so every bmlib-family app on the machine (StudyAnalyzer
now, MedicalFactChecker later) downloads it once.

## 2. Goals, non-goals, anti-goals

**Goals**

- The retraction axis on every radar of a paper (Overview §4.2,
  *paper-level axes*), with a row in the Overview's table saying what
  decided it and the export's *data as of* date.
- StudyAnalyzer downloads the export and keeps it current; while it
  downloads, the axis says *Waiting for the Retraction Watch database to
  download…* (decided 2026-12-07) rather than judging without it.
- The export lives in the paper library under bmlib's own rules, written
  in Rust and Python on par with a shared contract fixture.

**Non-goals**

- MedicalFactChecker reading the shared copy: lite keeps its own copies
  until its own PR (an issue in bmlibrarian_lite).
- A retraction banner on the paper or in other tabs. The Overview shows it;
  a banner is a later call.
- Showing or removing export copies in Settings' library list (the manual
  clear). Copies are removed by the rule in §4.3; a list comes later if use
  asks for it.
- Wi-Fi-only downloads: a desktop concern does not arise; phase 4 decides
  it for phones (lite downloads on unmetered networks only).

**Anti-goals**

- **A paper called clear when a source was not consulted.** bmlib's rule
  already refuses that (clear needs the export and Crossref's answer for
  the DOI); nothing here may work around it, e.g. by treating a missing
  export as empty.
- **Unchecked drawn as a value.** *Unchecked* is a gap (Overview's "a gap
  drawn as a zero"), with its reason in the table.
- **A shrunken or broken export silently replacing a good one.**
- **A paper deleted.** Only superseded export copies are ever removed
  automatically (§4.3); nothing under `papers/` is touched.

## 3. Approaches

What goes into the library (decided 2026-12-08: **A**):

- **A. The CSV exactly as downloaded** (*chosen*), written once, with
  per-installation records naming the copy each uses. Each app derives its
  own index (StudyAnalyzer: bmlib's `RetractionIndex` in memory; lite's
  desktop its SQLite; its phones their index file). Matches the library's
  rule that sources are kept as received and derived data stays in the app.
- **B. bmlib's prebuilt `RetractionIndex` file.** No rebuild, but a derived
  format in the shared folder: a format bump strands every copy, and lite's
  desktop does not use it.
- **C. Only the file, no records.** Then no app can tell which copies are
  still in use, so §4.3's removal is impossible.

Old copies (decided 2026-12-08: **option 2**): an app removes an older copy
once no installation's record lists it. The first automatic removal in the
library, allowed because the export is not a paper and can always be
downloaded again. Rejected: keeping every copy until a manual clear (about
800 MB a year) and one file replaced in place (breaks write-once; a synced
folder would make conflicted copies).

## 4. The export in the library (bmlib)

### 4.1 Layout

```
<library>/
  retraction-watch/
    export-2026-12-08-3f9a1c2e7b40.csv      the CSV as downloaded
    records/
      studyanalyzer-7c1e….json              this installation uses that copy
      medicalfactchecker-02ab….json
```

- **A copy** is named by its download date (UTC, `YYYY-MM-DD`) and the
  first 12 hex digits of its SHA-256, written once through bmlib's `atomic`
  module (temporary name, rename). Two apps saving the same bytes the same
  day write the same name; the second finds it, checks the digest and is
  done.
- **A record** (`records/<app>-<installation>.json`) uses the library's
  existing installation id and label, and names the copy this installation
  uses: file name, full SHA-256, size, download date and when it was
  written. No notice count: each app counts its own way (lite's SQLite,
  bmlib's index), so the shrink check counts here (§5.2).
  Each installation writes only its own record, as under `papers/`.
- **Copies are listed newest first**: by download date, a tie by file
  name. An app uses the newest copy that passes its own checks (§5.2), not
  simply the newest one (*my call*: a copy another app saved may fail them).

### 4.2 bmlib's functions (Rust and Python, one shared fixture)

On bmlib's `library` module, beside the paper functions, *names the
builder's*:

- the copies, newest first, each with its digest check (a copy whose bytes
  do not match its name's digest prefix is reported, never used);
- save a downloaded copy (atomic, write-once, digest checked);
- write this installation's record;
- remove copies no record lists (§4.3), returning what it removed and what
  it could not;
- the same layout rooted at any folder, so an app without a library uses it
  in its own storage (§5.4).

The contract fixture covers: the order by date and tie; a digest mismatch;
records listing several copies; removal leaving any listed copy; a record
that cannot be read (§4.3).

### 4.3 Removing a superseded copy

After an installation records its use of a new copy, it removes every
other copy that **no record lists**. Safeguards:

- A record that cannot be read (bad JSON, unknown format version) keeps
  **every** copy: the scan could not account for all users (the same rule
  as the paper clear's *other users unknown*).
- The copy just recorded is never removed, even if the scan misses the
  record (a synced folder not yet caught up).
- A failed removal is reported (logged, and in the status line) and tried
  again after the next refresh; it never fails the refresh.
- An installation that stops running keeps its copy listed for good; that
  costs one copy (about 65 MB) per such installation, accepted until a
  manual list exists (non-goal).

## 5. StudyAnalyzer

### 5.1 Download and refresh

- The export URL is lite's (`https://api.labs.crossref.org/data/retractionwatch`,
  a constant in `config`), fetched through bmlib's HTTP client with the
  contact email, retried with backoff (rule 7).
- **Stale** after 35 days (lite's `RETRACTION_WATCH_MAX_AGE_DAYS`). At
  launch, a missing or stale copy starts a background download; the app is
  usable meanwhile. A fresh copy another app saved in the library that
  passes §5.2 is used without a download.
- Single flight: one download at a time. The Overview does not block on
  it: it shows the waiting state (§5.5) and is updated in place by an event
  when the index is ready (*my call*).
- **No contact email set** (the start screen asks for one before any
  lookup): nothing is downloaded or asked; the axis says *Set a contact
  email in Settings to check retractions* (*my call*: bmlib's clients carry
  it as `mailto`, and the app never calls an API without it).
- **A library set but unreachable** (`Configured::Unreachable`): the app
  uses its own-storage copy if it has one, else downloads into its own
  storage, and the status line already says the library is unreachable
  (*my call*: "open now, move later"; the copy is re-downloadable, so it is
  not moved later, §5.4).
- A refused or failed download keeps the old copy, is reported in the
  status line, and is not tried again for a day (*my call*, as lite's
  `.refused`; the attempt time is a setting in the database).

### 5.2 Accepting a copy

A downloaded copy is built into a `RetractionIndex` **before** it is saved
to the library. It is refused, and the old copy kept, when:

- the build fails (bmlib's reasons: not UTF-8, no usable row, a renamed
  column);
- it holds fewer than 95% of the notices of the copy it replaces
  (lite's `RETRACTION_WATCH_MIN_KEEP_RATIO`), both counted by building
  here (`RetractionIndex::len`); the count of the copy in use is kept in
  the database with the copy's digest, so the old copy is not rebuilt;
- `unknown_natures` is not empty: saved and used, but reported (Retraction
  Watch's vocabulary moved; bmlib must learn it).

The index is built once per launch from the newest copy and held in memory
(about a second, *to be measured*); the CSV is not re-read per paper.

### 5.3 A paper's status

- **Crossref**, asked for the paper's DOI with bmlib's
  `crossref_retraction_requests` / `parse_crossref_retraction_response`,
  over bmlib's HTTP client with the contact email. The parsed answer is
  stored per paper with its time and asked again after 7 days (lite's
  `RETRACTION_CHECK_MAX_AGE_DAYS`). A failed request is stored as failed
  and named, never read as *no notices*, and is never fresh: the next
  Overview open asks again (*my call*). The raw response is stored and
  parsed again when read (bmlib's `CrossrefResult` is not read back from
  storage).
- **The label**: the record's publication types as `lookup_record`
  returns them (PubMed's and Europe PMC's, merged, as bmlib's rule expects),
  saved when the paper's record is looked up (a migration). A paper stored
  before the migration, with a PMID or DOI, is looked up once alongside its
  first Crossref check (*my call*: otherwise a paper flagged only by
  PubMed's label could never read retracted). A paper opened from a file
  or a paste has none, which is no evidence either way.
- **The verdict** is computed by `retraction_status` each time the Overview
  is built, from the current index, the stored Crossref answer and the
  stored types, so a new export updates every paper without asking
  Crossref again. Nothing about the verdict is kept only in memory: the
  inputs are stored, the export's date is shown.
- The Crossref check runs when the Overview opens on a paper whose answer
  is missing or older than 7 days (the Overview's "runs nothing" means no
  model call; a Crossref lookup is not one, *my call*). A paper with no
  DOI is unchecked (*no DOI*), as bmlib rules.

### 5.4 Without a library

The same layout lives in the app's own storage (`retraction-watch/` in the
app data folder). Once a library is set, the next refresh writes the new
copy there and the app removes its own copy. It is never moved (it is
re-downloadable, unlike a waiting paper source).

### 5.5 On the radar

- **While the export downloads** (or before the first index of this
  launch is built), the axis is a gap reading *Waiting for the Retraction
  Watch database to download…*: no verdict at all, not even one Crossref or
  the label could give (decided 2026-12-07: the check waits rather than
  judging without the export). Likewise *Checking Crossref…* while the
  paper's Crossref request runs.
- Categories, worst → best: **retracted, concern, clear**; *unchecked* is a
  gap. Positions per Overview §4.2 ((*i*+1)/*n*).
- Every shape on the radar (each model's and the reference) takes the
  paper's value on this axis: it is the paper's, not a run's.
- The table row reads the status, what decided it (the deciding notice's
  kind, date and source, from `RetractionVerdict.deciding`), and for
  unchecked each unanswered source in words (*no usable Retraction Watch
  copy: ‹why›*, *Crossref could not be reached: …*, *no DOI*, *Crossref
  does not know this DOI*), plus *Retraction Watch data as of ‹date›*.
- A click on the axis opens nothing (there is no tab behind it); the table
  row carries the detail.

## 6. Constraints

- bmlib first: every library-layout piece is bmlib's, Rust and Python in
  one PR with the shared fixture; StudyAnalyzer pins the merged rev.
- Errors are handled, logged and reported (rule 8): a failed download, a
  refused copy, a failed removal and a failed Crossref request each reach
  the user in words.
- Sandbox: the library folder is already granted (macOS bookmark); app
  storage is the app's own. No path from the network is followed: the copy
  name is made here.
- Never truncate (rule 6): the whole export is indexed.

## 7. Order of work

1. bmlib: the `retraction-watch/` layout and its functions (§4), Rust and
   Python, the fixture. One PR.
2. StudyAnalyzer on it: the re-pin, the download and refresh (§5.1–5.2,
   5.4), the stored Crossref answer and publication types (§5.3, a
   migration), the axis and its row (§5.5). One PR, its own plan.
3. An issue in bmlibrarian_lite: read and write the shared copy.

## 8. Left to the builder

Function and type names in bmlib; the record's JSON field names (the
fixture fixes them); where the in-memory index lives in `AppState`; the
migration's table shape for the Crossref answer and the publication types;
the status line's wording; whether the download streams to disk or buffers
(65 MB either way, rule 6 holds).
