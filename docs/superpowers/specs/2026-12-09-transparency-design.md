# Transparency: a bmlib agent, a tab and an Overview axis

_2026-12-09. Status: approved by the maintainer 2026-12-09. Step 3 of the
[Overview design](2026-12-07-overview-radar-design.md) (§7). Builds on the
[main design](2026-10-21-studyanalyzer-design.md) (bmlib first, one
canonical text, citations by `find_passage`, never truncate, persist
everything), the [PRISMA 2020 tab](2026-11-18-prisma2020-tab-design.md)
(the run-tab pattern and its judgement words) and
[run progress](2026-12-08-run-progress-design.md)._

## 1. Intent

A reviewer judging a paper's weight wants to know how openly it reports
the statements that let a reader spot undisclosed bias: who paid for it,
the authors' conflicts of interest, whether the data can be had, who did
what, and whether a trial was registered. bmlibrarian's
`transparency_agent` asks a model for these. The Overview's main use is
judging models (Overview §1), so the axis must show each model's own
reading of the paper, each claim checkable against a quote.

## 2. What exists, and what this adds

- **bmlib's `bmlib.transparency.TransparencyAnalyzer`** (Rust and Python;
  used by BioMedicalNews) asks Crossref, Europe
  PMC, PubMed, OpenAlex and ClinicalTrials.gov and scans Europe PMC's full
  text with patterns. It uses no model, quotes nothing, and has no author
  contributions. **It stays as it is**; this design does not touch it.
- **bmlibrarian's `transparency_agent`** asks one model call over the
  text, cut at 12,000 characters, and takes a 0–10 score and 0–1 quality
  numbers from the model.
- **This design** adds a new model-driven agent to bmlib (§4) that reads
  the whole paper and cites it, a Transparency tab here on the run-tab
  pattern (§5), and a `transparency` axis on the Overview (§6).

## 3. Goals, non-goals, anti-goals

**Goals**

- Five statements, each judged *reported*, *partly reported* or *not
  reported* from the paper's own text, with quotes located by
  `find_passage`: funding, conflicts of interest, data availability,
  author contributions, trial registration (*not applicable* allowed for
  registration only).
- The whole paper is read: a paper too long for the window is condensed
  by the full-text base (Rust `condense_once`, Python `condense_text`),
  never cut.
- The facts beside the judgements, each quoted: the funders named (with
  bmlib's existing industry-funder rule marking the commercial ones), the
  conflicts declared, the data availability level, the registry IDs.
- One paper-level `transparency` axis on every radar: **disclosure
  completeness**, the share of applicable statements reported (decided by
  the maintainer, 2026-12-09, option A).

**Non-goals**

- Replacing, wrapping or merging with `TransparencyAnalyzer` (decided,
  2026-12-09: a separate agent). Its database lookups as one more shape on
  the radar can come later.
- An *independence* axis (industry funding, declared ties). Industry ties
  are shown in the tab and the Overview's table, not scored (decided,
  2026-12-09).
- Checking a registry record against the paper (outcome switching), or
  fetching the registry entry at all.
- The reader's own appraisal of transparency: the reference outline has a
  gap on this axis.
- Porting bmlibrarian's batch processing, CSV/JSON export, statistics,
  database enrichment (retraction, ClinicalTrials.gov sponsor class) or
  its summary formatter.

**Anti-goals**

- **A score the model made up.** No 0–10 score, no 0–1 quality numbers,
  no `overall_confidence` from the model. The axis value is computed from
  the five judgements by a pure function.
- **A claim without its quote shown as found.** A *reported* or *partly
  reported* (or *not applicable*) claim with no located quote is shown as
  *not reported* and flagged as unbacked, as PRISMA does
  (`shown_judgement`).
- **A statement lost to condensation read as absent.** End-matter is
  exactly what a digest drops, so a condensed paper's *not reported*
  judgements are re-checked (§4.3) before they stand.
- **A gap drawn as a zero** (Overview anti-goal): a model with no
  transparency run has a gap on the axis, never a point at the centre.

## 4. bmlib: the transparency agent

Rust and Python on par in one PR, with shared contract fixtures, under
bmlib's session rules. Ported in substance (the five statements and the
prompt's definitions) from bmlibrarian's agent; its tests are an oracle
only where the behaviour is kept (registry ID patterns, funder parsing),
since the output shape changes.

### 4.1 Where it lives

