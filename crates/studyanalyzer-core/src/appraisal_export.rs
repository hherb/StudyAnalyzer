//! A reviewer's export of their appraisals (design 2026-12-04, §7): what it
//! holds, what changed since their last one, and the record of each export.
//! The records are made by [`crate::export_map`] and the bytes by bmlib's
//! writer; nothing here builds the file's JSON or touches a file.
//!
//! An export holds, of one reviewer: every appraisal they confirmed; every
//! run paired with one of those that is revealed (so nobody reads the
//! machine's answers in their own file before the reveal); and every unpaired
//! run they were shown. An incremental export holds only the records that
//! are new or whose exported form changed since the reviewer's last recorded
//! export, told by a digest of each record.
//!
//! [`own_record_set`] gives the same records to the agreement view (design
//! 2026-12-28, §7), with no consent, no file and no record of an export.

use std::collections::BTreeMap;

use bmlib::db::{execute, fetch_all, fetch_one, transaction_with, Db, DbError, Value};
use bmlib::library::sha256_hex;
use bmlib::quality::agreement::RecordSet;
use bmlib::quality::appraisal_file as file;
use serde::Serialize;
use uuid::Uuid;

use crate::config::{bmlib_rev, APP_NAME, CONSENT_FIRST, CONSENT_VERSION};
use crate::export_map::{appraisal_record, expertise_of, run_record, utc};
use crate::reviewers::{reviewer, Reviewer, ReviewerId};
use crate::store::{last_id, StoreError};

/// How `evidence_export_records.record` names an appraisal.
const RECORD_APPRAISAL: &str = "appraisal";
/// How `evidence_export_records.record` names a machine run.
const RECORD_RUN: &str = "run";
/// How `evidence_exports.kind` names an export of what changed.
const KIND_INCREMENTAL: &str = "incremental";
/// How `evidence_exports.kind` names an export of everything.
const KIND_FULL: &str = "full";

/// One record an export holds: what [`record_export`] remembers of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedRecord {
    /// `appraisal` or `run`.
    pub record: &'static str,
    /// The record's UUID.
    pub uuid: String,
    /// The SHA-256 of the record as it was exported.
    pub digest: String,
}

/// An export built and not yet written: the file's bytes, and what to
/// record once they are on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingExport {
    /// The reviewer whose export it is.
    pub reviewer_id: ReviewerId,
    /// The file, as bmlib's writer made it.
    pub bytes: Vec<u8>,
    /// The export's own UUID.
    pub uuid: String,
    /// Whether it holds everything (*Export all*), not only what changed.
    pub full: bool,
    /// When it was built (`YYYY-MM-DDTHH:MM:SSZ`), as the file says.
    pub exported_at: String,
    /// Every record in it.
    pub records: Vec<ExportedRecord>,
    /// How many appraisals it holds.
    pub appraisals: usize,
    /// How many machine runs it holds.
    pub runs: usize,
    /// How many answers were left out because the rules no longer allow them
    /// ([`crate::export_map::appraisal_record`]).
    pub left_out: usize,
}

/// What [`build_export`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Built {
    /// There is nothing to send; `last` is the `exported_at` (the time it
    /// was built) of the reviewer's latest recorded export, `None` when they
    /// have none.
    Nothing {
        /// The latest recorded export's `exported_at` (`YYYY-MM-DDTHH:MM:SSZ`).
        last: Option<String>,
    },
    /// A file to write, then to record with [`record_export`].
    File(PendingExport),
}

/// The SHA-256 of `record` as JSON: it changes exactly when the record's
/// exported form does (also when a re-pinned bmlib writes it differently;
/// the record is then sent again, and a later copy replaces an earlier one).
fn digest_of<T: Serialize>(record: &T) -> Result<String, StoreError> {
    let json = serde_json::to_vec(record)
        .map_err(|e| StoreError::Corrupt(format!("a record could not be digested: {e}")))?;
    Ok(sha256_hex(&json))
}

