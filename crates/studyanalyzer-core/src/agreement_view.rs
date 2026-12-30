//! The agreement view (design 2026-12-28, §7 to §9): how far the raters of the
//! imported appraisal files and the reviewer appraising now agree, as the
//! screen draws it. bmlib's `agreement_report` compares; this module gives it
//! the record sets, pools its pairs into the groups shown, and keeps the
//! blinding rules of §9: the reader is told first, every paper the files hold
//! is marked before any of the report is served, and an open blind appraisal
//! withholds it. The report is computed each time and never stored.
//!
//! No reviewer's ID leaves this module ([`RaterView`]).

use std::collections::BTreeSet;

use bmlib::db::{transaction_with, Db, DbError};
use bmlib::quality::agreement::{
    agreement_items, agreement_report, item_values, pool_tallies, read_tally, AgreementReport,
    Conformance, LeftOut, PairTally, Paper, Rater, RecordSet, Tally, TallyReading,
};
use bmlib::quality::appraisal_file::PaperRef;
use bmlib::quality::rob2_questions::question_text;
use serde::Serialize;

use crate::agreement_marks::{mark_seen, unseen, withholding};
use crate::appraisal_export::own_record_set;
use crate::appraisal_import::imported_record_sets;
use crate::reviewers::{reviewer as stored_reviewer, ReviewerId};
use crate::store::StoreError;

/// What the agreement screen opens with.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AgreementView {
    /// The reviewer has an open blind appraisal of a paper the imported files
    /// hold: nothing is shown until it is finished or set aside.
    Withheld {
        /// The titles of those papers.
        papers: Vec<String>,
    },
    /// The files hold papers not yet marked for the reviewer: they are told
    /// before the report is served, and nothing is marked yet.
    Notice {
        /// How many papers.
        papers: usize,
    },
    /// The report; every paper the files hold is marked.
    Report {
        /// The report.
        report: Box<ReportView>,
    },
}

/// A rater as the screen names one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RaterView {
    /// Whether it is a machine (a model under one RoB 2 prompt version).
    pub machine: bool,
    /// The model and its prompt version, or the reviewer's name (*Reviewer*
    /// and the first characters of their ID when their file carries none).
    pub label: String,
    /// Whether it is the reviewer appraising now.
    pub own: bool,
}

/// One item of the tables, in the order to show them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// `overall`, a domain (`D1`) or a signalling question (`1.1`).
    pub item: &'static str,
    /// The question's wording; `None` for a verdict.
    pub question: Option<&'static str>,
    /// The values it takes, in the order of a tally's rows and columns.
    pub values: &'static [&'static str],
}

/// Which classes of rater a group compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupKind {
    /// Machines (A) with humans (B).
    Mixed,
    /// Two machines, or one with itself (A is then its older run).
    Machines,
    /// Two humans, or all pairs of humans.
    Humans,
}

/// One item of a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowView {
    /// The item, one of [`ReportView::items`].
    pub item: &'static str,
    /// Its values from A against B's.
    pub tally: Tally,
    /// The figures read off the tally.
    pub reading: TallyReading,
}

/// One table of the screen: a pair of raters, or several pairs added up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupView {
    /// Which classes it compares.
    pub kind: GroupKind,
    /// The raters on side A, as indices into [`ReportView::raters`].
    pub a: Vec<usize>,
    /// The raters on side B; in a pool of humans, the same as `a`.
    pub b: Vec<usize>,
    /// Whether it is shown while no rater or pair is chosen.
    pub overview: bool,
    /// Whether A and B are told apart, so that a direction means something:
    /// not in a pool of humans.
    pub directed: bool,
    /// Each item that either side gave a value for, in the order to show them.
    pub rows: Vec<RowView>,
}

/// The report as the screen draws it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportView {
    /// How many imported files it rests on.
    pub files: usize,
    /// Every rater, the machines first.
    pub raters: Vec<RaterView>,
    /// Every paper a record is about.
    pub papers: Vec<Paper>,
    /// The items, in the order to show them.
    pub items: Vec<ItemView>,
    /// Every table the screen can show.
    pub groups: Vec<GroupView>,
    /// How often each human departed from the derived verdicts.
    pub conformance: Vec<Conformance>,
    /// What was not compared, and why.
    pub left_out: Vec<LeftOut>,
    /// How many of the reviewer's own answers were left out because the rules
    /// no longer allow them.
    pub own_left_out: usize,
    /// Why this install's own records are not in the report, or `None` when
    /// they are.
    pub own_error: Option<String>,
}

/// Every reference to a paper in `sets`.
fn references(sets: &[RecordSet]) -> Vec<&PaperRef> {
    sets.iter()
        .flat_map(|s| {
            let appraisals = s.appraisals.iter().map(|a| &a.paper);
            appraisals.chain(s.machine_runs.iter().map(|r| &r.paper))
        })
        .collect()
}

