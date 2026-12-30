//! What a reviewer has seen in the agreement view (design 2026-12-28, §9),
//! and what the blinding rules ask of it. Opening the view over imported
//! appraisal files marks every paper they hold a record of for its reader
//! ([`mark_seen`]); an appraisal they start afterwards of a marked paper is
//! not blind ([`seen_in_agreement`]). While they have an open blind appraisal
//! of a paper the files hold, the view does not open ([`withholding`]).
//!
//! A mark is a paper's reference as a file gives it: its identifiers and its
//! text's SHA-256. Two references are one paper by bmlib's `same_paper`. A
//! mark is never changed or removed.

use bmlib::db::{execute, fetch_all, Db, Value};
use bmlib::quality::agreement::{same_paper, Paper};
use bmlib::quality::appraisal_file::{PaperRef, TextRef};

use crate::export_map::paper_ref;
use crate::pico_store::{optional, text_of};
use crate::reviewers::ReviewerId;
use crate::store::{canonical_by_id, PaperId, StoreError};

/// `r` with only what a mark keeps, so two equal ones are one mark.
fn bare(r: &PaperRef) -> PaperRef {
    PaperRef {
        title: None,
        text: TextRef {
            converter_version: String::new(),
            sha256: r.text.sha256.clone(),
        },
        ..r.clone()
    }
}

/// Every mark of reviewer `reviewer`, as [`bare`] references.
fn marks(db: &mut dyn Db, reviewer: ReviewerId) -> Result<Vec<PaperRef>, StoreError> {
    fetch_all(
        db,
        "SELECT pmid, ppr, doi, pmc_id, text_sha256 FROM agreement_seen_marks
         WHERE reviewer_id = ? ORDER BY id",
        &[Value::from(reviewer)],
    )?
    .iter()
    .map(|r| {
        let id = |column| optional(r, column, text_of).map_err(StoreError::Corrupt);
        Ok(PaperRef {
            pmid: id("pmid")?,
            ppr: id("ppr")?,
            doi: id("doi")?,
            pmc_id: id("pmc_id")?,
            title: None,
            text: TextRef {
                converter_version: String::new(),
                sha256: r.get_str("text_sha256")?.to_string(),
            },
        })
    })
    .collect()
}

/// Those of `refs` that are no paper marked for reviewer `reviewer` yet.
pub fn unseen<'r>(
    db: &mut dyn Db,
    reviewer: ReviewerId,
    refs: &[&'r PaperRef],
) -> Result<Vec<&'r PaperRef>, StoreError> {
    let seen = marks(db, reviewer)?;
    Ok(refs
        .iter()
        .copied()
        .filter(|r| !seen.iter().any(|m| same_paper(m, r)))
        .collect())
}

/// Marks every paper of `refs` as seen in the agreement view by reviewer
/// `reviewer` now. Each distinct reference is kept once, also when an earlier
/// mark is of the same paper: it may carry an identifier that one lacks.
pub fn mark_seen(
    db: &mut dyn Db,
    reviewer: ReviewerId,
    refs: &[&PaperRef],
) -> Result<(), StoreError> {
    let mut held = marks(db, reviewer)?;
    let before = held.len();
    for r in refs.iter().map(|r| bare(r)) {
        if held.contains(&r) {
            continue;
        }
        execute(
            db,
            "INSERT INTO agreement_seen_marks (reviewer_id, pmid, ppr, doi, pmc_id, text_sha256)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                Value::from(reviewer),
                Value::from(r.pmid.clone()),
                Value::from(r.ppr.clone()),
                Value::from(r.doi.clone()),
                Value::from(r.pmc_id.clone()),
                Value::from(r.text.sha256.as_str()),
            ],
        )?;
        held.push(r);
    }
    if held.len() > before {
        log::info!(
            "reviewer {reviewer}: {} paper references marked as seen in the agreement view",
            held.len() - before
        );
    }
    Ok(())
}

/// `paper` on its canonical text `canonical_id`, as a file would refer to it.
fn reference(db: &mut dyn Db, paper: &PaperId, canonical_id: i64) -> Result<PaperRef, StoreError> {
    let text = canonical_by_id(db, paper, canonical_id)?.ok_or_else(|| {
        StoreError::NotFound(format!("text {canonical_id} of paper {}", paper.as_str()))
    })?;
    paper_ref(db, paper, &text.text)
}

/// Whether reviewer `reviewer` has seen `paper`, on its canonical text
/// `canonical_id`, in the agreement view: an appraisal they start is then not
/// blind.
pub fn seen_in_agreement(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
    reviewer: ReviewerId,
) -> Result<bool, StoreError> {
    let seen = marks(db, reviewer)?;
    if seen.is_empty() {
        return Ok(false);
    }
    let r = reference(db, paper, canonical_id)?;
    Ok(seen.iter().any(|m| same_paper(m, &r)))
}