/// The digest each record had in the latest of `reviewer`'s recorded exports
/// that held it, by record kind and UUID.
fn sent_digests(
    db: &mut dyn Db,
    reviewer: ReviewerId,
) -> Result<BTreeMap<(String, String), String>, StoreError> {
    let rows = fetch_all(
        db,
        "SELECT r.record, r.uuid, r.digest FROM evidence_export_records r
         JOIN evidence_exports e ON e.id = r.export_id
         WHERE e.reviewer_id = ? ORDER BY e.id",
        &[Value::from(reviewer)],
    )?;
    let mut sent = BTreeMap::new();
    for r in &rows {
        // A later export's digest replaces an earlier one's.
        sent.insert(
            (
                r.get_str("record")?.to_string(),
                r.get_str("uuid")?.to_string(),
            ),
            r.get_str("digest")?.to_string(),
        );
    }
    Ok(sent)
}

/// The records `sql` selects for `reviewer` (bound to every `?`), in its order:
/// each `id`, and the `title` of its paper.
fn ids(
    db: &mut dyn Db,
    sql: &str,
    reviewer: ReviewerId,
    binds: usize,
) -> Result<Vec<(i64, String)>, StoreError> {
    let params = vec![Value::from(reviewer); binds];
    fetch_all(db, sql, &params)?
        .iter()
        .map(|r| Ok((r.get_i64("id")?, r.get_str("title")?.to_string())))
        .collect()
}

/// A record in words that name its paper: `what` it is and the paper's `title`.
fn record_of(what: &str, title: &str) -> String {
    format!("the {what} of “{title}”")
}

/// `e`, raised reading a stored record, as [`StoreError::Corrupt`] naming the
/// record ([`record_of`]) when it is damage; any other error as it is.
fn named_record(e: StoreError, what: &str, title: &str) -> StoreError {
    let why = match e {
        StoreError::Corrupt(why) | StoreError::Db(DbError::Column(why)) => why,
        e => return e,
    };
    StoreError::Corrupt(format!("{why} ({})", record_of(what, title)))
}

/// Every record a reviewer's *Export all* holds (the module's rules).
struct Records {
    /// Their confirmed appraisals, each with how many of its answers were
    /// left out because the rules no longer allow them.
    appraisals: Vec<(file::Appraisal, usize)>,
    /// The machine runs that go with them.
    runs: Vec<file::MachineRun>,
}

/// Reads [`Records`] of `reviewer_id`; the caller holds the transaction. A
/// stored record the file cannot hold is [`StoreError::Corrupt`] naming it and
/// its paper.
fn reviewer_records(tx: &mut dyn Db, reviewer_id: ReviewerId) -> Result<Records, StoreError> {
    let appraisal_ids = ids(
        tx,
        "SELECT a.id, p.title FROM evidence_appraisals a
         JOIN papers p ON p.id = a.paper_id
         WHERE a.reviewer_id = ? AND a.confirmed_at IS NOT NULL ORDER BY a.id",
        reviewer_id,
        1,
    )?;
    let run_ids = ids(
        tx,
        "SELECT r.id, p.title FROM evidence_runs r
         JOIN papers p ON p.id = r.paper_id
         WHERE r.appraisal_id IN (SELECT a.id FROM evidence_appraisals a
                                  WHERE a.reviewer_id = ? AND a.confirmed_at IS NOT NULL
                                    AND a.revealed_at IS NOT NULL)
            OR (r.appraisal_id IS NULL
                AND EXISTS (SELECT 1 FROM evidence_shown_marks m
                            WHERE m.run_id = r.id AND m.reviewer_id = ?))
         ORDER BY r.id",
        reviewer_id,
        2,
    )?;
    let mut held = Records {
        appraisals: Vec::new(),
        runs: Vec::new(),
    };
    for (id, title) in appraisal_ids {
        let record = appraisal_record(tx, id);
        held.appraisals
            .push(record.map_err(|e| named_record(e, "appraisal", &title))?);
    }
    for (id, title) in run_ids {
        let record = run_record(tx, id);
        held.runs
            .push(record.map_err(|e| named_record(e, "machine run", &title))?);
    }
    Ok(held)
}

/// The time now, as a file writes it (`YYYY-MM-DDTHH:MM:SSZ`).
fn now(tx: &mut dyn Db) -> Result<String, StoreError> {
    Ok(fetch_one(tx, "SELECT datetime('now') AS now", &[])?
        .ok_or_else(|| StoreError::Corrupt("SQLite gave no time".into()))?
        .get_str("now")
        .map(utc)?)
}

