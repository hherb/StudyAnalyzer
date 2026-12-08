//! A paper's retraction status (design 2026-12-08, §5.3, §5.5): asking
//! Crossref and the record sources what is due, and the view the Overview
//! shows, decided by bmlib's `retraction_status` from the export's index, the
//! stored Crossref answer and the stored publication types each time it is
//! built. Nothing of the verdict is stored; its inputs are.

use std::sync::Arc;
use std::time::Duration;

use bmlib::db::Db;
use bmlib::publications::fetchers::registry::HttpClient;
use bmlib::publications::normalize_doi;
use bmlib::publications::retraction_status::{
    crossref_retraction_requests, parse_crossref_retraction_response, retraction_status,
    CrossrefResult, KindRole, RetractionEvidence, RetractionLookup, RetractionStatus,
};
use serde::Serialize;

use crate::config::{HTTP_RETRYABLE_CLIENT_ERRORS, HTTP_SERVER_ERROR_MIN};
use crate::overview::{category_position, AxisValue, RETRACTION_CATEGORIES};
use crate::retraction_store::{
    crossref_answer, publication_types, save_crossref, save_publication_types,
};
use crate::retraction_watch::Failed;
pub use crate::retraction_watch::LoadedExport;
use crate::retrieval::{failed_sources, split_pmid, FullTextSource};
use crate::retry::with_backoff;
use crate::store::{paper_identifiers, PaperId, StoreError};

/// The HTTP status of a successful Crossref answer.
const HTTP_OK: u16 = 200;

/// The Retraction Watch index as the app holds it this launch.
#[derive(Debug, Clone)]
pub enum IndexState {
    /// No copy built yet this launch (the download or the build is running).
    Waiting,
    /// No usable copy, and none can be downloaded without a contact email.
    NoEmail,
    /// No usable copy: why (the download failed, or every copy was refused).
    Unusable(String),
    /// A copy built and in use.
    Ready(Arc<LoadedExport>),
}

/// A lookup that did not answer about the paper, for the table (§5.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Unanswered {
    /// No usable Retraction Watch copy.
    NoCopy {
        /// Why.
        why: String,
    },
    /// The paper has no identifier the export can be searched by.
    NoIdentifier,
    /// A source's notice is of a kind bmlib cannot read.
    UnreadNotice {
        /// The source, in words.
        source: String,
    },
    /// The paper has no DOI, so Crossref cannot be asked.
    NoDoi,
    /// Crossref has not been asked yet.
    NotAsked,
    /// Crossref cannot be asked: no contact email is set.
    NoEmail,
    /// Crossref could not be reached or its answer could not be read.
    CrossrefUnreachable {
        /// Why.
        why: String,
    },
    /// Crossref does not know the paper's DOI.
    CrossrefNotKnown,
    /// The record's publication types (PubMed's *Retracted Publication*
    /// label) have not been looked up yet; the next check asks again.
    LabelNotLookedUp,
}

/// Where the paper's retraction status stands.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RetractionState {
    /// No index is built yet this launch: no verdict at all (§5.5).
    Waiting,
    /// No index, and no contact email to download one with.
    NoEmail,
    /// bmlib's verdict.
    Judged {
        /// `retracted`, `concern`, `clear` or `unchecked`.
        status: String,
        /// The notice it rests on, if any.
        deciding: Option<RetractionEvidence>,
        /// Each lookup that did not answer.
        unanswered: Vec<Unanswered>,
    },
}

/// The paper's retraction status as the Overview shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RetractionView {
    /// Its value on the retraction axis: a category, or a gap (unchecked,
    /// or no verdict yet).
    pub value: AxisValue,
    /// Where it stands.
    pub state: RetractionState,
    /// The download day of the Retraction Watch copy it used.
    pub data_as_of: Option<String>,
    /// Whether [`check_paper`] has something to ask (and a contact email is
    /// set): Crossref's answer is missing, not fresh or no longer readable,
    /// or the record's types were never looked up for a paper with a PMID
    /// or DOI.
    pub check_due: bool,
}

/// The paper's DOI; its PMID when it is one (a preprint accession is not);
/// and whether it has any PMID or DOI at all (a preprint accession counts),
/// which decides whether its record is looked up.
fn doi_and_pmid(
    db: &mut dyn Db,
    paper: &PaperId,
) -> Result<(Option<String>, Option<String>, bool), StoreError> {
    let ids = paper_identifiers(db, paper)?;
    let pmid = split_pmid(&ids).0.map(str::to_string);
    let identified = ids.pmid.is_some() || ids.doi.is_some();
    Ok((ids.doi, pmid, identified))
}

