# A progress bar for every run

_2026-12-08. Status: approved by the maintainer 2026-12-08; built (plan
`2026-12-08-run-progress.md`). A small change.
Builds on the [main design](2026-10-21-studyanalyzer-design.md) and the
events each run already sends (`PicoEvent`, `PrismaEvent`, `EvidenceEvent`,
`AppraisalEvent`)._

## 1. Intent

Analysing a paper can take many minutes. Today a run says how far it is in
one line of text, inside its own tab only. A reviewer who starts a run and
looks at the Overview sees an idle screen. Every run gets a **status bar**:
a progress bar, the steps done of those planned, when it started, how long
it has run and about how long is left.

## 2. Goals, non-goals, anti-goals

**Goals**

- One status bar per running run, in the run's own tab (PICO, PRISMA,
  Evidence, the blinded appraisal), in place of today's line.
- The Overview shows the status bar of every run going that feeds it
  (Evidence, the appraisal's paired run, PRISMA), and loads again when one
  ends.
- An estimate of the time left that never claims more than it knows.

**Non-goals**

- Timing kept in the database, or an estimate drawn from earlier runs
  (approach B below; it can come later behind the same component).
- The Overview's radar filling in step by step while a run goes.
- A marker on the tab buttons.

**Anti-goals**

- A blinded appraisal's bar naming a step, or showing anything but counts
  and times ([DECISIONS](../../DECISIONS.md): the machine's progress
  reaches the tab only as `Progress { done, total }`).
- An estimate shown before a step has finished, or one worded as exact.

## 3. Approaches

- **A. Timing in the frontend (chosen by the maintainer).** The tab
  controllers (`RunTab`, `AppraisalTab`) already receive every event and
  live in the tab host, so they survive a tab switch. They note when the run
  started and when its step count last moved; one shared component draws
  the bar. Little new code, no schema change. The estimate knows only this
  run, so it has nothing to say during the first step.
- **B. Timing in Rust, stored.** Each step's start and end go in the
  database and the estimate draws on earlier runs with the same model. An
  estimate from the first step, at the cost of a migration and timing code
  in three run types. Not now.
- **C. One bar for the whole window.** Dropped: several runs can go at
  once (PICO, PRISMA and Evidence each hold their own slot), and the
  maintainer asked for each tab's own indicator.

## 4. The design

### 4.1 What it looks like

```
▓▓▓▓▓▓░░░░░░░░░░  5 of 17 steps
Outcome 1 of 2: D3, missing outcome data
Started 14:02 · 7 min so far · about 16 min left        [Stop]
```

- Line 1: a native `<progress>` (as `EmbedderDownload` uses) and the
  count. With no count yet, the bar is indeterminate and the count is
  left out.
- Line 2: today's `runningNote` text, unchanged (the step's label, the
  condensing part, *Stopping…*). The blinded appraisal has no line 2.
- Line 3: the start as a local clock time, the time elapsed, and the
  estimate once there is one. *Stop* stays where it is; the Overview's
  bars have none (a run is stopped from its own tab).
- On the Overview each bar is headed by its run's name (*Evidence weight*,
  *PRISMA 2020*); a paired run before the reveal is headed as the
  appraisal names it and shows counts only.

### 4.2 The counts

| Run | Done | Total |
|---|---|---|
| Evidence | steps done | steps planned so far |
| Blinded appraisal | as today (`AppraisalEvent::Progress`) | as today |
| PRISMA | `index - 1` of `PrismaEvent::Part` | its `of` |
| PICO | none: one model call | none |

`EvidenceEvent::Step` gains `done` and `total`, counted as
`appraisal_view::step_counts` counts them (the function moves to where
both can use it). This is the only Rust change; the IPC contract fixture
and `api.ts` change with it.

A new Evidence run plans two steps and the rest once the outcomes are
known, and PRISMA adds parts (halves, re-checks), so a total can grow.
While an Evidence run has only its first two steps planned, the count
reads *Step 1* / *Step 2* with an indeterminate bar and no estimate.

### 4.3 The times

- The controller stamps the start when `run` begins and clears it when
  the run ends. A *Continue* is a new start: the times are this call's.
- The estimate is `elapsed / steps finished in this call × steps left`.
  It is shown only once a step has finished in this call, always with
  *about*, in whole minutes (*under a minute* below one).
- Steps finished in this call, not the run's `done`: a continued run's
  earlier steps took no time in this call.
- The estimate arithmetic and every wording are pure functions in a new
  `src/lib/runStatus.ts`, with unit tests; the clock is passed in. The
  component ticks once a second while it is mounted.

### 4.4 The Overview

`Interrogator` passes the Overview the runs going (name, counts, start),
which it already holds. When any of them ends, the Overview loads again
(with the reveal it last had).

## 5. Known limits, accepted

- No estimate during the first step, and none at all for PICO.
- A total that grows makes the estimate jump upward.
- Steps differ in length (a condensed step is longer, a not-needed
  escalation ends at once), so the estimate is rough.
- The blinded appraisal's bar leaks no more than its count already does
  (the accepted limit in DECISIONS).

## 6. Left to the builder

- The component's name and styling within style A (*Journal*).
- Where `step_counts` moves to.
- The exact wording of the elapsed time below a minute.
