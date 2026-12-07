//! The Overview tab's view (design 2026-12-07, §4): every stored assessment of
//! a paper the reviewer may see, as radars, read in one transaction. Blinding
//! is decided here: an open appraisal not yet saved withholds every Evidence
//! weight run whatever the setting, and before any verdict of the paper was
//! shown a blind reviewer is sent only the models of the judged runs (§4.4).
//! Every run drawn with a RoB 2 result is recorded as shown (§5).

use std::collections::HashSet;

use bmlib::db::{transaction_with, Db, DbError};
use serde::Serialize;

use crate::appraisal_rows::{appraisal, AppraisalState, StoredAppraisal};
use crate::appraisal_view::opening_appraisal;
use crate::evidence_store::{
    any_shown, judged_models, mark_shown, runs, show_paper, withholds, RunKind, RunStatus,
};
use crate::evidence_view::{read_run_view, EvidenceRunView, OutcomeView};
use crate::overview::{
    appraisal_values, outcome_key, prisma_axes, prisma_values, run_values, trial_axes, OutcomeKey,
    OverviewRadar, OverviewShape, RadarOutcome, RadarTab, ShapeSource,
};
use crate::prisma_view::prisma_run_view;
use crate::reviewers::ReviewerId;
use crate::store::{latest_canonical_id, PaperId, StoreError};

/// Something said under the radars about a model's run that draws no shape,
/// or not all of one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OverviewNote {
    /// The run judged the design one RoB 2 has no method for yet.
    NotCovered {
        /// The `provider:model` that ran it.
        model: String,
        /// The design's bmlib name, once its step is done.
        design: Option<String>,
    },
    /// The run found no primary outcome.
    NoPrimaryOutcome {
        /// The `provider:model` that ran it.
        model: String,
    },
    /// The run chose outcomes the radars are not for: listed, not drawn.
    OtherOutcomes {
        /// The `provider:model` that ran it.
        model: String,
        /// Its outcomes that match none of the radars'.
        outcomes: Vec<RadarOutcome>,
    },
    /// A PRISMA check that said the paper is not a review, on a run not
    /// forced past it.
    NotSuitable {
        /// The `provider:model` that ran it.
        model: String,
    },
    /// The model's newest run cannot be read (damaged data); it stays stored.
    Unreadable {
        /// The `provider:model` that ran it.
        model: String,
        /// The tab the run belongs to.
        tab: RadarTab,
        /// Why it cannot be read.
        error: String,
    },
}

/// Everything the Overview tab opens with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewView {
    /// The paper's latest canonical text: only runs on it are drawn.
    pub canonical_id: i64,
    /// The reviewer's setting *Blind me to the machine's verdicts*.
    pub blind: bool,
    /// Whether an open appraisal not yet saved withholds every Evidence
    /// weight run (§4.4).
    pub withheld: bool,
    /// The models, sorted, of the judged runs hidden while the reviewer is
    /// blind on the paper: their names only, no judgement.
    pub hidden: Vec<String>,
    /// The trial radars (in the reference's outcome order), then the PRISMA
    /// one.
    pub radars: Vec<OverviewRadar>,
    /// What draws no shape, and why.
    pub notes: Vec<OverviewNote>,
}

/// The Overview of `paper` as reviewer `reviewer` sees it, read in one
/// transaction. With `reveal` (*Show the machine's verdict*), or with the
/// reviewer's blinding off, the paper's verdict is shown first
/// ([`show_paper`]), unless an open appraisal withholds it. Then each
/// model's newest run on the latest text in the reviewer's list
/// ([`runs`]) is drawn, and marked shown when it holds a RoB 2 result; with
/// nothing of the paper shown yet, the judged runs are sent as their models
/// alone (`hidden`). The reference is the reviewer's own saved appraisal, in
/// its latest version.
///
/// # Errors
///
/// [`StoreError::NotFound`] when the paper has no canonical text; a damaged
/// saved appraisal as [`StoreError::Corrupt`]; any other store failure as
/// [`StoreError`]. A damaged run is a note ([`OverviewNote::Unreadable`]).
pub fn overview_view(
    db: &mut dyn Db,
    paper: &PaperId,
    reviewer: ReviewerId,
    reveal: bool,
) -> Result<OverviewView, StoreError> {
    transaction_with(db, |tx| read_view(tx, paper, reviewer, reveal))
}