/// `paper`'s retraction status with the index as `index` holds it (§5.3,
/// §5.5): bmlib's verdict from the export, the stored Crossref answer and
/// the stored publication types. While no index is built there is no
/// verdict at all; *unchecked* is a gap on the axis. Without a contact
/// email (`email_set` false) no check is due, since it would be refused.
/// While the types of a paper with a PMID or DOI were never looked up, the
/// label is unanswered, and *clear* is withheld (unchecked): only the label
/// may be what retracts it.
///
/// # Errors
///
/// A database failure, or stored rows this code did not write.
pub fn retraction_view(
    db: &mut dyn Db,
    paper: &PaperId,
    index: &IndexState,
    email_set: bool,
) -> Result<RetractionView, StoreError> {
    let (doi, pmid, identified) = doi_and_pmid(db, paper)?;
    let stored = match &doi {
        Some(d) => crossref_answer(db, paper, d)?,
        None => None,
    };
    let types = publication_types(db, paper)?;
    let fresh = stored.as_ref().is_some_and(|s| s.fresh);
    let crossref = match (&doi, stored) {
        (Some(d), Some(s)) => Some(match s.answer {
            Ok((status, body)) => crossref_result(status, &body, d),
            Err(why) => CrossrefResult::Unreachable { reason: why },
        }),
        _ => None,
    };
    // An answer stored fresh but no longer readable (bmlib's parsing changed) is asked again.
    let readable = !matches!(crossref, Some(CrossrefResult::Unreachable { .. }));
    let label_missing = types.is_none() && identified;
    let check_due = email_set && ((doi.is_some() && !(fresh && readable)) || label_missing);
    let gap = |state| RetractionView {
        value: AxisValue::NotAssessed,
        state,
        data_as_of: None,
        check_due,
    };
    let (export, data_as_of) = match index {
        IndexState::Waiting => return Ok(gap(RetractionState::Waiting)),
        IndexState::NoEmail => return Ok(gap(RetractionState::NoEmail)),
        IndexState::Unusable(_) => (None, None),
        IndexState::Ready(l) => (
            l.index.lookup(doi.as_deref(), pmid.as_deref()),
            Some(l.index.data_as_of().to_string()),
        ),
    };
    let verdict = retraction_status(
        doi.as_deref(),
        export.as_deref(),
        crossref.as_ref(),
        &types.unwrap_or_default(),
    );
    let mut unanswered: Vec<Unanswered> = verdict
        .unanswered
        .iter()
        .map(|lookup| match lookup {
            RetractionLookup::RetractionWatchExport => match (index, &export) {
                (IndexState::Unusable(why), _) => Unanswered::NoCopy { why: why.clone() },
                (_, None) => Unanswered::NoIdentifier,
                (_, Some(_)) => Unanswered::UnreadNotice {
                    source: "Retraction Watch".into(),
                },
            },
            RetractionLookup::Crossref => match (&doi, &crossref) {
                (None, _) => Unanswered::NoDoi,
                (_, None) if !email_set => Unanswered::NoEmail,
                (_, None) => Unanswered::NotAsked,
                (_, Some(CrossrefResult::Unreachable { reason })) => {
                    Unanswered::CrossrefUnreachable {
                        why: reason.clone(),
                    }
                }
                (_, Some(CrossrefResult::NotKnown)) => Unanswered::CrossrefNotKnown,
                (_, Some(CrossrefResult::Served { evidence, .. })) => {
                    if evidence.iter().any(|e| e.kind.role() == KindRole::Unread) {
                        Unanswered::UnreadNotice {
                            source: "Crossref".into(),
                        }
                    } else {
                        // Served for another DOI than the paper's (#508).
                        Unanswered::CrossrefNotKnown
                    }
                }
            },
        })
        .collect();
    let mut status = match verdict.status {
        RetractionStatus::Retracted => "retracted",
        RetractionStatus::Concern => "concern",
        RetractionStatus::Clear => "clear",
        RetractionStatus::Unchecked => "unchecked",
    };
    if label_missing && status != "retracted" {
        unanswered.push(Unanswered::LabelNotLookedUp);
        if status == "clear" {
            status = "unchecked";
        }
    }
    // Found by name, so the category list's order cannot misplace a verdict.
    let rank = RETRACTION_CATEGORIES.iter().position(|c| *c == status);
    Ok(RetractionView {
        value: rank.map_or(AxisValue::NotAssessed, |i| AxisValue::Category {
            value: RETRACTION_CATEGORIES[i].into(),
            position: category_position(i, RETRACTION_CATEGORIES.len()),
        }),
        state: RetractionState::Judged {
            status: status.into(),
            deciding: verdict.deciding,
            unanswered,
        },
        data_as_of,
        check_due,
    })
}