`bmlib.quality.transparency_agent` and `transparency_models` (Python),
`quality::transparency_agent` and `transparency_models` (Rust), on the
shared full-text agent base (`_FullTextAgent` / `full_text_agent.rs`) that
the design, outcome, RoB 2 and PRISMA agents use: the stop, the window
check, condensing once, asking until the reply reads. Not inside
`bmlib.transparency`, which is the API analyzer; each module's doc says
which is which (*my call*).

### 4.2 The question and the reply

One call over the full text (or its digest). The reply gives, per
statement: the model's judgement, a short explanation and verbatim quotes.
Beside them: funders named, conflicts declared (per author where the paper
gives them), the data availability level (`open`, `on_request`,
`restricted`, `not_available`; absent when not reported) and registry IDs.

What each judgement means (the prompt states these; *my call*, from
bmlibrarian's rubric collapsed to three levels):

| Statement | Reported | Partly reported |
|---|---|---|
| Funding | funders named, or an explicit statement of no funding | a vague mention ("supported by industry") |
| Conflicts of interest | a per-author statement, or an explicit "none" | a generic or incomplete statement |
| Data availability | says whether and how the data can be had, at any level | says data exist or are available, with no route |
| Author contributions | each author's role (CRediT or similar) | roles for some authors only |
| Registration | a registry and an ID | a registry, or "registered", without an ID |

**Registration applies to trials and systematic reviews** (decided by the
maintainer, 2026-12-09): a trial in a trial registry (ClinicalTrials.gov,
ISRCTN, EU CTR, ANZCTR, …), a systematic review in a protocol registry
(PROSPERO, OSF, INPLASY, …; PRISMA 2020 item 24a). For any other design
(observational, case report, laboratory) it is *not applicable*, but a
registration the paper does report still counts as *reported*. The model
decides the design and must quote the paper for it. *Not applicable* is
accepted for registration only, and only with that quote. Any other
statement's *not applicable* is shown as *not reported*, flagged.

### 4.3 Reading the reply

- Quotes are located by `find_passage` in the canonical text, as PICO and
  PRISMA do; the paper's span is kept, never the model's copy. Quotes not
  found or contradicted are kept and reported, per statement; dropped ones
  are counted.
- `shown_judgement` (PRISMA's rule, reused): *not reported* stands; any
  other claim with no located quote is shown as *not reported*, unbacked.
- Registry IDs: the model's IDs are kept only when bmlib's registry
  patterns accept them (bmlibrarian's 15 patterns of
  `extract_trial_registry_ids`, ported to both languages, widened and
  extended); a refused ID is reported, not dropped silently. IDs the
  patterns find in the text but the model did not name are listed apart,
  as *found in the text*, each with its span, outside the References
  section only (the app calls `registry_ids_found` with the model's IDs
  and the References span; the agent does not); they never change the
  judgement or the axis (*my call*: discussions and reference lists cite
  other trials' IDs).
- Funders: each named funder is marked commercial by bmlib's existing
  industry-funder rule (Rust `is_industry_funder`; Python's
  `_is_industry_funder` made public). No model-made industry flag or
  confidence. Declared conflicts are listed as quoted, with no industry
  classification (bmlib has no rule for conflict prose).
- **Facts follow the statements' rule**: a funder, conflict or registry
  ID whose quote is not located is kept, flagged unbacked, and never
  counted among the industry ties (*my call*). As built, bmlib's
  `Funder.industry` ignores backing: the app leaves unbacked funders out
  of the ties.
- **The re-check** (*my call*, following PRISMA's key items): on a
  condensed paper, every statement whose shown judgement is *not
  reported* is asked again,
  one statement per call, over a digest condensed for that statement
  alone. The re-check's answer is the shown one; the first is kept.
- **In steps, as PRISMA** (*my call*): bmlib offers two calls, `assess`
  and `recheck`, each condensing and asking in one go (as built, plan 1's
  *Changed while building*; there is no prepare step). The app stores
  each as it finishes and *Continue* resumes (`PartKind::Recheck`); a
  stop during or after condensing loses that condensation, and
  *Continue* condenses again. The pure parts (reading a reply,
  `shown_judgement`, the ID check) carry the fixtures.
- **CRediT roles in JATS**: front and back prose (author notes,
  acknowledgements, conflict and data sections) reaches the canonical
  text today, but roles held only in a `<contrib>`'s `<role>` probably do
  not. The bmlib step checks that with a fixture and, if they are
  missing, adds them to the canonical text, bumping
  `JATS_CANONICAL_VERSION` (stored JATS texts re-derive on their next open
  unless something points into them, `open::has_dependents`).
- The reply's vocabulary is the shared fixture: replies (well-formed,
  missing fields, unknown words, unbacked claims, a refused *not
  applicable*, registry IDs good and bad) → the read assessment, in both
  languages.

### 4.4 What it returns

Each call returns a `TransparencyReply` (as built): per statement the
model's and the shown judgement, unbacked flag, explanation, citations
and quote reports; the facts of §4.2 (funders, conflicts, registry IDs,
refused IDs) each with its citations; and from how many characters the
text was condensed. The prompt version is the constant
`TRANSPARENCY_PROMPT_VERSION`; the app stores it, keeps the re-check's
first judgement, and assembles the run. Errors and the stop follow the
base's kinds. The agent reports condensing progress (part *n* of *m*)
as the other agents do; the app counts the question and each re-check.

## 5. StudyAnalyzer: the Transparency tab

- **Run-tab pattern**: `runTab.svelte.ts` and `stop_slot`, `event_sink`,
  `stored_view` in `src-tauri` (DECISIONS, *PRISMA*: a third tab should
  use them). It auto-runs on first open with the chosen model, as PICO
  does; *Continue* finishes an incomplete run on its own text and model;
  *Re-run* with another model keeps both; runs are kept as made and never
  re-judged when bmlib's rules change (a run on an older prompt version
  is labelled, with *Re-run*).
- **Storage** (a migration): a run table (paper, canonical text, model,
  prompt version, status, condensed-from), its steps (the question and
  each re-check, with status and error, as PRISMA's parts), one row per
  statement (model's and shown judgement, unbacked, explanation,
  re-check's first judgement), the facts, and citations as spans into the
  canonical text. A text with a
  transparency citation is never re-derived (`open::has_dependents`).
- **The view**: the five statements in a fixed order, each with its shown
  judgement, explanation and `[n]` citations (click → scroll and
  highlight, current `#e8b931`, earlier `#f6e7b0`); the facts under their
  statement (funders with the commercial ones marked, declared conflicts,
  the data level, registry IDs); quote reports and unbacked flags in words;
  *Condensed from N characters* where it was. On phones the *Transparency |
  Paper* switch.
- **Progress**: the run progress status bar, from the agent's progress
  events; the Overview shows it while a transparency run goes and reloads
  when it ends.
- **No blinding**: a transparency run is no part of the reader's blinded
  RoB 2 appraisal, so it is never hidden and showing it records nothing in
  `evidence_shown_marks` (*my call*).

## 6. StudyAnalyzer: the Overview axis

- **`transparency`**, paper-level, on every radar (trial and review),
  placed beside `retraction`. Unlike retraction, its value is **per
  shape**: each model's shape takes that model's newest transparency run
  of the paper's current text. No fallback to an older run (the Evidence
  rule): a newest run not complete is a gap, even when an older one
  completed.
- **Value**: the share of applicable statements whose shown judgement is
  *reported* (1) or *partly reported* (½), *not reported* 0; *not
  applicable* leaves the denominator; shown as a percentage on four rings
  (25 % steps), as PRISMA's section axes are. Outward is stronger.
- **Gaps**: no transparency run for the model, a run not complete (failed,
  stopped, going), or a stored judgement the scale does not know
  (*Unreadable: ‹value›*, as #186) is a gap with its reason, never a
  zero. The reference (the reader's appraisal) always has a gap here.
- **Transparency only adds a value to a shape already drawn**; it never
  makes a shape (*my call*). So a model hidden while the reviewer
  appraises stays hidden, and one whose outcomes did not match stays
  undrawn on that radar. A model with a transparency run and no drawn
  shape is listed in a line under the radar (*Transparency, ‹model›: 80
  %*); a paper with no radar at all shows its transparency runs in that
  line, as the retraction status shows without a radar.
- **The table** row gives the percentage and, in words, the industry ties
  that run found (commercial funders, declared conflicts) or *none
  declared*. A click opens the Transparency tab on that model's run.

## 7. Steps, each its own PR and plan

1. **bmlib**: the agent (§4), Rust and Python, fixtures; re-pin here.
2. **StudyAnalyzer**: the tab and its storage (§5).
3. **StudyAnalyzer**: the axis (§6).

Steps 2 and 3 may share one PR if the plan finds the axis small.

## 8. Left to the builder

The prompt's wording within §4.2's definitions; the condensation query and
the re-check digest's query; the fixtures' cases beyond §4.3's list; the
table and type names; the tab's position among the tabs; the exact words
of the view; whether the facts are stored as columns or JSON beside the
statement rows.