/// [`overview_view`]'s reads and marks, on a transaction it opened.
fn read_view(
    db: &mut dyn Db,
    paper: &PaperId,
    reviewer: ReviewerId,
    reveal: bool,
) -> Result<OverviewView, StoreError> {
    let canonical_id = latest_canonical_id(db, paper)?
        .ok_or_else(|| StoreError::NotFound(format!("full text of paper {}", paper.as_str())))?;
    let blind = crate::reviewers::reviewer(db, reviewer)?.blind;
    let opening = opening_appraisal(db, paper, reviewer)?;
    let withheld = withholds(&opening);
    if !withheld && (reveal || !blind) {
        show_paper(db, paper, canonical_id, reviewer)?;
    }
    let mut notes = Vec::new();
    let drawn = if withheld {
        Vec::new()
    } else {
        drawn_runs(db, paper, canonical_id, reviewer, &mut notes)?
    };
    let hidden = if withheld || any_shown(db, paper, reviewer)? {
        Vec::new()
    } else {
        judged_models(db, paper, canonical_id, reviewer)?
    };
    let reference = match &opening.0 {
        Some(a) if a.state == AppraisalState::Saved => appraisal(db, a.id)?,
        _ => None,
    };
    let mut radars = trial_radars(reference.as_ref(), &drawn, &mut notes);
    radars.extend(prisma_radar(db, paper, canonical_id, &mut notes)?);
    Ok(OverviewView {
        canonical_id,
        blind,
        withheld,
        hidden,
        radars,
        notes,
    })
}

/// Why a read failed, when it failed on damaged data: a row the readers
/// refuse ([`StoreError::Corrupt`]) or a value of the wrong type
/// ([`DbError::Column`], as SQLite does not enforce column types). Any other
/// failure is given back.
fn damage(e: StoreError) -> Result<String, StoreError> {
    match e {
        StoreError::Corrupt(why) => Ok(why),
        StoreError::Db(e @ DbError::Column(_)) => Ok(e.to_string()),
        e => Err(e),
    }
}

/// Each model's newest run on canonical text `canonical_id` in reviewer
/// `reviewer`'s list ([`runs`], newest first, so a run they may not be
/// served is never in it), read; one holding a RoB 2 result is marked shown
/// to them. A damaged run is logged and noted as unreadable.
fn drawn_runs(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
    reviewer: ReviewerId,
    notes: &mut Vec<OverviewNote>,
) -> Result<Vec<EvidenceRunView>, StoreError> {
    let mut models = HashSet::new();
    let mut drawn = Vec::new();
    for r in runs(db, paper, reviewer)? {
        if r.canonical_id != canonical_id || !models.insert(r.model.clone()) {
            continue;
        }
        match read_run_view(db, r.id, reviewer) {
            Ok(view) => {
                if view.has_rob2_result {
                    mark_shown(db, view.id, reviewer)?;
                }
                drawn.push(view);
            }
            Err(e) => {
                let error = damage(e)?;
                log::error!(
                    "paper {}: evidence run {} cannot be read: {error}",
                    paper.as_str(),
                    r.id
                );
                notes.push(OverviewNote::Unreadable {
                    model: r.model,
                    tab: RadarTab::Evidence,
                    error,
                });
            }
        }
    }
    Ok(drawn)
}

/// An outcome as a radar names it.
fn radar_outcome(name: &str, timepoint: Option<&str>) -> RadarOutcome {
    RadarOutcome {
        name: name.into(),
        timepoint: timepoint.map(String::from),
    }
}

/// The matching key of a run's outcome.
fn key_of(o: &OutcomeView) -> OutcomeKey {
    outcome_key(&o.name, o.timepoint.as_deref())
}