/// Crossref's stored answer (`status`, `body`) read for `doi`; an answer
/// that names nothing for it is unreachable, never *not known* by mistake.
fn crossref_result(status: u16, body: &[u8], doi: &str) -> CrossrefResult {
    let mut parsed = parse_crossref_retraction_response(status, body, &[doi]);
    normalize_doi(Some(doi))
        .and_then(|d| parsed.remove(&d))
        .unwrap_or_else(|| CrossrefResult::Unreachable {
            reason: format!("Crossref's answer says nothing about {doi}"),
        })
}

/// Asks what is due about `paper` and stores the answers (§5.3): Crossref,
/// when its answer for the paper's DOI is missing or not fresh; and the
/// record sources, for the publication types, when none are stored and the
/// paper has a PMID or DOI. Network failures are retried (`attempts`,
/// `base_delay`), then stored as failures in words (Crossref) or left for
/// the next check (the record: types from a lookup a source did not answer
/// are not stored, and why is returned for the user). A lookup bmlib
/// refuses is not retried and is stored as no types, so it settles.
/// `email` is Crossref's `mailto`.
///
/// # Errors
///
/// A database failure; every network failure is stored or returned instead.
pub fn check_paper(
    db: &mut dyn Db,
    paper: &PaperId,
    source: &dyn FullTextSource,
    http: &dyn HttpClient,
    email: &str,
    attempts: u32,
    base_delay: Duration,
) -> Result<Option<String>, StoreError> {
    let ids = paper_identifiers(db, paper)?;
    if let Some(doi) = &ids.doi {
        // As in the view: a fresh answer that no longer reads is asked again.
        let current = crossref_answer(db, paper, doi)?.is_some_and(|s| {
            s.fresh
                && s.answer.as_ref().is_ok_and(|(status, body)| {
                    !matches!(
                        crossref_result(*status, body, doi),
                        CrossrefResult::Unreachable { .. }
                    )
                })
        });
        if !current {
            let answer = ask_crossref(http, doi, email, attempts, base_delay);
            match &answer {
                Ok(_) => log::info!("paper {}: Crossref answered for {doi}", paper.as_str()),
                Err(why) => log::warn!("paper {}: Crossref, {doi}: {why}", paper.as_str()),
            }
            save_crossref(
                db,
                paper,
                doi,
                answer
                    .as_ref()
                    .map(|b| (HTTP_OK, b.as_slice()))
                    .map_err(String::as_str),
            )?;
        }
    }
    if publication_types(db, paper)?.is_none() && (ids.pmid.is_some() || ids.doi.is_some()) {
        let looked = with_backoff(
            attempts,
            base_delay,
            |f: &Failed| f.retryable,
            || match source.lookup(&ids) {
                Ok(l) => match failed_sources(&l) {
                    Some(failed) => Err(Failed {
                        why: format!("record sources unreachable: {failed}"),
                        retryable: true,
                    }),
                    None => Ok(l),
                },
                Err(e) => Err(Failed {
                    why: format!("record lookup refused: {e}"),
                    retryable: false,
                }),
            },
        );
        match looked {
            Ok(l) => {
                let types = l.record.map(|r| r.publication_types).unwrap_or_default();
                save_publication_types(db, paper, &types)?;
            }
            Err(Failed {
                why,
                retryable: false,
            }) => {
                log::warn!(
                    "paper {}: its record cannot be looked up ({why}); stored as no types",
                    paper.as_str()
                );
                save_publication_types(db, paper, &[])?;
            }
            Err(Failed { why, .. }) => {
                log::warn!(
                    "paper {}: its publication types were not looked up ({why}); asked again at the next check",
                    paper.as_str()
                );
                return Ok(Some(format!(
                    "PubMed's label could not be looked up: {why}"
                )));
            }
        }
    }
    Ok(None)
}

