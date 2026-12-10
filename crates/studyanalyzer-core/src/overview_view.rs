//! The Overview tab's view (design 2026-12-07, §4): every stored assessment of
//! a paper the reviewer may see, as radars, read in one transaction. Blinding
//! is decided here: an open appraisal not yet saved withholds every Evidence
//! weight run whatever the setting, and before any verdict of the paper was
//! shown a blind reviewer is sent only the models of the judged runs (§4.4).
//! Every run drawn with a RoB 2 result is recorded as shown (§5).
//!
//! Each model's newest transparency run on the latest text gives its shapes
//! their value on the transparency axis (design 2026-12-09, §6). It makes no
//! shape, is never hidden, and showing it records nothing.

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
    appraisal_values, outcome_key, prisma_axes, prisma_values, retraction_axis, run_values,
    transparency_axis, transparency_value, trial_axes, AxisValue, OutcomeKey, OverviewRadar,
    OverviewShape, RadarOutcome, RadarTab, ShapeSource,
};
use crate::prisma_view::prisma_run_view;
use crate::retraction::RetractionView;
use crate::reviewers::ReviewerId;
use crate::store::{latest_canonical_id, PaperId, StoreError};
use crate::transparency_view::{transparency_run_view, TransparencyRunView};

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
    /// The model's newest run assessed nothing that can be drawn yet (it
    /// stopped, failed or is still running before any outcome or item), so
    /// it draws no shape, and its older runs are not drawn instead.
    NothingAssessed {
        /// The `provider:model` that ran it.
        model: String,
        /// The tab the run belongs to.
        tab: RadarTab,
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
    /// The reviewer's appraisal cannot be read (damaged data), so no
    /// reference is drawn; it stays stored. When the view is `withheld`, it
    /// is their newest appraisal, which withholds the runs until set aside.
    ReferenceUnreadable {
        /// Why it cannot be read.
        error: String,
    },
    /// The model's newest transparency run cannot be read (damaged data,
    /// steps that make no run, or a reply this bmlib cannot read); it stays
    /// stored, has no value on the transparency axis, and its older runs
    /// are not read instead.
    TransparencyUnreadable {
        /// The `provider:model` that ran it.
        model: String,
        /// Why it cannot be read.
        error: String,
    },
}

/// One model's newest transparency run on the paper's latest text (design
/// 2026-12-09, §6): what its shapes take on the transparency axis, and the
/// run as the Transparency tab shows it, for the table's words (the
/// industry ties) and the click that opens it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewTransparency {
    /// The run's disclosure completeness ([`transparency_value`]): a gap
    /// while the run is not complete, or when it is complete with no
    /// statement applicable (a complete run answers all five: the store
    /// refuses any other); unreadable when it holds a judgement the share
    /// does not know.
    value: AxisValue,
    /// The run.
    run: TransparencyRunView,
}

impl OverviewTransparency {
    /// `run` with its value on the transparency axis: the one way an entry
    /// is made, so the value and the run cannot disagree.
    pub fn of(run: TransparencyRunView) -> Self {
        Self {
            value: transparency_value(&run),
            run,
        }
    }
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
    /// The paper's retraction status, the last axis of every radar (design
    /// 2026-12-08, §5.5), shown even when there is no radar.
    pub retraction: RetractionView,
    /// Each model's newest transparency run on the latest text, sorted by
    /// model: the value its shapes take on the transparency axis, listed
    /// even for a model with no shape and when there is no radar.
    pub transparency: Vec<OverviewTransparency>,
}