/// The trial radars, one per outcome of the reference (the reviewer's saved
/// appraisal, or else the newest drawn run with assessed outcomes): the
/// reference's shape first, then each drawn assessed run's on the outcome it
/// matches (§4.3). A run's unmatched outcomes, and a run that judged the
/// design not covered or found no primary outcome, are notes. Drawn runs
/// with no assessed outcome and no reference give one radar with no outcome
/// and no shape; no drawn run and no reference give none.
fn trial_radars(
    reference: Option<&StoredAppraisal>,
    drawn: &[EvidenceRunView],
    notes: &mut Vec<OverviewNote>,
) -> Vec<OverviewRadar> {
    for r in drawn {
        match r.kind {
            Some(RunKind::NotCovered) => notes.push(OverviewNote::NotCovered {
                model: r.model.clone(),
                design: r.design.as_ref().map(|d| d.design.clone()),
            }),
            Some(RunKind::NoPrimaryOutcome) => notes.push(OverviewNote::NoPrimaryOutcome {
                model: r.model.clone(),
            }),
            Some(RunKind::Assessed) | None => {}
        }
    }
    let assessed: Vec<&EvidenceRunView> = drawn
        .iter()
        .filter(|r| r.kind == Some(RunKind::Assessed) && !r.outcomes.is_empty())
        .collect();
    let outcomes: Vec<RadarOutcome> = match (reference, assessed.first()) {
        (Some(a), _) => a
            .outcomes
            .iter()
            .map(|o| radar_outcome(&o.name, o.timepoint.as_deref()))
            .collect(),
        (None, Some(r)) => r
            .outcomes
            .iter()
            .map(|o| radar_outcome(&o.name, o.timepoint.as_deref()))
            .collect(),
        (None, None) => Vec::new(),
    };
    if outcomes.is_empty() {
        if drawn.is_empty() {
            return Vec::new();
        }
        return vec![OverviewRadar {
            tab: RadarTab::Evidence,
            outcome: None,
            axes: trial_axes(),
            shapes: Vec::new(),
        }];
    }
    let keys: Vec<OutcomeKey> = outcomes
        .iter()
        .map(|o| outcome_key(&o.name, o.timepoint.as_deref()))
        .collect();
    let mut radars = Vec::new();
    for (i, outcome) in outcomes.into_iter().enumerate() {
        let mut shapes = Vec::new();
        if let Some((a, v)) = reference.and_then(|a| a.versions.last().map(|v| (a, v))) {
            shapes.push(OverviewShape {
                source: ShapeSource::Reference,
                values: appraisal_values(a, v, a.outcomes[i].position),
            });
        }
        for r in &assessed {
            if let Some(o) = r.outcomes.iter().find(|o| key_of(o) == keys[i]) {
                shapes.push(OverviewShape {
                    source: ShapeSource::Run {
                        run_id: r.id,
                        model: r.model.clone(),
                        earlier_rules: r.earlier_rules,
                        complete: r.status == RunStatus::Complete,
                    },
                    values: run_values(r, o),
                });
            }
        }
        radars.push(OverviewRadar {
            tab: RadarTab::Evidence,
            outcome: Some(outcome),
            axes: trial_axes(),
            shapes,
        });
    }
    for r in &assessed {
        let other: Vec<RadarOutcome> = r
            .outcomes
            .iter()
            .filter(|o| !keys.contains(&key_of(o)))
            .map(|o| radar_outcome(&o.name, o.timepoint.as_deref()))
            .collect();
        if !other.is_empty() {
            notes.push(OverviewNote::OtherOutcomes {
                model: r.model.clone(),
                outcomes: other,
            });
        }
    }
    radars
}