/// Crossref's answer about `doi`, as its body: retried on a transport
/// failure, a 408, a 429 or a server error; a body that names nothing
/// readable about `doi` is a failure too, so only a real answer is stored.
fn ask_crossref(
    http: &dyn HttpClient,
    doi: &str,
    email: &str,
    attempts: u32,
    base_delay: Duration,
) -> Result<Vec<u8>, String> {
    let requests = crossref_retraction_requests(&[doi], Some(email));
    let Some(batch) = requests.batches.first() else {
        return Err(format!(
            "this DOI cannot be sent to Crossref ({})",
            requests.unsendable.join(", ")
        ));
    };
    let response = with_backoff(
        attempts,
        base_delay,
        |e: &Failed| e.retryable,
        || match http.get(&batch.url) {
            Err(e) => Err(Failed {
                why: format!("Crossref could not be reached ({e})"),
                retryable: true,
            }),
            Ok(r) if r.status != HTTP_OK => Err(Failed {
                why: format!("Crossref answered HTTP {}", r.status),
                retryable: r.status >= HTTP_SERVER_ERROR_MIN
                    || HTTP_RETRYABLE_CLIENT_ERRORS.contains(&r.status),
            }),
            Ok(r) => Ok(r),
        },
    )
    .map_err(|e| e.why)?;
    match crossref_result(response.status, &response.body, doi) {
        CrossrefResult::Unreachable { reason } => Err(reason),
        _ => Ok(response.body),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identifiers::Identifiers;
    use crate::retraction_store::{save_crossref, save_publication_types};
    use crate::retrieval::{no_record, FullTextSource};
    use crate::store::{create_paper, open_memory_store, PaperId};
    use bmlib::db::execute;
    use bmlib::fulltext::models::FullTextResult;
    use bmlib::fulltext::service::{FullTextError, FullTextRequest};
    use bmlib::library::ExportCopy;
    use bmlib::publications::fetchers::registry::{FetchError, HttpClient, HttpResponse};
    use bmlib::publications::lookup::{LookupError, RecordLookup, SourceOutcome, SourceReport};
    use bmlib::publications::retraction_status::{RetractionIndex, RetractionSource};
    use bmlib::publications::FetchedRecord;
    use rusqlite::Connection;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// The export's columns, as bmlib's index reads them.
    const HEADER: &str = "Record ID,Title,RetractionDate,RetractionDOI,OriginalPaperDOI,OriginalPaperPubMedID,RetractionNature\n";

    /// An index of the export of 2026-12-01 retracting paper `10.9/p0`
    /// (PMID 1000) on 2021-03-04.
    fn ready() -> IndexState {
        let csv = format!("{HEADER}1,T,3/4/2021 0:00,10.9/n0,10.9/p0,1000,Retraction\n");
        let index = RetractionIndex::build(csv.as_bytes(), "2026-12-01")
            .unwrap()
            .index;
        IndexState::Ready(Arc::new(LoadedExport {
            index,
            copy: ExportCopy {
                name: "export-2026-12-01-000000000000.csv".into(),
                downloaded_on: "2026-12-01".into(),
                digest_prefix: "000000000000".into(),
                size: 1,
                not_downloaded: false,
            },
            sha256: "0".repeat(64),
            from_library: false,
        }))
    }

    /// A store and a paper with `pmid` and `doi`.
    fn paper(pmid: Option<&str>, doi: Option<&str>) -> (Connection, PaperId) {
        let mut db = open_memory_store().unwrap();
        let ids = Identifiers {
            pmid: pmid.map(String::from),
            doi: doi.map(String::from),
            pmc_id: None,
        };
        let p = create_paper(&mut db, &ids, None).unwrap();
        (db, p)
    }

    /// Crossref's answer serving `doi` with no relations.
    fn served(doi: &str) -> Vec<u8> {
        format!(r#"{{"message":{{"items":[{{"DOI":"{doi}"}}]}}}}"#).into_bytes()
    }

    /// Crossref's answer knowing none of the DOIs asked.
    const NOT_KNOWN: &[u8] = br#"{"message":{"items":[]}}"#;

    /// The view, unwrapped.
    fn view(db: &mut Connection, p: &PaperId, index: &IndexState) -> RetractionView {
        retraction_view(db, p, index, true).unwrap()
    }

    /// The verdict's status and unanswered lookups.
    fn judged(v: &RetractionView) -> (&str, &[Unanswered]) {
        match &v.state {
            RetractionState::Judged {
                status, unanswered, ..
            } => (status.as_str(), unanswered.as_slice()),
            other => panic!("not judged: {other:?}"),
        }
    }

    /// While no index is built there is no verdict at all, even with
    /// Crossref's answer stored.
    #[test]
    fn waiting_gives_no_verdict() {
        let (mut db, p) = paper(Some("1000"), Some("10.9/p0"));
        save_crossref(&mut db, &p, "10.9/p0", Ok((200, &served("10.9/p0")))).unwrap();
        let v = view(&mut db, &p, &IndexState::Waiting);
        assert_eq!(v.state, RetractionState::Waiting);
        assert_eq!(v.value, AxisValue::NotAssessed);
        let v = view(&mut db, &p, &IndexState::NoEmail);
        assert_eq!(v.state, RetractionState::NoEmail);
        assert_eq!(v.value, AxisValue::NotAssessed);
    }

    /// The export's notice retracts the paper, worst on the axis, and the
    /// view names it and the data's date.
    #[test]
    fn a_retraction_in_the_export_is_retracted() {
        let (mut db, p) = paper(Some("1000"), Some("10.9/p0"));
        save_crossref(&mut db, &p, "10.9/p0", Ok((200, &served("10.9/p0")))).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(judged(&v).0, "retracted");
        assert_eq!(
            v.value,
            AxisValue::Category {
                value: "retracted".into(),
                position: 1.0 / 3.0
            }
        );
        let RetractionState::Judged { deciding, .. } = &v.state else {
            unreachable!()
        };
        let d = deciding.as_ref().unwrap();
        assert_eq!(d.source, RetractionSource::RetractionWatchExport);
        assert_eq!(d.date.as_deref(), Some("2021-03-04"));
        assert_eq!(v.data_as_of.as_deref(), Some("2026-12-01"));
    }

    /// Without a contact email no check is due (it would be refused) and
    /// the unasked Crossref lookup says why.
    #[test]
    fn no_check_is_due_without_an_email() {
        let (mut db, p) = paper(Some("5"), Some("10.9/zz"));
        let v = retraction_view(&mut db, &p, &ready(), false).unwrap();
        assert_eq!(
            judged(&v),
            (
                "unchecked",
                &[Unanswered::NoEmail, Unanswered::LabelNotLookedUp][..]
            )
        );
        assert!(!v.check_due);
        let v = retraction_view(&mut db, &p, &IndexState::NoEmail, false).unwrap();
        assert!(!v.check_due);
    }

    /// Clear needs the export consulted and Crossref's answer for the DOI;
    /// without Crossref's it is unchecked, a gap, and a check is due.
    #[test]
    fn clear_needs_both_lookups() {
        let (mut db, p) = paper(Some("5"), Some("10.9/zz"));
        save_publication_types(&mut db, &p, &[]).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(judged(&v), ("unchecked", &[Unanswered::NotAsked][..]));
        assert_eq!(v.value, AxisValue::NotAssessed);
        assert!(v.check_due);
        save_crossref(&mut db, &p, "10.9/zz", Ok((200, &served("10.9/zz")))).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(judged(&v), ("clear", &[][..]));
        assert_eq!(
            v.value,
            AxisValue::Category {
                value: "clear".into(),
                position: 1.0
            }
        );
        assert!(!v.check_due);
    }

    /// Each lookup that did not answer is named for the table.
    #[test]
    fn unanswered_in_words() {
        let (mut db, p) = paper(Some("5"), None);
        let v = view(&mut db, &p, &ready());
        assert_eq!(
            judged(&v).1,
            &[Unanswered::NoDoi, Unanswered::LabelNotLookedUp]
        );
        assert!(v.check_due, "a PMID and no types: the record is looked up");
        save_publication_types(&mut db, &p, &[]).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(judged(&v).1, &[Unanswered::NoDoi]);
        assert!(!v.check_due);

        let (mut db, p) = paper(None, Some("10.9/zz"));
        save_publication_types(&mut db, &p, &[]).unwrap();
        save_crossref(&mut db, &p, "10.9/zz", Err("timed out")).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(
            judged(&v).1,
            &[Unanswered::CrossrefUnreachable {
                why: "timed out".into()
            }]
        );
        save_crossref(&mut db, &p, "10.9/zz", Ok((200, NOT_KNOWN))).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(judged(&v).1, &[Unanswered::CrossrefNotKnown]);
        let v = view(&mut db, &p, &IndexState::Unusable("x".into()));
        assert_eq!(
            judged(&v).1,
            &[
                Unanswered::NoCopy { why: "x".into() },
                Unanswered::CrossrefNotKnown
            ]
        );
    }

    /// While the label was never looked up, a paper the export and Crossref
    /// clear is unchecked, with the label unanswered and a check due.
    #[test]
    fn clear_waits_for_the_label() {
        let (mut db, p) = paper(Some("5"), Some("10.9/zz"));
        save_crossref(&mut db, &p, "10.9/zz", Ok((200, &served("10.9/zz")))).unwrap();
        let v = view(&mut db, &p, &ready());
        assert_eq!(
            judged(&v),
            ("unchecked", &[Unanswered::LabelNotLookedUp][..])
        );
        assert_eq!(v.value, AxisValue::NotAssessed);
        assert!(v.check_due);
    }

    /// A paper with no PMID or DOI (a file or a paste) has no record to
    /// look up: no label is missing, and no check is due.
    #[test]
    fn no_identifier_no_check() {
        let (mut db, p) = paper(None, None);
        let v = view(&mut db, &p, &ready());
        assert_eq!(
            judged(&v),
            (
                "unchecked",
                &[Unanswered::NoIdentifier, Unanswered::NoDoi][..]
            )
        );
        assert!(!v.check_due);
    }

    /// A fresh answer that no longer reads as one is unreachable, and asked
    /// again by the view's check and by `check_paper`.
    #[test]
    fn an_unreadable_fresh_answer_is_due() {
        let (mut db, p) = paper(None, Some("10.9/zz"));
        save_publication_types(&mut db, &p, &[]).unwrap();
        save_crossref(&mut db, &p, "10.9/zz", Ok((200, b"<html>"))).unwrap();
        let v = view(&mut db, &p, &ready());
        assert!(matches!(
            judged(&v).1,
            [Unanswered::CrossrefUnreachable { .. }]
        ));
        assert!(v.check_due);
        let h = Crossref::new(200, served("10.9/zz"));
        check(&mut db, &p, &Source::with_types(&[]), &h);
        assert_eq!(h.calls.load(Ordering::SeqCst), 1);
        assert_eq!(judged(&view(&mut db, &p, &ready())).0, "clear");
    }

    /// PubMed's label alone retracts a paper the other sources clear.
    #[test]
    fn the_label_retracts() {
        let (mut db, p) = paper(Some("5"), Some("10.9/zz"));
        save_crossref(&mut db, &p, "10.9/zz", Ok((200, &served("10.9/zz")))).unwrap();
        save_publication_types(&mut db, &p, &["Retracted Publication".into()]).unwrap();
        assert_eq!(judged(&view(&mut db, &p, &ready())).0, "retracted");
    }

    /// A record source answering with `types`, with PubMed unreached, or
    /// refusing the lookup.
    struct Source {
        lookup: RecordLookup,
        refuse: bool,
        calls: AtomicUsize,
    }

    impl Source {
        fn with_types(types: &[&str]) -> Self {
            let mut record = FetchedRecord::new("A trial", "pubmed");
            record.publication_types = types.iter().map(|t| t.to_string()).collect();
            Source {
                lookup: RecordLookup {
                    record: Some(record),
                    ..no_record()
                },
                refuse: false,
                calls: AtomicUsize::new(0),
            }
        }

        fn unreached() -> Self {
            let mut s = Source::with_types(&["Journal Article"]);
            s.lookup.pubmed = SourceReport {
                outcome: SourceOutcome::RequestFailed,
                message: "timed out".into(),
            };
            s
        }

        fn refused() -> Self {
            Source {
                refuse: true,
                ..Source::with_types(&[])
            }
        }
    }

    impl FullTextSource for Source {
        fn lookup(&self, _ids: &Identifiers) -> Result<RecordLookup, LookupError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.refuse {
                return Err(LookupError::NoIdentifier);
            }
            Ok(self.lookup.clone())
        }

        fn fetch(&self, _request: &FullTextRequest) -> Result<FullTextResult, FullTextError> {
            panic!("no full text is fetched for a retraction check");
        }
    }

    /// Crossref answering `status` and `body`, counting.
    struct Crossref {
        status: u16,
        body: Vec<u8>,
        calls: AtomicUsize,
    }

    impl Crossref {
        fn new(status: u16, body: Vec<u8>) -> Self {
            Crossref {
                status,
                body,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl HttpClient for Crossref {
        fn get(&self, url: &str) -> Result<HttpResponse, FetchError> {
            assert!(url.contains("api.crossref.org"), "{url}");
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(HttpResponse::from_bytes(self.status, self.body.clone()))
        }
    }

    /// Checks `p` with no waits between retries.
    fn check(db: &mut Connection, p: &PaperId, s: &Source, h: &Crossref) -> Option<String> {
        check_paper(db, p, s, h, "a@b.org", 2, Duration::ZERO).unwrap()
    }

    /// Only what is due is asked: nothing with a fresh answer and stored
    /// types; Crossref again once its answer is old; the record once when
    /// no types are stored; and types are not stored from a lookup that a
    /// source did not answer.
    #[test]
    fn check_paper_asks_only_what_is_due() {
        let (mut db, p) = paper(Some("5"), Some("10.9/zz"));
        let s = Source::with_types(&["Journal Article", "Retracted Publication"]);
        let h = Crossref::new(200, served("10.9/zz"));
        check(&mut db, &p, &s, &h);
        assert_eq!(
            (
                s.calls.load(Ordering::SeqCst),
                h.calls.load(Ordering::SeqCst)
            ),
            (1, 1)
        );
        assert_eq!(
            crate::retraction_store::publication_types(&mut db, &p).unwrap(),
            Some(vec![
                "Journal Article".into(),
                "Retracted Publication".into()
            ])
        );
        check(&mut db, &p, &s, &h);
        assert_eq!(
            (
                s.calls.load(Ordering::SeqCst),
                h.calls.load(Ordering::SeqCst)
            ),
            (1, 1)
        );
        execute(
            &mut db,
            "UPDATE crossref_checks SET asked_at = datetime('now', '-8 days')",
            &[],
        )
        .unwrap();
        check(&mut db, &p, &s, &h);
        assert_eq!(h.calls.load(Ordering::SeqCst), 2);

        let (mut db, p) = paper(Some("5"), None);
        let s = Source::unreached();
        let why = check(&mut db, &p, &s, &Crossref::new(200, vec![])).unwrap();
        assert!(why.contains("PubMed's label"), "{why}");
        assert_eq!(s.calls.load(Ordering::SeqCst), 2, "retried once");
        assert_eq!(
            crate::retraction_store::publication_types(&mut db, &p).unwrap(),
            None
        );

        let (mut db, p) = paper(Some("5"), None);
        let s = Source::refused();
        assert_eq!(check(&mut db, &p, &s, &Crossref::new(200, vec![])), None);
        assert_eq!(
            s.calls.load(Ordering::SeqCst),
            1,
            "a refusal is not retried"
        );
        assert_eq!(
            crate::retraction_store::publication_types(&mut db, &p).unwrap(),
            Some(vec![]),
            "a refusal settles"
        );
    }

    /// A server error is retried, then stored as a failure in words, never
    /// as an answer; so is an answer Crossref sent that cannot be read.
    #[test]
    fn a_failed_check_is_stored_as_a_failure() {
        let (mut db, p) = paper(None, Some("10.9/zz"));
        save_publication_types(&mut db, &p, &[]).unwrap();
        let h = Crossref::new(503, vec![]);
        check(&mut db, &p, &Source::with_types(&[]), &h);
        assert_eq!(h.calls.load(Ordering::SeqCst), 2);
        let stored = crate::retraction_store::crossref_answer(&mut db, &p, "10.9/zz")
            .unwrap()
            .unwrap();
        assert!(!stored.fresh);
        assert!(stored.answer.unwrap_err().contains("503"));
        check(
            &mut db,
            &p,
            &Source::with_types(&[]),
            &Crossref::new(200, b"<html>".to_vec()),
        );
        let stored = crate::retraction_store::crossref_answer(&mut db, &p, "10.9/zz")
            .unwrap()
            .unwrap();
        assert!(stored.answer.is_err());
    }
}