/// The papers of `refs` of which reviewer `reviewer` has a blind appraisal
/// neither revealed nor set aside: the agreement view would show them other
/// people's answers before their own are given. Of the appraisal only its row
/// is read, so one with damaged answers counts too. Its paper's text must be
/// readable, since the text may be all that tells the paper: one that is not
/// is [`StoreError::Corrupt`] naming the paper.
pub fn withholding(
    db: &mut dyn Db,
    reviewer: ReviewerId,
    refs: &[&PaperRef],
) -> Result<Vec<Paper>, StoreError> {
    if refs.is_empty() {
        return Ok(Vec::new());
    }
    let open = fetch_all(
        db,
        "SELECT a.paper_id, a.canonical_id, p.title FROM evidence_appraisals a
         JOIN papers p ON p.id = a.paper_id
         WHERE a.reviewer_id = ? AND a.blind = 1 AND a.revealed_at IS NULL
           AND a.set_aside_at IS NULL
         ORDER BY a.id",
        &[Value::from(reviewer)],
    )?;
    let mut papers = Vec::new();
    for row in &open {
        let paper = PaperId(row.get_str("paper_id")?.to_string());
        let title = row.get_str("title")?;
        let r = reference(db, &paper, row.get_i64("canonical_id")?).map_err(|e| match e {
            StoreError::Corrupt(m) => StoreError::Corrupt(format!(
                "the text of “{title}”, which you have a blind appraisal open of: {m}"
            )),
            e => e,
        })?;
        if refs.iter().any(|x| same_paper(x, &r)) {
            papers.push(Paper {
                pmids: r.pmid.into_iter().collect(),
                pprs: r.ppr.into_iter().collect(),
                dois: r.doi.into_iter().collect(),
                pmc_ids: r.pmc_id.into_iter().collect(),
                title: r.title,
                texts: vec![r.text.sha256],
            });
        }
    }
    Ok(papers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appraisal_rows::appraisal;
    use crate::appraisal_store::{reveal_now, set_aside, start_appraisal};
    use crate::evidence_view::evidence_view;
    use crate::pico_store::tests::{paper_with_pmid, paper_with_text};
    use crate::reviewers::add_reviewer;
    use crate::reviewers::tests::me;
    use crate::store::open_memory_store;
    use rusqlite::Connection;

    /// A reference with these identifiers on a text with SHA-256 `sha`.
    fn paper(pmid: Option<&str>, doi: Option<&str>, sha: &str) -> PaperRef {
        PaperRef {
            pmid: pmid.map(str::to_string),
            ppr: None,
            doi: doi.map(str::to_string),
            pmc_id: None,
            title: Some("T".into()),
            text: TextRef {
                converter_version: "jats-8".into(),
                sha256: sha.into(),
            },
        }
    }

    /// How many marks are stored.
    fn stored(c: &mut Connection) -> usize {
        fetch_all(c, "SELECT id FROM agreement_seen_marks", &[])
            .unwrap()
            .len()
    }

    /// Whether appraisal `id` is stored as blind.
    fn is_blind(c: &mut Connection, id: i64) -> bool {
        appraisal(c, id).unwrap().unwrap().blind
    }

    /// Each distinct reference is kept once per reviewer. One that shares an
    /// identifier with a mark is no new paper, but is kept: it links another.
    #[test]
    fn a_reference_is_marked_once_per_reviewer() {
        let mut c = open_memory_store().unwrap();
        let a = me(&mut c);
        let b = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let by_pmid = paper(Some("1"), None, "s1");
        let linking = paper(Some("1"), Some("10.1/x"), "s2");
        let by_doi = paper(None, Some("10.1/x"), "s3");
        mark_seen(&mut c, a, &[&by_pmid, &by_pmid]).unwrap();
        mark_seen(&mut c, a, &[&by_pmid]).unwrap();
        assert_eq!(stored(&mut c), 1);
        let all = [&by_pmid, &linking, &by_doi];
        assert_eq!(unseen(&mut c, a, &all).unwrap(), [&by_doi]);
        assert_eq!(unseen(&mut c, b, &all).unwrap(), all);
        mark_seen(&mut c, a, &[&linking]).unwrap();
        assert_eq!(stored(&mut c), 2);
        assert!(unseen(&mut c, a, &all).unwrap().is_empty());
    }

    /// An appraisal started after the mark is not blind and the tab says why;
    /// another paper's, another reviewer's and one started before stay blind.
    #[test]
    fn an_appraisal_after_the_mark_is_not_blind() {
        let mut c = open_memory_store().unwrap();
        let a = me(&mut c);
        let b = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let (p, _) = paper_with_text(&mut c);
        let (other, _) = paper_with_pmid(&mut c, "2");
        let before = start_appraisal(&mut c, &p, a).unwrap();
        mark_seen(&mut c, a, &[&paper(Some("1"), None, "elsewhere")]).unwrap();
        assert!(is_blind(&mut c, before), "a stored appraisal never changes");
        let view = evidence_view(&mut c, &p, a).unwrap();
        assert!(view.seen_in_agreement && !view.any_shown);
        assert!(!evidence_view(&mut c, &p, b).unwrap().seen_in_agreement);
        set_aside(&mut c, before).unwrap();
        let after = start_appraisal(&mut c, &p, a).unwrap();
        assert!(!is_blind(&mut c, after));
        for (paper, who) in [(&other, a), (&p, b)] {
            let id = start_appraisal(&mut c, paper, who).unwrap();
            assert!(is_blind(&mut c, id));
        }
    }

    /// A paper with no identifier is known by its text alone.
    #[test]
    fn a_paper_without_identifiers_is_marked_by_its_text() {
        let mut c = open_memory_store().unwrap();
        let a = me(&mut c);
        let (p, cid) = paper_with_text(&mut c);
        execute(&mut c, "UPDATE papers SET pmid = NULL", &[]).unwrap();
        let sha = reference(&mut c, &p, cid).unwrap().text.sha256;
        mark_seen(&mut c, a, &[&paper(Some("9"), None, "other text")]).unwrap();
        assert!(!seen_in_agreement(&mut c, &p, cid, a).unwrap());
        mark_seen(&mut c, a, &[&paper(Some("8"), None, &sha)]).unwrap();
        assert!(seen_in_agreement(&mut c, &p, cid, a).unwrap());
    }

    /// A paper is known again by whichever identifier it has, on another text.
    #[test]
    fn a_mark_holds_every_identifier() {
        for (kind, id, column) in [
            ("pmid", "7", "pmid"),
            ("ppr", "PPR7", "pmid"),
            ("doi", "10.1/x", "doi"),
            ("pmc_id", "PMC7", "pmc_id"),
        ] {
            let mut c = open_memory_store().unwrap();
            let a = me(&mut c);
            let (p, cid) = paper_with_text(&mut c);
            execute(&mut c, "UPDATE papers SET pmid = NULL", &[]).unwrap();
            let sql = format!("UPDATE papers SET {column} = ?");
            execute(&mut c, &sql, &[Value::from(id)]).unwrap();
            let mut r = paper(None, None, "elsewhere");
            match kind {
                "pmid" => r.pmid = Some(id.into()),
                "ppr" => r.ppr = Some(id.into()),
                "doi" => r.doi = Some(id.into()),
                _ => r.pmc_id = Some(id.into()),
            }
            mark_seen(&mut c, a, &[&r]).unwrap();
            assert!(seen_in_agreement(&mut c, &p, cid, a).unwrap(), "{kind}");
            assert!(unseen(&mut c, a, &[&r]).unwrap().is_empty(), "{kind}");
        }
    }

    /// The PMIDs of the papers of `refs` that withhold the view from `who`.
    fn withheld(c: &mut Connection, who: ReviewerId, refs: &[&PaperRef]) -> Vec<String> {
        let papers = withholding(c, who, refs).unwrap();
        papers.into_iter().flat_map(|p| p.pmids).collect()
    }

    /// Only the reviewer's own blind appraisal, neither revealed nor set
    /// aside, of a paper among the references withholds the view.
    #[test]
    fn an_open_blind_appraisal_withholds() {
        let mut c = open_memory_store().unwrap();
        let a = me(&mut c);
        let b = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        let (p, _) = paper_with_text(&mut c);
        let held = paper(Some("1"), None, "elsewhere");
        let elsewhere = paper(Some("2"), None, "elsewhere");
        let first = start_appraisal(&mut c, &p, a).unwrap();
        assert_eq!(withheld(&mut c, a, &[&elsewhere, &held]), ["1"]);
        assert!(withheld(&mut c, a, &[&elsewhere]).is_empty());
        assert!(withheld(&mut c, b, &[&held]).is_empty());
        set_aside(&mut c, first).unwrap();
        assert!(withheld(&mut c, a, &[&held]).is_empty());
        let second = start_appraisal(&mut c, &p, a).unwrap();
        assert_eq!(withheld(&mut c, a, &[&held]), ["1"]);
        reveal_now(&mut c, second).unwrap();
        assert!(withheld(&mut c, a, &[&held]).is_empty());
    }

    /// An open blind appraisal the full reader refuses withholds too. One on
    /// a paper whose text cannot be read is an error that names the paper,
    /// unless there is nothing to compare it with.
    #[test]
    fn damage_never_opens_the_view() {
        let mut c = open_memory_store().unwrap();
        let a = me(&mut c);
        let (p, _) = paper_with_text(&mut c);
        let held = paper(Some("1"), None, "elsewhere");
        let id = start_appraisal(&mut c, &p, a).unwrap();
        let sql = "UPDATE evidence_appraisals SET design = 'renamed_design'";
        execute(&mut c, sql, &[]).unwrap();
        assert!(appraisal(&mut c, id).is_err());
        assert_eq!(withheld(&mut c, a, &[&held]), ["1"]);
        execute(
            &mut c,
            "UPDATE canonical_texts SET canonical_json = '{'",
            &[],
        )
        .unwrap();
        match withholding(&mut c, a, &[&held]) {
            Err(StoreError::Corrupt(m)) => assert!(m.contains("the text of “T”"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert!(withheld(&mut c, a, &[]).is_empty());
    }
}