/// The Overview of `paper` as reviewer `reviewer` sees it, read in one
/// transaction. With `reveal` (*Show the machine's verdict*), or with the
/// reviewer's blinding off, the paper's verdict is shown first
/// ([`show_paper`]), unless an open appraisal withholds it. Then each
/// model's newest run on the latest text in the reviewer's list
/// ([`runs`]) is drawn, and marked shown when it holds a RoB 2 result; with
/// nothing of the paper shown yet, the judged runs are sent as their models
/// alone (`hidden`), and those models draw no older run. When this open's
/// marks are the paper's first, the list is read again and drawn whole. The
/// reference is the reviewer's newest appraisal, when saved and not set
/// aside, in its latest version. Every radar ends with the two paper-level
/// axes: transparency, on which a run's shape takes the value of its model's
/// newest transparency run on the latest text (a gap with none, and for the
/// reference), then retraction, on which every shape takes `retraction`'s
/// value.
///
/// # Errors
///
/// [`StoreError::NotFound`] when the paper has no canonical text; any other
/// store failure as [`StoreError`]. A damaged run is a note
/// ([`OverviewNote::Unreadable`], [`OverviewNote::TransparencyUnreadable`]),
/// and so is a damaged newest appraisal or stored ladder
/// ([`OverviewNote::ReferenceUnreadable`]), drawn with no reference.
pub fn overview_view(
    db: &mut dyn Db,
    paper: &PaperId,
    reviewer: ReviewerId,
    reveal: bool,
    retraction: RetractionView,
) -> Result<OverviewView, StoreError> {
    let mut view = transaction_with(db, |tx| read_view(tx, paper, reviewer, reveal, retraction))?;
    for radar in &mut view.radars {
        radar.axes.push(transparency_axis());
        radar.axes.push(retraction_axis());
        for shape in &mut radar.shapes {
            let disclosed = transparency_of(&view.transparency, &shape.source);
            shape.values.push(disclosed);
            shape.values.push(view.retraction.value.clone());
        }
    }
    Ok(view)
}

/// What the shape from `source` takes on the transparency axis: its model's
/// entry's value. A model with no entry, and the reference (the reader
/// appraises no transparency), have a gap.
fn transparency_of(entries: &[OverviewTransparency], source: &ShapeSource) -> AxisValue {
    let ShapeSource::Run { model, .. } = source else {
        return AxisValue::NotAssessed;
    };
    entries
        .iter()
        .find(|t| &t.run.model == model)
        .map_or(AxisValue::NotAssessed, |t| t.value.clone())
}

/// Each model's newest transparency run on canonical text `canonical_id`,
/// read and valued, sorted by model. Never an older run of the model: a
/// newest run not complete has a gap as its value, and one that cannot be
/// read is logged and noted, with no entry.
fn transparency_entries(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
    notes: &mut Vec<OverviewNote>,
) -> Result<Vec<OverviewTransparency>, StoreError> {
    let mut models = HashSet::new();
    let mut entries = Vec::new();
    for r in crate::transparency_store::runs(db, paper)? {
        if r.canonical_id != canonical_id || !models.insert(r.model.clone()) {
            continue;
        }
        match transparency_run_view(db, r.id) {
            Ok(run) => entries.push(OverviewTransparency::of(run)),
            Err(e) => {
                let error = damage(e)?;
                log::error!(
                    "paper {}: transparency run {} cannot be read: {error}",
                    paper.as_str(),
                    r.id
                );
                notes.push(OverviewNote::TransparencyUnreadable {
                    model: r.model,
                    error,
                });
            }
        }
    }
    entries.sort_by(|a, b| a.run.model.cmp(&b.run.model));
    Ok(entries)
}

