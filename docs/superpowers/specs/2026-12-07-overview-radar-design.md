# The Overview tab (a radar of every assessment): design

_2026-12-07. Status: approved by the maintainer 2026-12-07. Builds on the
[main design](2026-10-21-studyanalyzer-design.md) (its rules, bmlib first, one
canonical text, persist everything, sandbox, all apply), the
[Evidence weight method](2026-11-09-evidence-weight-design.md) (EW), the
[Evidence weight tab](2026-11-24-evidence-weight-tab-design.md), the
[reader's appraisal](2026-11-26-evidence-appraisal-design.md) and
[reviewers](2026-12-04-evidence-reviewers-export-design.md), and the
[PRISMA 2020 tab](2026-11-18-prisma2020-tab-design.md)._

## 1. Intent

A reviewer opening a paper should see, at a glance, a bird's-eye view of
every assessment made of it that bears on its weight or quality, in the
spirit of bmlibrarian's paper-weight radar
(`bmlibrarian/lab/paper_weight_lab/radar_chart.py`).

The maintainer's main use (2026-12-07) is **judging models**: run several
models on the same paper, look at their shapes against the reviewer's own
appraisal, and weed out the models that are plainly unsuitable or would
need considerable prompt work, without reading every run in detail. So the
view overlays runs, one shape per model, over the reviewer's appraisal as a
reference.

## 2. Goals, non-goals, anti-goals

**Goals**

- An **Overview** tab (*my call* on the name) that draws a radar from
  stored runs: one radar per primary outcome for a trial, one for a
  review.
- Overlay: the latest run of each model is a coloured shape with a legend
  by model; the current reviewer's own appraisal, when there is one, is a
  bold reference outline.
- Axes are added as their sources land (decided: option 3, 2026-12-07):
  first the Evidence weight axes and PRISMA's, then retraction status, then
  transparency (§7).
- Blinding is the reviewer's choice: a per-reviewer setting (§5).
- A click on an axis (or its row in the table, §4.5) opens the tab holding
  the run's quotes for it.

**Non-goals**

- The Overview runs nothing. No model call starts from it (a *Run what's
  missing* button was dropped: it spends calls behind the reader's back and
  would decide blinding for them).
- No new score. Every axis shows a judgement some tab already makes, on
  that judgement's own scale.
- A study-assessment tab (bmlibrarian's `study_assessment_agent`): the
  Evidence weight tab covers design, risk of bias and the ladder.
- Matching outcomes by hand (§4.3).

**Anti-goals** (failures even if it works)

- **A gap drawn as a zero.** An axis nothing assessed is a visible gap,
  never a point at the centre (EW's "a failure that looks like a score").
- **A category dressed as a number.** Low / some concerns / high stay
  three positions, not 0–10.
- **Two outcomes averaged into one shape**, or a model's shape forced onto
  an outcome it did not choose.
- **Blinding broken silently**: whatever this tab shows of a run is
  recorded as shown, exactly as the Evidence tab records it.

## 3. Approaches

- **A. A read-only Overview tab** over the stored runs (*chosen*). A core
  module builds one view per paper and reviewer; the tab draws it.
- **B. A radar inside the Evidence weight tab.** Cheaper, but it can only
  show that tab's axes, and the maintainer wants all of them.
- **C. A, plus *Run what's missing*.** Dropped (see non-goals).

## 4. The view

### 4.1 Which shapes

- **Model runs.** For each model, the paper's newest Evidence weight run
  and newest PRISMA run on the paper's **current canonical text** (*my
  call*: runs on an earlier text are compared in their own tabs' history).
  An incomplete run draws the axes it finished; the rest are gaps. A run
  on earlier rules (its `algorithm_version` or `ladder_version` is not
  the current one) is drawn and its legend entry says *earlier rules*.
  A run paired with **another** reviewer's appraisal is never drawn (it
  never shows for them, reviewers design §4.3).
- **The reference.** The current reviewer's own appraisal of the paper,
  once saved (*Save and compare* done), in its **latest revision**
  (decided 2026-12-07: the considered answer, corrections included, is the
  better standard for judging models than the first blind record; this is
  independent of which version compare shows by default). Never another
  reviewer's. PRISMA has no human appraisal, so a
  review's radar has no reference outline.
- **Colours.** One stable colour per model across papers (*builder*: a
  palette validated with the `dataviz` skill against style A, light and
  dark); the reference is the text colour, drawn bold with no fill.

### 4.2 Axes, and their scales

Outward is stronger (lower risk, higher certainty, fuller reporting). Each
axis has its own fixed category positions: category *i* of *n*, from
worst, sits at radius (*i*+1)/*n* (*my call*), so the worst category is
still off the centre and the centre means nothing. Not assessed draws no
point; the polygon breaks there, with a dashed span across the gap.

**A trial (per primary outcome)**, from the Evidence weight run:

| Axis | Categories (worst → best) | Source |
|---|---|---|
| D1 … D5 | high, some concerns, low | `evidence_domains.judgement` for the outcome (D1 has no outcome) |
| Risk of bias | high, some concerns, low | `evidence_outcome_results.overall` |
| Precision | −2, −1, 0 levels | levels the ladder lost to `crosses_no_effect`, `small_trial` and `no_interval` (`evidence_ladder_steps`); `sample_size_unknown` costs nothing |
| Certainty | very low, low, moderate, high | `evidence_outcome_results.ladder_level` |

The appraisal gives the same axes from its domains and overalls (an
override wins over the derived value, as compare reads it).

**Which radars a paper gets** (*my call*): the trial radars when any drawn
Evidence weight run (or the reference) has assessed outcomes, and the
review radar when any PRISMA run exists; a paper with both gets both. A
model whose run judged the design not covered (*no method for this design
yet*) or found no primary outcome draws no shape and is listed with the
mismatch notes (§4.3): *‹model›: ‹its design›, no method for this design
yet*. When no run has assessed outcomes, one radar of gaps carries that
reason in words.

**A review**, from the PRISMA run: one axis per checklist section
(`ChecklistSection`, in the checklist's order), valued as the share of the
section's applicable items reported: `reported` 1, `partly_reported` ½,
`not_reported` 0; `not_applicable` and `reported_elsewhere` (not checked)
leave the denominator (*my call*). A section with no applicable item is a
gap, and so is one with an item the run never answered (a failed part, a
run still going): a share of the answered items alone could look stronger
than the section is (*my call*). The value is shown as a percentage, on four rings (25 % steps).

**Paper-level axes**, on every radar of the paper (later steps, §7):
retraction status, transparency.

### 4.3 Matching outcomes across runs (decided: by name and timepoint)

The reference's outcomes give the radars: the reviewer's appraisal when
there is one, otherwise the newest Evidence weight run. Another run's
outcome is the same outcome when its **name and timepoint, normalised,
are equal** (normalised: Unicode NFKC, lower case, the symbols
`< > ≤ ≥ = + − ± %` kept as words of their own, every other
character that is no letter, digit or combining mark a space, whitespace
collapsed; two absent timepoints are equal; since 2026-12-30 this is
bmlib's `outcome_key`). That is strict on purpose (*my call*): a near miss
shows as a mismatch, never as a silent wrong pairing; loosen it only when
use shows the need.

A run whose outcomes do not all match is marked under the radar: *‹model›
chose other primary outcomes: ‹names›*. Its unmatched outcomes are listed,
not drawn; a run matching none of the reference's outcomes has no shape on
any outcome's radar. For judging models this mismatch is a finding in
itself.

### 4.4 Blinded axes

Blinding stays **per paper**, as the Evidence tab has it (DECISIONS,
*Servable and listed*): once any verdict of the paper has been shown to the
reviewer, they are never blind on it again, so the Overview draws every
run it may draw (§4.1) and opening it records each drawn run as shown.

Before that, with blinding on (§5), the paper's Evidence weight runs are
**hidden**: the view sends each one's model name and that it exists,
nothing else, not its design or outcomes either (as `unshown_run` does
today). So the radars come from the newest run the reviewer may see, and a
hidden run gets no mismatch note (*my call*). The legend reads *hidden
while you appraise* with the Evidence tab's *Show the machine's verdict*,
which records the showing for every run of the paper. The existing rule
holds: a run served before the reviewer's blind appraisal is saved makes
that appraisal not blind.

**An open blind appraisal always withholds** (*my call*): while the
reviewer has an appraisal open and not yet revealed, the Overview draws no
Evidence weight run whatever the setting says, as the Evidence tab already
shows none then. Turning the setting off never quietly un-blinds an
appraisal in progress; *Save and compare* (or setting the appraisal aside)
lifts it.

### 4.5 Beside the radar

A table under each radar gives the same values in words (one row per
axis, one column per shape), for exact reading and screen readers. A click
on an axis label or a row opens the owning tab (Evidence or PRISMA) on that
model's run. At phone width the radar fills the width and the table
follows it; the tab needs no *Paper* switch, as it cites nothing itself.

## 5. Blinding as the reviewer's setting

A per-reviewer setting, **Blind me to the machine's verdicts**, on by
default (today's behaviour), in Settings → *Reviewers* and changeable from
the Evidence tab's choice. Off: the Evidence and Overview tabs show every
run at once, with no choice offered. Either way every showing is recorded
in `evidence_shown_marks` as now, so an appraisal started later is honestly
marked not blind: the setting changes what is offered, never what is
recorded.

## 6. Shape of the code

- **Core** (`studyanalyzer-core`): `overview.rs`, a pure builder from
  stored rows to an `OverviewView` (radars, axes with `Assessed { category,
  position }` / `NotAssessed { reason }` / `Hidden`, shapes, mismatch notes),
  reading through the existing stores; the outcome matcher as a pure
  function; the reviewer setting as a column on `reviewers` (a migration).
- **Tauri**: one command, `overview` (the core's `overview_view`),
  checking its reviewer as the other reviewer commands do; the setting's
  command beside the reviewer commands.
- **Frontend**: `OverviewTab.svelte` and `Radar.svelte` (plain SVG, no
  chart library), with the pure geometry in `src/lib/overview.ts` and
  vitest tests.

## 7. Steps, each its own PR and plan

1. **The Overview tab** with the Evidence weight and PRISMA axes, the
   overlay, matching and the blinding setting (this design, §4–§6).
2. **Retraction status** as a paper-level axis (retracted, concern,
   unchecked, clear), on bmlib's `retraction_status`, which takes the
   Retraction Watch export, Crossref and PubMed's label. Without the
   export (a 65 MB CC0 CSV that takes minutes to fetch) a paper can never
   be *clear*, only *unchecked*. **Decided** (2026-12-07): StudyAnalyzer
   fetches the export, and the retraction check waits for that download to
   finish and says so (*Waiting for the Retraction Watch database to
   download…*), rather than judging without it. Where the export lives
   (the shared paper library is the candidate, so every app keeps one
   copy) and how often it is refreshed are that step's plan.
3. **Transparency**: first a bmlib item, porting bmlibrarian's
   `transparency_agent` (funding, conflicts of interest, data
   availability, author contributions, trial registration) to bmlib, Rust
   and Python on par with shared fixtures, on `condense_text` so nothing is
   truncated (bmlibrarian cuts at 12,000 characters, which would miss the
   end-matter where these statements sit); then a Transparency tab on the
   run-tab pattern, citing the paper's own spans; then its axis.

## 8. Left to the builder

The palette (§4.1); the radar's exact geometry, label placement and
legend; how the tab lays out several outcomes' radars (side by side or
one at a time); the setting's wording; the tab's position among the tabs;
whether `overview_view` is one query or several.