/// The review radar, when any model's newest PRISMA run on canonical text
/// `canonical_id` applies the checklist (forced, or its check passed): one
/// shape per such run with any item judged. A check that said not suitable,
/// on a run not forced, is a note; a damaged run is logged and noted.
fn prisma_radar(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
    notes: &mut Vec<OverviewNote>,
) -> Result<Option<OverviewRadar>, StoreError> {
    let mut models = HashSet::new();
    let mut applies = false;
    let mut shapes = Vec::new();
    for r in crate::prisma_store::runs(db, paper)? {
        if r.canonical_id != canonical_id || !models.insert(r.model.clone()) {
            continue;
        }
        let view = match prisma_run_view(db, r.id) {
            Ok(view) => view,
            Err(e) => {
                let error = damage(e)?;
                log::error!(
                    "paper {}: PRISMA run {} cannot be read: {error}",
                    paper.as_str(),
                    r.id
                );
                notes.push(OverviewNote::Unreadable {
                    model: r.model,
                    tab: RadarTab::Prisma,
                    error,
                });
                continue;
            }
        };
        if !view.forced && view.suitability.as_ref().is_some_and(|s| !s.is_suitable) {
            notes.push(OverviewNote::NotSuitable { model: view.model });
            continue;
        }
        applies = true;
        if view.items.iter().any(|i| i.judgement.is_some()) {
            shapes.push(OverviewShape {
                values: prisma_values(&view),
                source: ShapeSource::Run {
                    run_id: view.id,
                    model: view.model,
                    // A PRISMA run carries no rules version of its own.
                    earlier_rules: false,
                    complete: view.status == crate::prisma_store::RunStatus::Complete,
                },
            });
        }
    }
    Ok(applies.then(|| OverviewRadar {
        tab: RadarTab::Prisma,
        outcome: None,
        axes: prisma_axes(),
        shapes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appraisal_store::tests::{answer_low, input, proposed};
    use crate::appraisal_store::{confirm, edit, save, start_appraisal, AppraisalEdit};
    use crate::appraisal_view::appraisal_summary;
    use crate::evidence_store::tests::{design, outcomes, save_pending, save_step};
    use crate::evidence_store::{create_run, pending_steps, save_design, save_outcomes};
    use crate::evidence_view::tests::add_text;
    use crate::overview::AxisValue;
    use crate::pico_store::tests::{count, paper_with_text};
    use crate::prisma_store::{create_run as prisma_create_run, pending_parts, save_part};
    use crate::prisma_store::{save_not_suitable, PrismaCheck};
    use crate::reviewers::tests::me;
    use crate::reviewers::{add_reviewer, set_blinding};
    use crate::store::open_memory_store;
    use bmlib::db::{execute, Value};
    use bmlib::quality::prisma2020_models::{Judgement as Reporting, Suitability};
    use bmlib::quality::{
        Domain, ItemAssessment, Judgement, PartAssessment, PartPlan, StudyDesign,
    };
    use rusqlite::Connection;

    /// An unpaired run of `model` on text `cid` of `p`, a parallel trial with
    /// outcomes named `names` (each at 12 months), every step saved.
    fn judged(c: &mut Connection, p: &PaperId, cid: i64, model: &str, names: &[&str]) -> i64 {
        let run = create_run(c, p, cid, model, None).unwrap();
        let d = pending_steps(c, run).unwrap().remove(0);
        save_step(c, p, cid, &d);
        let step = pending_steps(c, run).unwrap().remove(0);
        let mut proposal = outcomes(c, p, cid, names.len());
        for (o, name) in proposal.outcomes.iter_mut().zip(names) {
            o.name = name.to_string();
        }
        save_outcomes(c, step.id, &proposal).unwrap();
        save_pending(c, p, cid, run, &[]);
        run
    }

    /// The Overview of `p` for `who`.
    fn overview(c: &mut Connection, p: &PaperId, who: ReviewerId, reveal: bool) -> OverviewView {
        overview_view(c, p, who, reveal).unwrap()
    }

    /// The `(run id, model)` of every run shape on the Evidence radars.
    fn run_shapes(v: &OverviewView) -> Vec<(i64, String)> {
        v.radars
            .iter()
            .filter(|r| r.tab == RadarTab::Evidence)
            .flat_map(|r| &r.shapes)
            .filter_map(|s| match &s.source {
                ShapeSource::Run { run_id, model, .. } => Some((*run_id, model.clone())),
                ShapeSource::Reference => None,
            })
            .collect()
    }

    /// The run ids reviewer `who` has a shown mark on, sorted.
    fn marked(c: &mut Connection, who: ReviewerId) -> Vec<i64> {
        bmlib::db::fetch_all(
            c,
            "SELECT run_id FROM evidence_shown_marks WHERE reviewer_id = ? ORDER BY run_id",
            &[Value::from(who)],
        )
        .unwrap()
        .iter()
        .map(|r| r.get_i64("run_id").unwrap())
        .collect()
    }

    /// Blinding on and nothing shown: the judged run is a model name, no
    /// shape is drawn, and nothing is marked.
    #[test]
    fn blind_reviewer_sees_models_only() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert!(v.blind && !v.withheld);
        assert!(v.radars.iter().all(|r| r.shapes.is_empty()), "{v:?}");
        assert_eq!(v.hidden, ["m1"]);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
    }

    /// *Show the machine's verdict* draws every model's run and marks each.
    #[test]
    fn reveal_draws_and_marks_every_drawn_run() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let a = judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let b = judged(&mut c, &p, cid, "m2", &["Mortality"]);
        let v = overview(&mut c, &p, who, true);
        let mut drawn = run_shapes(&v);
        drawn.sort();
        assert_eq!(drawn, [(a, "m1".into()), (b, "m2".into())]);
        assert_eq!(marked(&mut c, who), [a, b]);
        assert!(v.hidden.is_empty());
        assert_eq!(v.radars.len(), 1);
        assert_eq!(v.radars[0].outcome.as_ref().unwrap().name, "Mortality");
    }

    /// With blinding off every run is drawn and marked without a reveal.
    #[test]
    fn blinding_off_draws_without_reveal() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        set_blinding(&mut c, who, false).unwrap();
        let (p, cid) = paper_with_text(&mut c);
        let a = judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let b = judged(&mut c, &p, cid, "m2", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert!(!v.blind);
        assert_eq!(run_shapes(&v).len(), 2);
        assert_eq!(marked(&mut c, who), [a, b]);
        assert!(v.hidden.is_empty());
    }

    /// An open blind appraisal withholds every Evidence run, on a reveal and
    /// with blinding off: nothing drawn, hidden or marked, and it stays blind.
    #[test]
    fn an_open_appraisal_withholds_even_on_reveal() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        start_appraisal(&mut c, &p, who).unwrap();
        set_blinding(&mut c, who, false).unwrap();
        let v = overview(&mut c, &p, who, true);
        assert!(v.withheld);
        assert!(run_shapes(&v).is_empty() && v.hidden.is_empty());
        assert!(v.radars.is_empty(), "{:?}", v.radars);
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
        assert!(appraisal_summary(&mut c, &p, who).unwrap().unwrap().blind);
    }

    /// Only each model's newest run on the paper's latest text is drawn.
    #[test]
    fn newest_per_model_on_the_current_text() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, old) = paper_with_text(&mut c);
        judged(&mut c, &p, old, "m1", &["Mortality"]);
        let new = add_text(&mut c, &p, "# T\n\nPara one.\n\nPara two.\n\nPara three.\n");
        judged(&mut c, &p, new, "m1", &["Mortality"]);
        let newest = judged(&mut c, &p, new, "m1", &["Mortality"]);
        let v = overview(&mut c, &p, who, true);
        assert_eq!(v.canonical_id, new);
        assert_eq!(run_shapes(&v), [(newest, "m1".into())]);
    }

    /// The reference is the reviewer's saved appraisal in its latest
    /// revision: a D2 overridden after the save is drawn as overridden.
    #[test]
    fn reference_is_the_latest_revision() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, _, aid, _) = proposed(&mut c);
        confirm(&mut c, aid, &input(2)).unwrap();
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        let high = AppraisalEdit::Override {
            domain: Domain::D2,
            outcome: Some(0),
            judgement: Some(Judgement::High),
        };
        edit(&mut c, aid, &high).unwrap();
        let v = overview(&mut c, &p, who, false);
        let first = &v.radars[0];
        assert_eq!(first.outcome.as_ref().unwrap().name, "Confirmed 0");
        let reference = &first.shapes[0];
        assert_eq!(reference.source, ShapeSource::Reference);
        let d2 = first.axes.iter().position(|a| a.key == "D2").unwrap();
        assert!(
            matches!(&reference.values[d2], AxisValue::Category { value, .. } if value == "high"),
            "{:?}",
            reference.values[d2]
        );
        assert_eq!(v.radars.len(), 2);
    }

    /// A run whose outcomes match none of the reference's draws no shape and
    /// is a note naming its own outcomes.
    #[test]
    fn mismatched_outcomes_are_a_note_not_a_shape() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid, aid, _) = proposed(&mut c);
        let mut one = input(1);
        one.outcomes[0].name = "Mortality".into();
        confirm(&mut c, aid, &one).unwrap();
        answer_low(&mut c, aid, 1);
        save(&mut c, aid).unwrap();
        let stroke = judged(&mut c, &p, cid, "m2", &["Stroke"]);
        let v = overview(&mut c, &p, who, true);
        assert_eq!(v.radars.len(), 1);
        assert!(run_shapes(&v).iter().all(|(id, _)| *id != stroke));
        assert!(v.notes.contains(&OverviewNote::OtherOutcomes {
            model: "m2".into(),
            outcomes: vec![RadarOutcome {
                name: "Stroke".into(),
                timepoint: Some("12 months".into()),
            }],
        }));
    }

    /// A run that judged the design not covered is a note with its design.
    #[test]
    fn not_covered_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let run = create_run(&mut c, &p, cid, "m1", None).unwrap();
        let step = pending_steps(&mut c, run).unwrap().remove(0);
        let cohort = design(&mut c, &p, cid, StudyDesign::CohortProspective, None);
        save_design(&mut c, step.id, &cohort).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(
            v.notes,
            [OverviewNote::NotCovered {
                model: "m1".into(),
                design: Some("cohort_prospective".into()),
            }]
        );
        assert_eq!(v.radars.len(), 1);
        assert!(v.radars[0].outcome.is_none() && v.radars[0].shapes.is_empty());
    }

    /// A damaged run is a note; the other model's run is still drawn.
    #[test]
    fn an_unreadable_run_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let good = judged(&mut c, &p, cid, "m2", &["Mortality"]);
        let bad = create_run(&mut c, &p, cid, "m1", None).unwrap();
        // A kind its single design step cannot have: not the plan.
        execute(
            &mut c,
            "UPDATE evidence_runs SET kind = 'assessed' WHERE id = ?",
            &[Value::from(bad)],
        )
        .unwrap();
        let v = overview(&mut c, &p, who, true);
        assert_eq!(run_shapes(&v), [(good, "m2".into())]);
        assert!(
            matches!(&v.notes[..], [OverviewNote::Unreadable { model, tab: RadarTab::Evidence, error }]
                if model == "m1" && error.contains(&format!("evidence run {bad}"))),
            "{:?}",
            v.notes
        );
    }

    /// A run paired with another reviewer's appraisal is never drawn, named
    /// or marked, even when it is that model's newest run.
    #[test]
    fn another_reviewers_paired_run_is_never_drawn() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let ben = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let (p, cid) = paper_with_text(&mut c);
        let mine = judged(&mut c, &p, cid, "m1", &["Confirmed 0"]);
        let aid = start_appraisal(&mut c, &p, ben).unwrap();
        let theirs = create_run(&mut c, &p, cid, "m1", Some(aid)).unwrap();
        save_pending(&mut c, &p, cid, theirs, &[]);
        confirm(&mut c, aid, &input(2)).unwrap();
        save_pending(&mut c, &p, cid, theirs, &[]);
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        let blind = overview(&mut c, &p, who, false);
        assert_eq!(blind.hidden, ["m1"]);
        let v = overview(&mut c, &p, who, true);
        assert_eq!(run_shapes(&v), [(mine, "m1".into())]);
        assert_eq!(marked(&mut c, who), [mine]);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
    }

    /// A check that passed (`true`) or said not suitable.
    fn check(is_suitable: bool) -> PrismaCheck {
        PrismaCheck {
            suitability: Suitability {
                is_systematic_review: is_suitable,
                is_meta_analysis: false,
                is_suitable,
                document_type: "systematic review".into(),
                variant: None,
                rationale: "Because.".into(),
                confidence: 0.5,
                condensed_from_chars: None,
                condensation_status: None,
                notes: vec![],
            },
            from_abstract: false,
        }
    }

    /// Item `id` judged `judgement`.
    fn item(id: &'static str, judgement: Reporting) -> ItemAssessment {
        ItemAssessment {
            id,
            model_judgement: judgement,
            judgement,
            unbacked: false,
            explanation: format!("{id} explained"),
            citations: vec![],
            quotes_not_found: vec![],
            quotes_contradicted: vec![],
            quotes_dropped: 0,
        }
    }

    /// A forced PRISMA run with an item judged draws a shape on the one review
    /// radar; a check that said not suitable is a note.
    #[test]
    fn prisma_radar_and_not_suitable() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let plan = [PartPlan {
            item_ids: vec!["1"],
        }];
        let forced = prisma_create_run(&mut c, &p, cid, "p1", None, true, &plan).unwrap();
        let part = pending_parts(&mut c, forced).unwrap()[0].id;
        let reply = PartAssessment {
            items: vec![item("1", Reporting::Reported)],
            missing: vec![],
            unasked: vec![],
            condensed_from_chars: None,
            condensation_status: None,
            notes: vec![],
        };
        save_part(&mut c, part, &reply).unwrap();
        save_not_suitable(&mut c, &p, cid, "p2", &check(false)).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.radars.len(), 1);
        let review = &v.radars[0];
        assert_eq!(review.tab, RadarTab::Prisma);
        assert_eq!(review.shapes.len(), 1);
        assert!(matches!(&review.shapes[0].source,
            ShapeSource::Run { run_id, model, .. } if *run_id == forced && model == "p1"));
        assert_eq!(v.notes, [OverviewNote::NotSuitable { model: "p2".into() }]);
    }
}