/// The appraisal file of `who` with these records; `export` is its UUID, its
/// kind and its time. The name is in it only when `consent` includes it.
fn file_of(
    who: &Reviewer,
    consent: file::Consent,
    (uuid, kind, exported_at): (&str, file::ExportKind, &str),
    appraisals: Vec<file::Appraisal>,
    machine_runs: Vec<file::MachineRun>,
) -> Result<file::AppraisalFile, StoreError> {
    Ok(file::AppraisalFile {
        export: file::ExportInfo {
            uuid: uuid.into(),
            kind,
            exported_at: exported_at.into(),
            producer: file::Producer {
                app: APP_NAME.into(),
                app_version: env!("CARGO_PKG_VERSION").into(),
                bmlib_version: bmlib_rev().into(),
            },
        },
        reviewer: file::Reviewer {
            uuid: who.uuid.clone(),
            name: consent.name_included.then(|| who.name.clone()),
            expertise: expertise_of(&format!("reviewer {}", who.id), &who.expertise)?,
            consent,
        },
        appraisals,
        machine_runs,
    })
}

/// The record of `export` that `path` (`appraisals[2].versions[0]…`, as
/// bmlib's writer names a fault) is in, in words that name its paper; `None`
/// when it is in no record.
fn record_at(export: &file::AppraisalFile, path: &str) -> Option<String> {
    let (list, rest) = path.split_once('[')?;
    let at: usize = rest.split_once(']')?.0.parse().ok()?;
    let (what, paper) = match list {
        "appraisals" => ("appraisal", &export.appraisals.get(at)?.paper),
        "machine_runs" => ("machine run", &export.machine_runs.get(at)?.paper),
        _ => return None,
    };
    let title = paper.title.as_deref().unwrap_or("a paper with no title");
    Some(record_of(what, title))
}

/// `export`, the file of reviewer `reviewer_id`, as bmlib's writer makes it,
/// after the reader's own checks; what it refuses is [`StoreError::Corrupt`]
/// naming the record's paper ([`record_at`]), and the log names the file's
/// records.
fn checked_bytes(
    reviewer_id: ReviewerId,
    export: &file::AppraisalFile,
) -> Result<Vec<u8>, StoreError> {
    file::write_appraisal_file(export).map_err(|e| {
        // The writer names a record by its place in the file: these are in that order.
        let appraisals = export
            .appraisals
            .iter()
            .map(|a| (RECORD_APPRAISAL, &a.uuid));
        let runs = export.machine_runs.iter().map(|r| (RECORD_RUN, &r.uuid));
        let held: Vec<String> = appraisals
            .chain(runs)
            .map(|(record, uuid)| format!("{record} {uuid}"))
            .collect();
        log::error!(
            "the records of reviewer {reviewer_id} could not be written: {e} (they were: {})",
            held.join(", ")
        );
        let which = record_at(export, e.path())
            .map(|r| format!(" ({r})"))
            .unwrap_or_default();
        StoreError::Corrupt(format!(
            "The appraisals could not be written as an appraisal file: {e}{which}"
        ))
    })
}

/// What [`own_record_set`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnRecords {
    /// The records, under the reviewer's local name and with no time: bmlib
    /// takes them as later than any file.
    pub set: RecordSet,
    /// How many answers were left out because the rules no longer allow them.
    pub left_out: usize,
}