/// Which of `papers` `r` is about: the one with one of its identifiers, else
/// the one with its text.
fn place(papers: &[Paper], r: &PaperRef) -> Option<usize> {
    let has = |ids: &[String], id: &Option<String>| id.as_ref().is_some_and(|id| ids.contains(id));
    papers
        .iter()
        .position(|p| {
            has(&p.pmids, &r.pmid)
                || has(&p.pprs, &r.ppr)
                || has(&p.dois, &r.doi)
                || has(&p.pmc_ids, &r.pmc_id)
        })
        .or_else(|| papers.iter().position(|p| p.texts.contains(&r.text.sha256)))
}

/// `pairs` as one group, their tallies added up and read by bmlib.
fn group(kind: GroupKind, pairs: &[&PairTally], overview: bool) -> GroupView {
    let side = |rater: fn(&PairTally) -> usize| -> BTreeSet<usize> {
        pairs.iter().map(|p| rater(p)).collect()
    };
    let (mut a, mut b) = (side(|p| p.a), side(|p| p.b));
    let directed = kind != GroupKind::Humans || pairs.len() == 1;
    if !directed {
        a.append(&mut b);
        b = a.clone();
    }
    let rows = agreement_items()
        .into_iter()
        .filter_map(|item| {
            let held: Vec<&Tally> = pairs.iter().filter_map(|p| p.items.get(item)).collect();
            if held.is_empty() {
                return None;
            }
            let tally = pool_tallies(item, held);
            let reading = read_tally(item, &tally);
            Some(RowView {
                item,
                tally,
                reading,
            })
        })
        .collect();
    GroupView {
        kind,
        a: a.into_iter().collect(),
        b: b.into_iter().collect(),
        overview,
        directed,
        rows,
    }
}

/// Every group the screen can show: each pair alone, each machine against all
/// humans, and all pairs of humans together. A pool of one pair is that pair,
/// shown in the overview itself.
fn groups(report: &AgreementReport) -> Vec<GroupView> {
    let human = |i: usize| matches!(report.raters[i], Rater::Human { .. });
    let mut out = Vec::new();
    let mut pools: Vec<(GroupKind, Vec<&PairTally>)> = Vec::new();
    for rater in 0..report.raters.len() {
        // bmlib puts the machine on side A of a mixed pair.
        let of_machine = |p: &&PairTally| p.a == rater && !human(p.a) && human(p.b);
        pools.push((
            GroupKind::Mixed,
            report.pairs.iter().filter(of_machine).collect(),
        ));
    }
    let of_humans = |p: &&PairTally| human(p.a) && human(p.b);
    pools.push((
        GroupKind::Humans,
        report.pairs.iter().filter(of_humans).collect(),
    ));
    for (kind, pairs) in pools {
        if pairs.len() > 1 {
            out.push(group(kind, &pairs, true));
        }
        for p in &pairs {
            out.push(group(kind, &[p], pairs.len() == 1));
        }
    }
    let of_machines = |p: &&PairTally| !human(p.a) && !human(p.b);
    for p in report.pairs.iter().filter(of_machines) {
        out.push(group(GroupKind::Machines, &[p], true));
    }
    out
}

/// `rater` as the screen names it; `own` is the ID of the reviewer appraising.
fn rater_view(rater: &Rater, own: &str) -> RaterView {
    match rater {
        Rater::Machine { model, rob2_prompt } => RaterView {
            machine: true,
            label: format!("{model} · prompt {rob2_prompt}"),
            own: false,
        },
        Rater::Human { reviewer, label } => RaterView {
            machine: false,
            label: label.clone(),
            own: reviewer == own,
        },
    }
}