/// [`overview_view`]'s reads and marks, on a transaction it opened.
fn read_view(
    db: &mut dyn Db,
    paper: &PaperId,
    reviewer: ReviewerId,
    reveal: bool,
    retraction: RetractionView,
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
    let mut drawn = Vec::new();
    let mut hidden = Vec::new();
    if !withheld {
        let shown_before = any_shown(db, paper, reviewer)?;
        drawn = drawn_runs(db, paper, canonical_id, reviewer, &mut notes)?;
        let shown = shown_before || any_shown(db, paper, reviewer)?;
        if shown && !shown_before {
            // This open's marks showed the paper's verdict, so the list now
            // holds runs it left out: draw again, so no model is missing.
            notes.clear();
            drawn = drawn_runs(db, paper, canonical_id, reviewer, &mut notes)?;
        } else if !shown {
            hidden = judged_models(db, paper, canonical_id, reviewer)?;
            // A hidden model draws no older run, nor a note from one: it
            // would contradict the verdict hidden.
            drawn.retain(|r| !hidden.contains(&r.model));
            notes.retain(
                |n| !matches!(n, OverviewNote::Unreadable { model, .. } if hidden.contains(model)),
            );
        }
    }
    if let Some(d) = &opening.1 {
        // Damaged and not set aside: it withholds the runs, and says why.
        notes.push(OverviewNote::ReferenceUnreadable {
            error: d.error.clone(),
        });
    }
    let reference = match &opening.0 {
        // One set aside was discarded by the reader: no reference.
        Some(a) if a.state == AppraisalState::Saved && !a.set_aside => match appraisal(db, a.id) {
            Ok(reference) => reference,
            Err(e) => {
                let error = damage(e)?;
                log::error!(
                    "paper {}: its appraisal {} cannot be read: {error}",
                    paper.as_str(),
                    a.id
                );
                notes.push(OverviewNote::ReferenceUnreadable { error });
                None
            }
        },
        _ => None,
    };
    let mut radars = trial_radars(reference.as_ref(), &drawn, &mut notes);
    radars.extend(prisma_radar(db, paper, canonical_id, &mut notes)?);
    // Never blinded: read whatever is hidden or withheld above.
    let transparency = transparency_entries(db, paper, canonical_id, &mut notes)?;
    Ok(OverviewView {
        canonical_id,
        blind,
        withheld,
        hidden,
        radars,
        notes,
        retraction,
        transparency,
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

/// Logs each outcome key met more than once in `keys`, the outcomes of
/// `whose` (a run and its model, or the reference appraisal). Only a run's
/// first outcome of a key is matched, so a run's later one is neither drawn
/// nor listed, and a reference's later one matches the same run outcome
/// again; the log says so, as the view has no note for it.
fn warn_duplicate_keys(whose: &str, keys: &[OutcomeKey]) {
    for (i, key) in keys.iter().enumerate() {
        if keys[..i].contains(key) {
            log::warn!("{whose}: outcome key {key:?} is met more than once; only its first outcome is matched");
        }
    }
}

/// The trial radars, one per outcome of the reference (the reviewer's saved
/// appraisal, or else the newest drawn run with assessed outcomes): the
/// reference's shape first, then each drawn assessed run's on the outcome it
/// matches (§4.3). A run's unmatched outcomes, a run that judged the design
/// not covered or found no primary outcome, a run with no outcome assessed
/// yet, and a reference outcome whose stored ladder is damaged, are notes. Drawn runs
/// with no assessed outcome and no reference give one radar with no outcome
/// and no shape; no drawn run and no reference give none. Two outcomes of one
/// key are logged (`warn_duplicate_keys`); taken from a run, they make one
/// radar.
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
            Some(RunKind::Assessed) if !r.outcomes.is_empty() => {}
            Some(RunKind::Assessed) | None => notes.push(OverviewNote::NothingAssessed {
                model: r.model.clone(),
                tab: RadarTab::Evidence,
            }),
        }
    }
    let assessed: Vec<&EvidenceRunView> = drawn
        .iter()
        .filter(|r| r.kind == Some(RunKind::Assessed) && !r.outcomes.is_empty())
        .collect();
    for r in &assessed {
        let keys: Vec<OutcomeKey> = r.outcomes.iter().map(key_of).collect();
        warn_duplicate_keys(
            &format!("evidence run {} of model {}", r.id, r.model),
            &keys,
        );
    }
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
    if let Some(a) = reference {
        warn_duplicate_keys(&format!("appraisal {}", a.id), &keys);
    }
    let mut radars = Vec::new();
    for (i, outcome) in outcomes.into_iter().enumerate() {
        // Outcomes taken from a run: one key is one radar (its repeat is warned above).
        if reference.is_none() && keys[..i].contains(&keys[i]) {
            continue;
        }
        let mut shapes = Vec::new();
        if let Some((a, v)) = reference.and_then(|a| a.versions.last().map(|v| (a, v))) {
            match appraisal_values(v, a.outcomes[i].position) {
                Ok(values) => shapes.push(OverviewShape {
                    source: ShapeSource::Reference,
                    values,
                }),
                Err(error) => {
                    log::error!("appraisal {}: {error}", a.id);
                    notes.push(OverviewNote::ReferenceUnreadable { error });
                }
            }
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
/// shape per such run with any item judged, and a note for one with none. A
/// check that said not suitable, on a run not forced, is a note; a damaged
/// run is logged and noted.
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
        if view.items.iter().all(|i| i.judgement.is_none()) {
            notes.push(OverviewNote::NothingAssessed {
                model: view.model,
                tab: RadarTab::Prisma,
            });
        } else {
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
    use crate::evidence_store::{
        create_run, pending_steps, save_design, save_outcomes, EvidenceStep,
    };
    use crate::evidence_view::tests::add_text;
    use crate::pico_store::tests::{count, paper_with_text};
    use crate::prisma_store::{create_run as prisma_create_run, pending_parts, save_part};
    use crate::prisma_store::{save_not_suitable, PrismaCheck};
    use crate::reviewers::tests::me;
    use crate::reviewers::{add_reviewer, set_blinding};
    use crate::store::open_memory_store;
    use crate::transparency_store::tests::{judged as stated, reply as statements};
    use bmlib::db::{execute, Value};
    use bmlib::quality::prisma2020_models::{Judgement as Reporting, Suitability};
    use bmlib::quality::transparency_models::Statement;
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

    /// The paper-level retraction view the tests pass: clear.
    fn clear() -> RetractionView {
        RetractionView {
            value: AxisValue::Category {
                value: "clear".into(),
                position: 1.0,
            },
            state: crate::retraction::RetractionState::Judged {
                status: "clear".into(),
                deciding: None,
                unanswered: vec![],
            },
            data_as_of: Some("2026-12-01".into()),
            check_due: false,
        }
    }

    /// The Overview of `p` for `who`.
    fn overview(c: &mut Connection, p: &PaperId, who: ReviewerId, reveal: bool) -> OverviewView {
        overview_view(c, p, who, reveal, clear()).unwrap()
    }

    /// Every radar, trial and review, ends with the paper's retraction axis,
    /// and every shape on it takes the paper's value (design 2026-12-08, §5.5).
    #[test]
    fn every_radar_has_the_retraction_axis_last() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        set_blinding(&mut c, who, false).unwrap();
        let (p, cid) = paper_with_text(&mut c);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let plan = [PartPlan {
            item_ids: vec!["1"],
        }];
        let run = prisma_create_run(&mut c, &p, cid, "p1", None, true, &plan).unwrap();
        let part = pending_parts(&mut c, run).unwrap()[0].id;
        let reply = PartAssessment {
            items: vec![item("1", Reporting::Reported)],
            missing: vec![],
            unasked: vec![],
            condensed_from_chars: None,
            condensation_status: None,
            notes: vec![],
        };
        save_part(&mut c, part, &reply).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.retraction, clear());
        let tabs: Vec<_> = v.radars.iter().map(|r| r.tab).collect();
        assert_eq!(tabs, [RadarTab::Evidence, RadarTab::Prisma]);
        for radar in &v.radars {
            assert_eq!(radar.axes.last().unwrap().key, "retraction");
            assert!(!radar.shapes.is_empty());
            for shape in &radar.shapes {
                assert_eq!(shape.values.len(), radar.axes.len());
                assert_eq!(shape.values.last(), Some(&clear().value));
            }
        }
    }

    /// Funding and author contributions reported, conflicts partly, data
    /// not, registration not applicable: a share of 2.5 / 4.
    const DISCLOSED: [Reporting; 5] = [
        Reporting::Reported,
        Reporting::PartlyReported,
        Reporting::NotReported,
        Reporting::Reported,
        Reporting::NotApplicable,
    ];
    /// [`DISCLOSED`]'s value on the transparency axis.
    const DISCLOSED_SHARE: AxisValue = AxisValue::Share { share: 0.625 };

    /// A transparency run of `model` on text `cid` of `p`: its question
    /// answered `judgements` (so complete), or left pending with `None`.
    fn disclosure(
        c: &mut Connection,
        p: &PaperId,
        cid: i64,
        model: &str,
        judgements: Option<[Reporting; 5]>,
    ) -> i64 {
        let run = crate::transparency_store::create_run(c, p, cid, model).unwrap();
        if let Some(judgements) = judgements {
            let step = crate::transparency_store::pending_steps(c, run).unwrap()[0].id;
            let answered = Statement::ALL
                .iter()
                .zip(judgements)
                .map(|(s, j)| stated(*s, j, vec![]))
                .collect();
            crate::transparency_store::save_step(c, step, &statements(answered)).unwrap();
        }
        run
    }

    /// A complete transparency run of `model` on text `cid` of `p` whose
    /// stored reply was then damaged, so it cannot be read.
    fn damaged_disclosure(c: &mut Connection, p: &PaperId, cid: i64, model: &str) -> i64 {
        let run = disclosure(c, p, cid, model, Some(DISCLOSED));
        execute(
            c,
            "UPDATE transparency_steps SET reply_json = '{' WHERE run_id = ?",
            &[Value::from(run)],
        )
        .unwrap();
        run
    }

    /// `model`'s value on the transparency axis of `radar`.
    fn disclosed(radar: &OverviewRadar, model: &str) -> AxisValue {
        let axis = radar
            .axes
            .iter()
            .position(|a| a.key == "transparency")
            .unwrap();
        let shape = radar
            .shapes
            .iter()
            .find(|s| matches!(&s.source, ShapeSource::Run { model: m, .. } if m == model))
            .unwrap();
        shape.values[axis].clone()
    }

    /// The transparency axis stands beside retraction on a radar, and each
    /// model's shape takes its own run's share; a model with no transparency
    /// run, and the reference, have a gap (design 2026-12-09, §6). Showing
    /// the transparency run records no mark beside the Evidence runs'.
    #[test]
    fn transparency_adds_a_value_to_drawn_shapes() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        set_blinding(&mut c, who, false).unwrap();
        let (p, cid) = paper_with_text(&mut c);
        let first = judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let second = judged(&mut c, &p, cid, "m2", &["Mortality"]);
        let run = disclosure(&mut c, &p, cid, "m1", Some(DISCLOSED));
        let v = overview(&mut c, &p, who, false);
        // Only the two Evidence runs are recorded as shown: transparency marks nothing.
        assert_eq!(marked(&mut c, who), [first, second]);
        let radar = &v.radars[0];
        let keys: Vec<_> = radar.axes.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys[keys.len() - 2..], ["transparency", "retraction"]);
        assert_eq!(disclosed(radar, "m1"), DISCLOSED_SHARE);
        assert_eq!(disclosed(radar, "m2"), AxisValue::NotAssessed);
        assert_eq!(v.transparency.len(), 1);
        assert_eq!(v.transparency[0].run.id, run);
        assert_eq!(v.transparency[0].value, DISCLOSED_SHARE);
        assert_eq!(
            transparency_of(&v.transparency, &ShapeSource::Reference),
            AxisValue::NotAssessed
        );
        assert!(v.notes.is_empty(), "{:?}", v.notes);
    }

    /// Only a model's newest run on the latest text is read: when it is not
    /// complete the axis has a gap, whatever an older run or a run on an
    /// older text found. A model whose only run is on the older text has no
    /// entry.
    #[test]
    fn the_newest_transparency_run_alone_counts() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, old) = paper_with_text(&mut c);
        disclosure(&mut c, &p, old, "m1", Some(DISCLOSED));
        disclosure(&mut c, &p, old, "m2", Some(DISCLOSED));
        let new = add_text(&mut c, &p, "# T\n\nPara one.\n\nPara two.\n\nPara three.\n");
        disclosure(&mut c, &p, new, "m1", Some(DISCLOSED));
        let newest = disclosure(&mut c, &p, new, "m1", None);
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.transparency.len(), 1, "{:?}", v.transparency);
        assert_eq!(v.transparency[0].run.id, newest);
        assert_eq!(v.transparency[0].value, AxisValue::NotAssessed);
    }

    /// Transparency never makes a shape: a model hidden from a blind
    /// reviewer stays hidden, and a paper with a transparency run alone has
    /// no radar. The run is listed either way (it is never blinded), sorted
    /// by model.
    #[test]
    fn transparency_never_makes_a_shape() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        // Created m1 first: the store lists newest first, so only the sort gives m1, m2.
        disclosure(&mut c, &p, cid, "m1", Some(DISCLOSED));
        disclosure(&mut c, &p, cid, "m2", Some(DISCLOSED));
        let models = |v: &OverviewView| -> Vec<String> {
            v.transparency.iter().map(|t| t.run.model.clone()).collect()
        };
        let v = overview(&mut c, &p, who, false);
        assert!(v.radars.is_empty(), "{:?}", v.radars);
        assert_eq!(models(&v), ["m1", "m2"]);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.hidden, ["m1"]);
        assert!(v.radars.iter().all(|r| r.shapes.is_empty()), "{v:?}");
        assert_eq!(models(&v), ["m1", "m2"]);
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
    }

    /// A newest transparency run that cannot be read is a note, with no
    /// entry and no value: the model's older run does not stand in for it,
    /// and another model's run still shows.
    #[test]
    fn an_unreadable_transparency_run_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        disclosure(&mut c, &p, cid, "m1", Some(DISCLOSED));
        disclosure(&mut c, &p, cid, "m2", Some(DISCLOSED));
        damaged_disclosure(&mut c, &p, cid, "m2");
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.transparency.len(), 1);
        assert_eq!(v.transparency[0].run.model, "m1");
        assert!(
            matches!(&v.notes[..], [OverviewNote::TransparencyUnreadable { model, error }]
                if model == "m2" && !error.is_empty()),
            "{:?}",
            v.notes
        );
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
    /// A transparency run is listed all the same: it is never blinded.
    #[test]
    fn an_open_appraisal_withholds_even_on_reveal() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        disclosure(&mut c, &p, cid, "m1", Some(DISCLOSED));
        start_appraisal(&mut c, &p, who).unwrap();
        set_blinding(&mut c, who, false).unwrap();
        let v = overview(&mut c, &p, who, true);
        assert!(v.withheld);
        assert_eq!(v.transparency.len(), 1);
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

    /// A run with two outcomes of one normalised key draws once, on one
    /// radar, and does not panic (the second is logged, not drawn).
    #[test]
    fn a_duplicate_outcome_key_draws_once() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let run = judged(&mut c, &p, cid, "m1", &["Mortality", "mortality."]);
        let v = overview(&mut c, &p, who, true);
        assert_eq!(run_shapes(&v), [(run, "m1".into())]);
        assert_eq!(v.radars.len(), 1, "{:?}", v.radars);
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

    /// A run that found no primary outcome is a note naming its model, and
    /// draws nothing (#187: before, only the contract fixture made it).
    #[test]
    fn no_primary_outcome_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let run = create_run(&mut c, &p, cid, "m1", None).unwrap();
        save_pending(&mut c, &p, cid, run, &[EvidenceStep::Outcomes]);
        let step = pending_steps(&mut c, run).unwrap().remove(0);
        let none = outcomes(&mut c, &p, cid, 0);
        save_outcomes(&mut c, step.id, &none).unwrap();
        let v = overview(&mut c, &p, who, true);
        assert_eq!(
            v.notes,
            [OverviewNote::NoPrimaryOutcome { model: "m1".into() }]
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

    /// A saved appraisal whose version cannot be read is a note; the view
    /// goes on with no reference, so every run still draws.
    #[test]
    fn a_damaged_reference_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid, aid, _) = proposed(&mut c);
        confirm(&mut c, aid, &input(2)).unwrap();
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        // A saved appraisal whose first record is not frozen: damage.
        execute(
            &mut c,
            "UPDATE evidence_appraisal_versions SET frozen_at = NULL WHERE appraisal_id = ?",
            &[Value::from(aid)],
        )
        .unwrap();
        let other = judged(&mut c, &p, cid, "m2", &["Confirmed 0"]);
        let v = overview(&mut c, &p, who, true);
        // Its paired run reads the appraisal too, so it is a note of its own.
        assert!(
            v.notes
                .iter()
                .any(|n| matches!(n, OverviewNote::ReferenceUnreadable { error }
                if error.contains(&format!("appraisal {aid}")))),
            "{:?}",
            v.notes
        );
        let shapes: Vec<&OverviewShape> = v.radars.iter().flat_map(|r| &r.shapes).collect();
        assert!(shapes.iter().all(|s| s.source != ShapeSource::Reference));
        assert!(run_shapes(&v).iter().any(|(id, _)| *id == other));
    }

    /// A saved appraisal later set aside is no reference: the reader
    /// discarded it.
    #[test]
    fn a_set_aside_appraisal_is_no_reference() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, _, aid, _) = proposed(&mut c);
        confirm(&mut c, aid, &input(2)).unwrap();
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        assert!(
            overview(&mut c, &p, who, false).radars[0].shapes[0].source == ShapeSource::Reference
        );
        crate::appraisal_store::set_aside(&mut c, aid).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert!(v
            .radars
            .iter()
            .flat_map(|r| &r.shapes)
            .all(|s| s.source != ShapeSource::Reference));
    }

    /// A hidden model draws no older run and gets no note from one: its
    /// older not-covered run would contradict the hidden newer verdict.
    #[test]
    fn a_hidden_model_draws_no_older_run() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let older = create_run(&mut c, &p, cid, "m1", None).unwrap();
        let step = pending_steps(&mut c, older).unwrap().remove(0);
        let cohort = design(&mut c, &p, cid, StudyDesign::CohortProspective, None);
        save_design(&mut c, step.id, &cohort).unwrap();
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.hidden, ["m1"]);
        assert!(run_shapes(&v).is_empty());
        assert!(v.notes.is_empty(), "{:?}", v.notes);
        assert!(v.radars.is_empty(), "{:?}", v.radars);
    }

    /// A revealed paired run never marked is drawn and marked, which shows
    /// the paper's verdict: the same open then draws the other model too.
    /// The note of a transparency run that cannot be read outlives that
    /// second drawing, which clears the first one's notes.
    #[test]
    fn marking_on_this_open_draws_the_rest_too() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid, aid, paired) = proposed(&mut c);
        confirm(&mut c, aid, &input(2)).unwrap();
        save_pending(&mut c, &p, cid, paired, &[]);
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        let other = judged(&mut c, &p, cid, "m2", &["Confirmed 0"]);
        damaged_disclosure(&mut c, &p, cid, "m2");
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
        let v = overview(&mut c, &p, who, false);
        assert!(
            matches!(&v.notes[..], [OverviewNote::TransparencyUnreadable { model, .. }] if model == "m2"),
            "{:?}",
            v.notes
        );
        let mut drawn: Vec<i64> = run_shapes(&v).into_iter().map(|(id, _)| id).collect();
        drawn.sort();
        drawn.dedup();
        assert_eq!(drawn, [paired, other]);
        assert!(v.hidden.is_empty());
        assert_eq!(marked(&mut c, who), [paired, other]);
    }

    /// A blind reviewer who revealed comes back to the tab without a reveal:
    /// every model still draws, including one judged since, and that one is
    /// marked on the reopen.
    #[test]
    fn reopening_after_a_reveal_stays_revealed() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let a = judged(&mut c, &p, cid, "m1", &["Mortality"]);
        overview(&mut c, &p, who, true);
        let b = judged(&mut c, &p, cid, "m2", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert!(v.blind && v.hidden.is_empty());
        let mut drawn = run_shapes(&v);
        drawn.sort();
        assert_eq!(drawn, [(a, "m1".into()), (b, "m2".into())]);
        assert_eq!(marked(&mut c, who), [a, b]);
    }

    /// A run whose outcomes are chosen but no domain judged is drawn, as
    /// incomplete, and not marked shown: a blind reviewer keeps the choice.
    #[test]
    fn a_run_with_no_rob2_result_is_drawn_unmarked() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let run = create_run(&mut c, &p, cid, "m1", None).unwrap();
        let d = pending_steps(&mut c, run).unwrap().remove(0);
        save_step(&mut c, &p, cid, &d);
        let step = pending_steps(&mut c, run).unwrap().remove(0);
        let chosen = outcomes(&mut c, &p, cid, 1);
        save_outcomes(&mut c, step.id, &chosen).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert!(v.hidden.is_empty(), "{v:?}");
        let complete: Vec<bool> = v
            .radars
            .iter()
            .flat_map(|r| &r.shapes)
            .filter_map(|s| match s.source {
                ShapeSource::Run { complete, .. } => Some(complete),
                ShapeSource::Reference => None,
            })
            .collect();
        assert_eq!(complete, [false]);
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
    }

    /// A model whose newest run has done nothing yet is a note, not a model
    /// gone without a word.
    #[test]
    fn a_run_with_nothing_assessed_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        create_run(&mut c, &p, cid, "m1", None).unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(
            v.notes,
            [OverviewNote::NothingAssessed {
                model: "m1".into(),
                tab: RadarTab::Evidence,
            }]
        );
    }

    /// A newest appraisal that cannot be read withholds the runs and says
    /// why: the view is withheld and carries the damage as a note.
    #[test]
    fn a_damaged_open_appraisal_withholds_and_says_so() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let aid = start_appraisal(&mut c, &p, who).unwrap();
        execute(
            &mut c,
            "UPDATE evidence_appraisals SET design = 'no_such_design' WHERE id = ?",
            &[Value::from(aid)],
        )
        .unwrap();
        let v = overview(&mut c, &p, who, true);
        assert!(v.withheld);
        assert!(run_shapes(&v).is_empty());
        assert!(
            matches!(&v.notes[..], [OverviewNote::ReferenceUnreadable { error }]
                if error.contains(&format!("appraisal {aid}"))),
            "{:?}",
            v.notes
        );
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
    }

    /// A saved reference whose stored ladder is damaged draws no reference
    /// shape for that outcome and is a note, as the Evidence tab calls it.
    #[test]
    fn a_damaged_reference_ladder_is_a_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, _, aid, _) = proposed(&mut c);
        confirm(&mut c, aid, &input(2)).unwrap();
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        execute(
            &mut c,
            "UPDATE evidence_appraisal_overalls SET ladder_steps_json = 'not json'
             WHERE outcome = 1 AND version_id IN
               (SELECT id FROM evidence_appraisal_versions WHERE appraisal_id = ?)",
            &[Value::from(aid)],
        )
        .unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.radars[0].shapes[0].source, ShapeSource::Reference);
        assert!(v.radars[1]
            .shapes
            .iter()
            .all(|s| s.source != ShapeSource::Reference));
        assert!(
            matches!(&v.notes[..], [OverviewNote::ReferenceUnreadable { error }]
                if error.contains("outcome 1's ladder")),
            "{:?}",
            v.notes
        );
    }

    /// A hidden model's older damaged run, listed because it is unjudged,
    /// gives no note: it would contradict the verdict hidden.
    #[test]
    fn a_hidden_models_older_damage_is_no_note() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let bad = create_run(&mut c, &p, cid, "m1", None).unwrap();
        execute(
            &mut c,
            "UPDATE evidence_runs SET kind = 'assessed' WHERE id = ?",
            &[Value::from(bad)],
        )
        .unwrap();
        judged(&mut c, &p, cid, "m1", &["Mortality"]);
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.hidden, ["m1"]);
        assert!(v.notes.is_empty(), "{:?}", v.notes);
    }

    /// A run judged on an earlier text is not the paper's verdict on the
    /// latest one: nothing is hidden, and a reveal marks nothing.
    #[test]
    fn a_judged_run_on_an_earlier_text_is_neither_hidden_nor_marked() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, old) = paper_with_text(&mut c);
        judged(&mut c, &p, old, "m1", &["Mortality"]);
        add_text(&mut c, &p, "# T\n\nPara one.\n\nPara two.\n\nPara three.\n");
        assert!(overview(&mut c, &p, who, false).hidden.is_empty());
        let v = overview(&mut c, &p, who, true);
        assert!(run_shapes(&v).is_empty());
        assert_eq!(count(&mut c, "evidence_shown_marks"), 0);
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

    /// A PRISMA run whose check passed but that judged no item yet makes the
    /// review radar with no shape, and a note; a damaged one is a note.
    #[test]
    fn prisma_nothing_judged_and_damaged() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        let plan = [PartPlan {
            item_ids: vec!["1"],
        }];
        prisma_create_run(&mut c, &p, cid, "p1", Some(&check(true)), false, &plan).unwrap();
        let bad = prisma_create_run(&mut c, &p, cid, "p2", None, true, &plan).unwrap();
        execute(
            &mut c,
            "UPDATE prisma_runs SET suitability_json = '{' WHERE id = ?",
            &[Value::from(bad)],
        )
        .unwrap();
        let v = overview(&mut c, &p, who, false);
        assert_eq!(v.radars.len(), 1);
        assert_eq!(v.radars[0].tab, RadarTab::Prisma);
        assert!(v.radars[0].shapes.is_empty());
        assert!(v.notes.contains(&OverviewNote::NothingAssessed {
            model: "p1".into(),
            tab: RadarTab::Prisma,
        }));
        assert!(
            v.notes.iter().any(|n| matches!(n,
                OverviewNote::Unreadable { model, tab: RadarTab::Prisma, .. } if model == "p2")),
            "{:?}",
            v.notes
        );
    }
}