/// This install's side of the agreement view (design 2026-12-28, §7): the
/// records reviewer `reviewer_id`'s *Export all* would write now. It needs no
/// consent, as nobody else sees it, and records no export. A record the file
/// cannot hold is [`StoreError::Corrupt`] as in [`build_export`]; no such
/// reviewer is [`StoreError::NotFound`].
pub fn own_record_set(db: &mut dyn Db, reviewer_id: ReviewerId) -> Result<OwnRecords, StoreError> {
    let (name, left_out, own) = transaction_with(db, |tx| {
        let who = reviewer(tx, reviewer_id)?;
        let held = reviewer_records(tx, reviewer_id)?;
        let left_out = held.appraisals.iter().map(|(_, n)| n).sum();
        let appraisals = held.appraisals.into_iter().map(|(a, _)| a).collect();
        let at = now(tx)?;
        // A stand-in: the writer below checks a whole file, and its bytes are dropped.
        let consent = file::Consent {
            version: u64::from(CONSENT_VERSION),
            given_at: at.clone(),
            name_included: false,
        };
        let uuid = Uuid::new_v4().to_string();
        let export = (uuid.as_str(), file::ExportKind::Full, at.as_str());
        let own = file_of(&who, consent, export, appraisals, held.runs)?;
        Ok::<_, StoreError>((who.name, left_out, own))
    })?;
    checked_bytes(reviewer_id, &own)?;
    let set = RecordSet {
        label: Some(name),
        exported_at: None,
        ..RecordSet::from(own)
    };
    Ok(OwnRecords { set, left_out })
}

/// Builds reviewer `reviewer_id`'s export, read in one transaction: with
/// `full` every record the module's rules give them, otherwise those that
/// are new or changed since their last recorded export. Nothing is recorded
/// here ([`record_export`], once the file is written).
///
/// Refused as [`StoreError::Invalid`] with [`CONSENT_FIRST`] unless the
/// reviewer agreed to the current consent text; no such reviewer is
/// [`StoreError::NotFound`]. A stored record the file cannot hold is
/// [`StoreError::Corrupt`] naming it; one bmlib's writer refuses is named by
/// its place in the file and its paper (the log lists the UUIDs). No file is
/// built then: a file is whole or not made.
pub fn build_export(
    db: &mut dyn Db,
    reviewer_id: ReviewerId,
    full: bool,
) -> Result<Built, StoreError> {
    transaction_with(db, |tx| {
        let who = reviewer(tx, reviewer_id)?;
        let Some(given_at) = &who.consented_at else {
            log::info!("an export by reviewer {reviewer_id} was refused: no consent");
            return Err(StoreError::Invalid(CONSENT_FIRST.into()));
        };
        let held = reviewer_records(tx, reviewer_id)?;
        let sent = sent_digests(tx, reviewer_id)?;
        let changed = |record: &'static str, uuid: &str, digest: &str| {
            full || sent
                .get(&(record.to_string(), uuid.to_string()))
                .map(String::as_str)
                != Some(digest)
        };
        let mut records = Vec::new();
        let mut left_out = 0;
        let mut appraisals = Vec::new();
        for (a, n) in held.appraisals {
            let digest = digest_of(&a)?;
            if changed(RECORD_APPRAISAL, &a.uuid, &digest) {
                records.push(ExportedRecord {
                    record: RECORD_APPRAISAL,
                    uuid: a.uuid.clone(),
                    digest,
                });
                left_out += n;
                appraisals.push(a);
            }
        }
        let mut runs = Vec::new();
        for r in held.runs {
            let digest = digest_of(&r)?;
            if changed(RECORD_RUN, &r.uuid, &digest) {
                records.push(ExportedRecord {
                    record: RECORD_RUN,
                    uuid: r.uuid.clone(),
                    digest,
                });
                runs.push(r);
            }
        }
        if records.is_empty() {
            let last = fetch_one(
                tx,
                "SELECT max(exported_at) AS last FROM evidence_exports WHERE reviewer_id = ?",
                &[Value::from(reviewer_id)],
            )?
            .map(|r| r.get("last").map(|v| v.as_str().map(str::to_string)))
            .transpose()?
            .flatten();
            return Ok(Built::Nothing { last });
        }
        let exported_at = now(tx)?;
        let uuid = Uuid::new_v4().to_string();
        let (n_appraisals, n_runs) = (appraisals.len(), runs.len());
        let kind = if full {
            file::ExportKind::Full
        } else {
            file::ExportKind::Incremental
        };
        let consent = file::Consent {
            version: u64::from(CONSENT_VERSION),
            given_at: utc(given_at),
            name_included: who.name_in_export,
        };
        let export = file_of(&who, consent, (&uuid, kind, &exported_at), appraisals, runs)?;
        let bytes = checked_bytes(reviewer_id, &export)?;
        log::info!(
            "an export by reviewer {reviewer_id} built: {n_appraisals} appraisals, {n_runs} runs, \
             {left_out} answers left out (full: {full})"
        );
        Ok(Built::File(PendingExport {
            reviewer_id,
            bytes,
            uuid,
            full,
            exported_at,
            records,
            appraisals: n_appraisals,
            runs: n_runs,
            left_out,
        }))
    })
}