/// The agreement view for reviewer `reviewer`, over every imported file and
/// what their own *Export all* would hold. Before anything of the report is
/// given, an open blind appraisal of a paper the files hold withholds it, and
/// papers not yet marked for them are said ([`AgreementView::Notice`]);
/// `open` is their *Open*: it marks every paper the files hold, in the same
/// transaction, and gives the report. With no imported file there is neither.
///
/// Own records that cannot be built leave a report on the files alone, saying
/// why. A stored file that cannot be read is [`StoreError::Corrupt`]
/// ([`imported_record_sets`]); no such reviewer is [`StoreError::NotFound`].
pub fn agreement_view(
    db: &mut dyn Db,
    reviewer: ReviewerId,
    open: bool,
) -> Result<AgreementView, StoreError> {
    transaction_with(db, |tx| {
        let own_id = stored_reviewer(tx, reviewer)?.uuid;
        let imported = imported_record_sets(tx)?;
        let covered = references(&imported);
        let papers = withholding(tx, reviewer, &covered)?;
        if !papers.is_empty() {
            log::info!(
                "reviewer {reviewer}: the agreement view is withheld, a blind appraisal is open"
            );
            return Ok(AgreementView::Withheld { papers });
        }
        let mut sets = imported.clone();
        let (mut own_left_out, mut own_error) = (0, None);
        match own_record_set(tx, reviewer) {
            Ok(own) => {
                own_left_out = own.left_out;
                sets.push(own.set);
            }
            // Damage to a stored record; a failing database still fails the view.
            Err(e @ (StoreError::Corrupt(_) | StoreError::Db(DbError::Column(_)))) => {
                log::error!("reviewer {reviewer}'s own records are not in the agreement view: {e}");
                own_error = Some(e.to_string());
            }
            Err(e) => return Err(e),
        }
        let report = agreement_report(&sets);
        let new = unseen(tx, reviewer, &covered)?;
        if !new.is_empty() && !open {
            let papers: BTreeSet<_> = new.iter().map(|r| place(&report.papers, r)).collect();
            return Ok(AgreementView::Notice {
                papers: papers.len(),
            });
        }
        mark_seen(tx, reviewer, &covered)?;
        log::info!(
            "reviewer {reviewer}: the agreement view opened on {} files, {} raters, {} papers",
            imported.len(),
            report.raters.len(),
            report.papers.len()
        );
        Ok(AgreementView::Report {
            report: Box::new(ReportView {
                files: imported.len(),
                raters: report
                    .raters
                    .iter()
                    .map(|r| rater_view(r, &own_id))
                    .collect(),
                items: agreement_items()
                    .into_iter()
                    .map(|item| ItemView {
                        item,
                        // As bmlib tells them apart: only a question has a dot.
                        question: item.contains('.').then(|| question_text(item)),
                        values: item_values(item),
                    })
                    .collect(),
                groups: groups(&report),
                papers: report.papers,
                conformance: report.conformance,
                left_out: report.left_out,
                own_left_out,
                own_error,
            }),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appraisal_export::tests::exportable;
    use crate::appraisal_import::import_file;
    use crate::appraisal_import::tests::{exported, from_somebody_else};
    use crate::appraisal_store::start_appraisal;
    use crate::pico_store::tests::paper_with_pmid;
    use crate::reviewers::{add_reviewer, reviewers};
    use crate::store::open_memory_store;
    use bmlib::db::{execute, fetch_all};
    use rusqlite::Connection;

    /// The report the view gives reviewer `who` on their *Open*.
    fn report(c: &mut Connection, who: ReviewerId) -> ReportView {
        match agreement_view(c, who, true).unwrap() {
            AgreementView::Report { report } => *report,
            other => panic!("{other:?}"),
        }
    }

    /// How many marks are stored.
    fn marks(c: &mut Connection) -> usize {
        fetch_all(c, "SELECT id FROM agreement_seen_marks", &[])
            .unwrap()
            .len()
    }

    /// `n` files on `who`'s two papers, each from another reviewer.
    fn import_others(c: &mut Connection, who: ReviewerId, n: usize) {
        let text = exported(c, who);
        for _ in 0..n {
            import_file(c, from_somebody_else(&text).as_bytes()).unwrap();
        }
    }

    /// With no imported file the report opens at once, on this install's own
    /// records, and marks nothing.
    #[test]
    fn without_imports_there_is_no_notice_and_no_mark() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let AgreementView::Report { report } = agreement_view(&mut c, who, false).unwrap() else {
            panic!("not a report");
        };
        assert_eq!((report.files, report.papers.len()), (0, 2));
        assert_eq!(report.own_error, None);
        assert!(report.groups.iter().any(|g| g.kind == GroupKind::Mixed));
        assert_eq!(marks(&mut c), 0);
    }

    /// The notice counts the papers and marks nothing; *Open* marks them, and
    /// the next opening has no notice until a file brings another paper.
    #[test]
    fn the_notice_comes_before_the_mark() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        import_others(&mut c, who, 1);
        let notice = AgreementView::Notice { papers: 2 };
        assert_eq!(agreement_view(&mut c, who, false).unwrap(), notice);
        assert_eq!(marks(&mut c), 0);
        assert_eq!(report(&mut c, who).files, 1);
        assert_eq!(marks(&mut c), 2);
        assert!(matches!(
            agreement_view(&mut c, who, false).unwrap(),
            AgreementView::Report { .. }
        ));
        let theirs = from_somebody_else(&exported(&mut c, who));
        let new_paper = theirs.replace("\"pmid\": \"2\"", "\"pmid\": \"7\"");
        assert_ne!(new_paper, theirs);
        import_file(&mut c, new_paper.as_bytes()).unwrap();
        let notice = AgreementView::Notice { papers: 1 };
        assert_eq!(agreement_view(&mut c, who, false).unwrap(), notice);
        let ben = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let notice = AgreementView::Notice { papers: 3 };
        assert_eq!(agreement_view(&mut c, ben, false).unwrap(), notice);
    }

    /// An open blind appraisal of a paper the files hold withholds the view,
    /// *Open* or not, and nothing is marked; of another paper it does not.
    #[test]
    fn an_open_blind_appraisal_withholds_the_view() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        import_others(&mut c, who, 1);
        let ben = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let (elsewhere, _) = paper_with_pmid(&mut c, "9");
        start_appraisal(&mut c, &elsewhere, ben).unwrap();
        assert_ne!(
            agreement_view(&mut c, ben, false).unwrap(),
            AgreementView::Withheld {
                papers: vec!["T".into()]
            }
        );
        let p = crate::store::find_paper(
            &mut c,
            &crate::identifiers::Identifiers {
                pmid: Some("2".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        start_appraisal(&mut c, &p, ben).unwrap();
        for open in [false, true] {
            assert_eq!(
                agreement_view(&mut c, ben, open).unwrap(),
                AgreementView::Withheld {
                    papers: vec!["T".into()]
                }
            );
        }
        assert_eq!(marks(&mut c), 0);
    }

    /// The groups of three humans with the same answers and one machine: each
    /// machine against all, all human pairs, and every pair alone, the pools
    /// being the sums of their pairs.
    #[test]
    fn groups_add_their_pairs_up() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        import_others(&mut c, who, 2);
        let r = report(&mut c, who);
        assert_eq!(r.raters.iter().filter(|x| !x.machine).count(), 3);
        for kind in [GroupKind::Mixed, GroupKind::Humans] {
            let of_kind: Vec<_> = r.groups.iter().filter(|g| g.kind == kind).collect();
            let (pools, pairs): (Vec<_>, Vec<_>) = of_kind.into_iter().partition(|g| g.overview);
            assert_eq!((pools.len(), pairs.len()), (1, 3), "{kind:?}");
            assert_eq!(pools[0].directed, kind == GroupKind::Mixed);
            assert!(pairs.iter().all(|g| g.directed));
            // The machine's run gave no verdict, so its pairs hold only one side's.
            let overall = |g: &GroupView| {
                let r = &g.rows[0];
                r.reading.comparisons + r.tally.only_a + r.tally.only_b
            };
            assert_eq!(pools[0].rows[0].item, "overall");
            assert!(overall(pools[0]) > 0);
            assert_eq!(
                overall(pools[0]),
                pairs.iter().map(|g| overall(g)).sum::<u64>()
            );
        }
        let humans = r.groups.iter().find(|g| g.kind == GroupKind::Humans);
        assert_eq!(humans.unwrap().a.len(), 3);
        assert_eq!(humans.unwrap().a, humans.unwrap().b);
    }

    /// Raters are named without their ID, the reviewer appraising by their
    /// local name and as themselves.
    #[test]
    fn no_reviewer_s_id_leaves_the_core() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        import_others(&mut c, who, 1);
        let json = serde_json::to_string(&agreement_view(&mut c, who, true).unwrap()).unwrap();
        for id in imported_record_sets(&mut c)
            .unwrap()
            .into_iter()
            .map(|s| s.reviewer)
            .chain(reviewers(&mut c).unwrap().into_iter().map(|r| r.uuid))
        {
            assert!(!json.contains(&id), "{id}");
        }
        let r = report(&mut c, who);
        let own: Vec<_> = r.raters.iter().filter(|x| x.own).collect();
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].label.as_str(), own[0].machine), ("Ada", false));
    }

    /// Own records that cannot be built are said, naming the paper when
    /// bmlib's writer refuses one, and the report rests on the files alone.
    #[test]
    fn own_records_that_cannot_be_built_are_said() {
        for (damage, says) in [
            (
                "UPDATE evidence_appraisals SET started_at = 'yesterday'",
                "the appraisal of “T”",
            ),
            ("UPDATE evidence_appraisals SET uuid = NULL", "has no UUID"),
        ] {
            let mut c = open_memory_store().unwrap();
            let (who, _, _) = exportable(&mut c);
            import_others(&mut c, who, 1);
            execute(&mut c, damage, &[]).unwrap();
            let r = report(&mut c, who);
            let why = r.own_error.unwrap();
            assert!(why.contains(says), "{why}");
            assert!(!r.raters.iter().any(|x| x.own));
            assert!(!r.groups.is_empty());
        }
    }

    /// A stored file that cannot be read fails the view and marks nothing.
    #[test]
    fn a_damaged_import_fails_the_view() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        import_others(&mut c, who, 1);
        let sql = "UPDATE imported_appraisal_files SET content = content || ' '";
        execute(&mut c, sql, &[]).unwrap();
        assert!(matches!(
            agreement_view(&mut c, who, true),
            Err(StoreError::Corrupt(_))
        ));
        assert_eq!(marks(&mut c), 0);
    }
}