/// Records that `export` was written, for the reviewer it was built for:
/// the export and the digest of every record in it, in one transaction, so
/// their next incremental export holds only what changed since. Call it only
/// once the file is written and closed.
pub fn record_export(db: &mut dyn Db, export: &PendingExport) -> Result<(), StoreError> {
    let reviewer_id = export.reviewer_id;
    transaction_with(db, |tx| {
        execute(
            tx,
            "INSERT INTO evidence_exports (uuid, reviewer_id, kind, exported_at)
             VALUES (?, ?, ?, ?)",
            &[
                Value::from(export.uuid.as_str()),
                Value::from(reviewer_id),
                Value::from(if export.full {
                    KIND_FULL
                } else {
                    KIND_INCREMENTAL
                }),
                Value::from(export.exported_at.as_str()),
            ],
        )?;
        let id = last_id(tx)?;
        for r in &export.records {
            execute(
                tx,
                "INSERT INTO evidence_export_records (export_id, record, uuid, digest)
                 VALUES (?, ?, ?, ?)",
                &[
                    Value::from(id),
                    Value::from(r.record),
                    Value::from(r.uuid.as_str()),
                    Value::from(r.digest.as_str()),
                ],
            )?;
        }
        log::info!(
            "export {} by reviewer {reviewer_id} recorded ({} records)",
            export.uuid,
            export.records.len()
        );
        Ok(())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::appraisal_store::tests::{answer_low, confirmed, proposed};
    use crate::appraisal_store::{edit, save, AppraisalEdit};
    use crate::evidence_store::tests::save_pending;
    use crate::evidence_store::{create_run, mark_shown};
    use crate::pico_store::tests::paper_with_pmid;
    use crate::reviewers::tests::me;
    use crate::reviewers::{add_reviewer, give_consent, withdraw_consent};
    use crate::store::open_memory_store;
    use bmlib::quality::Domain;
    use rusqlite::Connection;

    /// A consenting first reviewer with a saved (so revealed) appraisal of
    /// one paper, its paired run, and an unpaired run on a second paper
    /// shown to them. Returns the reviewer, the appraisal and the unpaired run.
    pub(crate) fn exportable(c: &mut Connection) -> (ReviewerId, i64, i64) {
        let who = me(c);
        give_consent(c, who, false).unwrap();
        let (_, aid, _) = confirmed(c);
        answer_low(c, aid, 2);
        save(c, aid).unwrap();
        let (p, cid) = paper_with_pmid(c, "2");
        let shown = create_run(c, &p, cid, "m", None).unwrap();
        save_pending(c, &p, cid, shown, &[]);
        assert!(mark_shown(c, shown, who).unwrap());
        (who, aid, shown)
    }

    /// The file `built` holds, read by bmlib's reader.
    fn read(built: Built) -> (PendingExport, file::AppraisalFile) {
        let Built::File(pending) = built else {
            panic!("{built:?}");
        };
        let read = file::read_appraisal_file(&pending.bytes).unwrap();
        assert_eq!(read.rules_not_checked, Vec::<String>::new());
        (pending, read.file)
    }

    /// A note on D1 of appraisal `aid`: a change to its exported form.
    fn note(c: &mut Connection, aid: i64, text: &str) {
        let e = AppraisalEdit::Note {
            domain: Domain::D1,
            outcome: None,
            note: Some(text.into()),
        };
        edit(c, aid, &e).unwrap();
    }

    /// A first export holds the appraisal, its paired run and the unpaired
    /// run shown, names the reviewer by UUID only, and bmlib reads it back.
    #[test]
    fn a_first_export_holds_everything_and_reads_back() {
        let mut c = open_memory_store().unwrap();
        let (who, aid, _) = exportable(&mut c);
        let (pending, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!(
            (pending.appraisals, pending.runs, pending.left_out),
            (1, 2, 0)
        );
        assert_eq!(pending.records.len(), 3);
        assert_eq!((f.appraisals.len(), f.machine_runs.len()), (1, 2));
        assert_eq!(f.export.kind, file::ExportKind::Incremental);
        assert_eq!(f.export.exported_at, pending.exported_at);
        assert_eq!(f.export.producer.app, "StudyAnalyzer");
        assert_eq!(f.export.producer.bmlib_version, bmlib_rev());
        let stored = reviewer(&mut c, who).unwrap();
        assert_eq!(
            (f.reviewer.uuid.as_str(), &f.reviewer.name),
            (stored.uuid.as_str(), &None)
        );
        assert_eq!(f.reviewer.expertise, file::Expertise::Trainee);
        assert_eq!(
            (f.reviewer.consent.version, f.reviewer.consent.name_included),
            (1, false)
        );
        // The paired run names the appraisal, which names it as compared.
        let a = &f.appraisals[0];
        let paired = f
            .machine_runs
            .iter()
            .find(|r| r.appraisal.is_some())
            .unwrap();
        assert_eq!(paired.appraisal.as_ref(), Some(&a.uuid));
        assert_eq!(a.compared_run.as_ref(), Some(&paired.uuid));
        // The paper's text is nowhere in the file, only the passages quoted.
        let text = crate::appraisal_rows::appraisal(&mut c, aid)
            .unwrap()
            .unwrap()
            .text
            .text;
        let as_json = serde_json::to_string(&text).unwrap();
        let written = String::from_utf8(pending.bytes).unwrap();
        assert!(written.contains("Para two."));
        assert!(!written.contains(as_json.trim_matches('"')));
    }

    /// An appraisal not confirmed is not exported; a confirmed one not yet
    /// revealed goes without its paired run, which it still names.
    #[test]
    fn an_unrevealed_appraisal_goes_without_its_run() {
        let mut c = open_memory_store().unwrap();
        let (_, _, aid, _) = proposed(&mut c);
        let who = me(&mut c);
        give_consent(&mut c, who, false).unwrap();
        assert_eq!(
            build_export(&mut c, who, true).unwrap(),
            Built::Nothing { last: None }
        );
        crate::appraisal_store::confirm(&mut c, aid, &crate::appraisal_store::tests::input(2))
            .unwrap();
        let (pending, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((pending.appraisals, pending.runs), (1, 0));
        assert_eq!(
            (
                f.appraisals[0].paired_runs.len(),
                &f.appraisals[0].compared_run
            ),
            (1, &None)
        );
        assert!(f.appraisals[0].revealed_at.is_none() && f.machine_runs.is_empty());
    }

    /// After a recorded export an incremental one has nothing; a change sends
    /// that record alone; an export never recorded is sent again; a full one
    /// holds everything again.
    #[test]
    fn an_incremental_export_holds_only_what_changed() {
        let mut c = open_memory_store().unwrap();
        let (who, aid, _) = exportable(&mut c);
        let (first, _) = read(build_export(&mut c, who, false).unwrap());
        // Not recorded (the write failed, or the dialog was cancelled).
        let (again, _) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!(again.records, first.records);
        record_export(&mut c, &first).unwrap();
        assert_eq!(
            build_export(&mut c, who, false).unwrap(),
            Built::Nothing {
                last: Some(first.exported_at.clone())
            }
        );
        note(&mut c, aid, "On reflection.");
        let (second, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((second.appraisals, second.runs), (1, 0));
        assert_eq!(f.appraisals[0].versions.len(), 2);
        assert_eq!(second.records[0].uuid, first.records[0].uuid);
        assert_ne!(second.records[0].digest, first.records[0].digest);
        record_export(&mut c, &second).unwrap();
        assert!(matches!(
            build_export(&mut c, who, false).unwrap(),
            Built::Nothing { last: Some(_) }
        ));
        let (full, f) = read(build_export(&mut c, who, true).unwrap());
        assert_eq!((full.appraisals, full.runs, full.full), (1, 2, true));
        assert_eq!(f.export.kind, file::ExportKind::Full);
    }

    /// An appraisal exported before its reveal is sent again once revealed,
    /// with its paired run; after a re-pairing it goes once more with the new
    /// run, which it names as compared (the run compare shows), and the old
    /// run, unchanged, stays out.
    #[test]
    fn a_reveal_and_a_re_pairing_are_sent_on() {
        let mut c = open_memory_store().unwrap();
        let (_, _, aid, _) = proposed(&mut c);
        let who = me(&mut c);
        give_consent(&mut c, who, false).unwrap();
        crate::appraisal_store::confirm(&mut c, aid, &crate::appraisal_store::tests::input(2))
            .unwrap();
        let (blind, _) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((blind.appraisals, blind.runs), (1, 0));
        record_export(&mut c, &blind).unwrap();
        answer_low(&mut c, aid, 2);
        save(&mut c, aid).unwrap();
        let (shown, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((shown.appraisals, shown.runs), (1, 1));
        let old = f.machine_runs[0].uuid.clone();
        assert_eq!(
            f.machine_runs[0].appraisal.as_ref(),
            Some(&f.appraisals[0].uuid)
        );
        assert_eq!(f.appraisals[0].compared_run.as_ref(), Some(&old));
        record_export(&mut c, &shown).unwrap();
        let new = crate::evidence_store::create_repaired_run(&mut c, aid, "m").unwrap();
        assert_eq!(
            crate::evidence_store::latest_paired_run(&mut c, aid).unwrap(),
            Some(new)
        );
        let new_uuid: String = c
            .query_row("SELECT uuid FROM evidence_runs WHERE id = ?1", [new], |r| {
                r.get(0)
            })
            .unwrap();
        let (again, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((again.appraisals, again.runs), (1, 1));
        assert_eq!(f.machine_runs[0].uuid.as_str(), new_uuid);
        let a = &f.appraisals[0];
        let paired: Vec<&str> = a.paired_runs.iter().map(|u| u.as_str()).collect();
        assert_eq!(paired, [old.as_str(), new_uuid.as_str()]);
        assert_eq!(a.compared_run.as_deref(), Some(new_uuid.as_str()));
    }

    /// A record is sent again when it differs from the copy last sent, also
    /// when it is back in a form an earlier export held.
    #[test]
    fn the_latest_copy_sent_is_what_a_record_is_compared_with() {
        let mut c = open_memory_store().unwrap();
        let (who, aid, _) = exportable(&mut c);
        for text in ["One.", "Two."] {
            note(&mut c, aid, text);
            let (sent, _) = read(build_export(&mut c, who, false).unwrap());
            record_export(&mut c, &sent).unwrap();
        }
        note(&mut c, aid, "One.");
        let (back, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((back.appraisals, back.runs), (1, 0));
        assert_eq!(
            f.appraisals[0].versions[1].domains[0].note.as_deref(),
            Some("One.")
        );
    }

    /// Another reviewer's export holds nothing of the first's, and the
    /// first's recorded export does not empty theirs: a run both were shown
    /// goes into each one's file.
    #[test]
    fn another_reviewer_s_records_stay_out() {
        let mut c = open_memory_store().unwrap();
        let (who, _, shown) = exportable(&mut c);
        let (first, _) = read(build_export(&mut c, who, false).unwrap());
        record_export(&mut c, &first).unwrap();
        let other = add_reviewer(&mut c, "Bo", "specialist").unwrap();
        give_consent(&mut c, other, false).unwrap();
        assert_eq!(
            build_export(&mut c, other, false).unwrap(),
            Built::Nothing { last: None }
        );
        assert!(mark_shown(&mut c, shown, other).unwrap());
        let (theirs, f) = read(build_export(&mut c, other, false).unwrap());
        assert_eq!((theirs.appraisals, theirs.runs), (0, 1));
        assert_eq!(f.reviewer.expertise, file::Expertise::Specialist);
        assert!(first
            .records
            .iter()
            .any(|r| r.uuid == f.machine_runs[0].uuid));
    }

    /// The name is in the file exactly with the tick.
    #[test]
    fn the_name_goes_only_with_the_tick() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        give_consent(&mut c, who, true).unwrap();
        let (_, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!(f.reviewer.name.as_deref(), Some("Ada"));
        assert!(f.reviewer.consent.name_included);
    }

    /// A consent to an earlier consent text no longer exports, nor sends
    /// the name its tick allowed, until the reviewer agrees to this one.
    #[test]
    fn a_consent_to_an_earlier_text_asks_again() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        give_consent(&mut c, who, true).unwrap();
        execute(&mut c, "UPDATE reviewers SET consent_version = 0", &[]).unwrap();
        for full in [false, true] {
            match build_export(&mut c, who, full) {
                Err(StoreError::Invalid(m)) => assert_eq!(m, CONSENT_FIRST),
                other => panic!("{other:?}"),
            }
        }
        give_consent(&mut c, who, true).unwrap();
        let (_, f) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!(f.reviewer.name.as_deref(), Some("Ada"));
    }

    /// Without a consent to the current text nothing is built, with words
    /// for the reviewer; no such reviewer is `NotFound`.
    #[test]
    fn no_consent_no_export() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        withdraw_consent(&mut c, who).unwrap();
        for full in [false, true] {
            match build_export(&mut c, who, full) {
                Err(StoreError::Invalid(m)) => assert_eq!(m, CONSENT_FIRST),
                other => panic!("{other:?}"),
            }
        }
        assert!(matches!(
            build_export(&mut c, ReviewerId(99), false),
            Err(StoreError::NotFound(_))
        ));
    }

    /// The agreement view's own side is what *Export all* writes, under the
    /// local name whatever the tick, with no consent needed and no export
    /// recorded.
    #[test]
    fn the_own_record_set_is_the_full_export() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let (_, f) = read(build_export(&mut c, who, true).unwrap());
        withdraw_consent(&mut c, who).unwrap();
        let own = own_record_set(&mut c, who).unwrap();
        assert_eq!(own.left_out, 0);
        assert_eq!(own.set.label.as_deref(), Some("Ada"));
        assert_eq!(own.set.exported_at, None);
        assert_eq!(own.set.reviewer, f.reviewer.uuid);
        assert_eq!(own.set.appraisals, f.appraisals);
        assert_eq!(own.set.machine_runs, f.machine_runs);
        give_consent(&mut c, who, false).unwrap();
        let (pending, _) = read(build_export(&mut c, who, false).unwrap());
        assert_eq!((pending.appraisals, pending.runs), (1, 2));
        assert!(matches!(
            own_record_set(&mut c, ReviewerId(99)),
            Err(StoreError::NotFound(_))
        ));
    }

    /// Answers the rules no longer allow are counted alike by the own record
    /// set and the export.
    #[test]
    fn the_answers_left_out_are_counted() {
        let mut c = open_memory_store().unwrap();
        let who = me(&mut c);
        give_consent(&mut c, who, false).unwrap();
        let (_, aid, _) = confirmed(&mut c);
        answer_low(&mut c, aid, 2);
        execute(
            &mut c,
            "UPDATE evidence_appraisal_answers SET question_id = '1.9' WHERE question_id = '1.3'",
            &[],
        )
        .unwrap();
        let (pending, f) = read(build_export(&mut c, who, true).unwrap());
        let own = own_record_set(&mut c, who).unwrap();
        assert_eq!((own.left_out, pending.left_out), (1, 1));
        assert_eq!(own.set.appraisals, f.appraisals);
    }

    /// The own side holds no run of an appraisal not yet revealed, as an
    /// export does not.
    #[test]
    fn the_own_record_set_keeps_an_unrevealed_run_back() {
        let mut c = open_memory_store().unwrap();
        let _ = confirmed(&mut c);
        let who = me(&mut c);
        let own = own_record_set(&mut c, who).unwrap().set;
        assert_eq!((own.appraisals.len(), own.machine_runs.len()), (1, 0));
    }

    /// A stored record the file cannot hold stops the export, and the own
    /// record set, naming its field.
    #[test]
    fn a_record_the_file_cannot_hold_stops_the_export() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        execute(
            &mut c,
            "UPDATE evidence_runs SET created_at = 'yesterday'",
            &[],
        )
        .unwrap();
        for refused in [
            build_export(&mut c, who, false).err(),
            own_record_set(&mut c, who).err(),
        ] {
            match refused {
                Some(StoreError::Corrupt(m)) => assert!(m.contains("created_at"), "{m}"),
                other => panic!("{other:?}"),
            }
        }
    }
}
