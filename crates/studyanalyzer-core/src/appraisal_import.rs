//! Appraisal files other reviewers exported, kept as received (agreement
//! design 2026-12-28, §6). bmlib's reader checks a file before it is kept;
//! the row holds its whole text and what the list shows of it. An import
//! belongs to the install, not to a reviewer, and is removed only by hand.
//!
//! Only the agreement view reads these files ([`imported_record_sets`]).
//! Nothing here may reach the Evidence tab, compare, the run picker, the
//! Overview or an export.

use bmlib::db::{execute, fetch_all, fetch_one, transaction_with, Db, Row, Value};
use bmlib::library::sha256_hex;
use bmlib::quality::agreement::{RecordSet, LABEL_ID_LENGTH};
use bmlib::quality::appraisal_file::{read_appraisal_file, AppraisalFileError};
use serde::Serialize;

use crate::pico_store::{optional, text_of};
use crate::store::StoreError;

/// What [`import_file`] came to when the file is one bmlib reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// The file is kept.
    Stored,
    /// The same bytes were imported before; nothing was written.
    Already {
        /// When (UTC, SQLite's text form).
        imported_at: String,
    },
}

/// One imported file as the list shows it. Its reviewer's whole ID and its
/// text stay in the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportedFile {
    /// The row id.
    pub id: i64,
    /// The reviewer's name when the file carries it, otherwise *Reviewer* and
    /// the first characters of their ID (bmlib's rule).
    pub label: String,
    /// Their expertise when they exported, one of `EXPERTISE_LEVELS`.
    pub expertise: String,
    /// When they exported it (`YYYY-MM-DDTHH:MM:SSZ`).
    pub exported_at: String,
    /// How many appraisals it holds.
    pub appraisals: i64,
    /// How many machine runs it holds.
    pub runs: i64,
    /// How many of its records were made under RoB 2 rules this app's bmlib
    /// did not know at the import, so it could not check them.
    pub rules_not_checked: i64,
    /// When it was imported (UTC, SQLite's text form).
    pub imported_at: String,
}

/// bmlib's refusal as shown: `<path>: <reason>`, and where in the bytes when
/// it says so.
fn refusal(e: &AppraisalFileError) -> String {
    match e.detail() {
        Some(at) => format!("{e} ({at})"),
        None => e.to_string(),
    }
}

/// How a file's reviewer is named: `name`, or what bmlib's report calls a
/// reviewer whose file carries none.
fn label(name: Option<String>, uuid: &str) -> String {
    name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
        let id: String = uuid.chars().take(LABEL_ID_LENGTH).collect();
        format!("Reviewer {id}")
    })
}

/// Keeps the appraisal file `bytes` as received. The same bytes a second time
/// are [`Import::Already`]; a later file of the same reviewer is kept beside
/// the earlier one. A file bmlib's reader refuses is [`StoreError::Invalid`]
/// with its `<path>: <reason>`, and nothing of it is kept.
pub fn import_file(db: &mut dyn Db, bytes: &[u8]) -> Result<Import, StoreError> {
    let refused = |why: String| {
        log::info!("an appraisal file was refused: {why}");
        StoreError::Invalid(why)
    };
    let read = read_appraisal_file(bytes).map_err(|e| refused(refusal(&e)))?;
    let text = std::str::from_utf8(bytes).map_err(|e| refused(e.to_string()))?;
    let (file, digest) = (read.file, sha256_hex(bytes));
    let expertise = serde_json::to_value(file.reviewer.expertise)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .ok_or_else(|| StoreError::Corrupt("bmlib gave an expertise with no name".into()))?;
    transaction_with(db, |tx| {
        let held = fetch_one(
            tx,
            "SELECT imported_at FROM imported_appraisal_files WHERE sha256 = ?",
            &[Value::from(digest.as_str())],
        )?;
        if let Some(row) = held {
            return Ok(Import::Already {
                imported_at: row.get_str("imported_at")?.to_string(),
            });
        }
        execute(
            tx,
            "INSERT INTO imported_appraisal_files (sha256, reviewer_uuid, reviewer_name, expertise,
                 exported_at, appraisals, runs, rules_not_checked, content)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Value::from(digest.as_str()),
                Value::from(file.reviewer.uuid.as_str()),
                Value::from(file.reviewer.name.clone()),
                Value::from(expertise.as_str()),
                Value::from(file.export.exported_at.as_str()),
                Value::from(file.appraisals.len() as i64),
                Value::from(file.machine_runs.len() as i64),
                Value::from(read.rules_not_checked.len() as i64),
                Value::from(text),
            ],
        )?;
        log::info!(
            "appraisal file {digest} imported: {} appraisals, {} runs, {} not checked",
            file.appraisals.len(),
            file.machine_runs.len(),
            read.rules_not_checked.len()
        );
        Ok(Import::Stored)
    })
}

/// The name a row's file goes by ([`label`]).
fn label_of(r: &Row) -> Result<String, StoreError> {
    let name = optional(r, "reviewer_name", text_of).map_err(StoreError::Corrupt)?;
    Ok(label(name, r.get_str("reviewer_uuid")?))
}

/// Every imported file, the latest import first. The files' texts are not read.
pub fn imported_files(db: &mut dyn Db) -> Result<Vec<ImportedFile>, StoreError> {
    fetch_all(
        db,
        "SELECT id, reviewer_uuid, reviewer_name, expertise, exported_at, appraisals, runs,
                rules_not_checked, imported_at
         FROM imported_appraisal_files ORDER BY id DESC",
        &[],
    )?
    .iter()
    .map(|r| {
        Ok(ImportedFile {
            id: r.get_i64("id")?,
            label: label_of(r)?,
            expertise: r.get_str("expertise")?.to_string(),
            exported_at: r.get_str("exported_at")?.to_string(),
            appraisals: r.get_i64("appraisals")?,
            runs: r.get_i64("runs")?,
            rules_not_checked: r.get_i64("rules_not_checked")?,
            imported_at: r.get_str("imported_at")?.to_string(),
        })
    })
    .collect()
}

/// Deletes this install's copy of imported file `id`; the original stays with
/// its reviewer. No such file is [`StoreError::NotFound`].
pub fn remove_import(db: &mut dyn Db, id: i64) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        let row = fetch_one(
            tx,
            "SELECT sha256 FROM imported_appraisal_files WHERE id = ?",
            &[Value::from(id)],
        )?
        .ok_or_else(|| StoreError::NotFound(format!("imported appraisal file {id}")))?;
        execute(
            tx,
            "DELETE FROM imported_appraisal_files WHERE id = ?",
            &[Value::from(id)],
        )?;
        log::info!("imported appraisal file {} removed", row.get_str("sha256")?);
        Ok(())
    })
}

/// The record set of every imported file, in the order they were imported, for
/// bmlib's `agreement_report`. A stored file that can no longer be read is
/// [`StoreError::Corrupt`] naming its reviewer and date, so that it can be
/// removed by hand; it is never skipped.
pub fn imported_record_sets(db: &mut dyn Db) -> Result<Vec<RecordSet>, StoreError> {
    fetch_all(
        db,
        "SELECT reviewer_uuid, reviewer_name, exported_at, content
         FROM imported_appraisal_files ORDER BY id",
        &[],
    )?
    .iter()
    .map(|r| {
        let read = read_appraisal_file(r.get_str("content")?.as_bytes()).map_err(|e| {
            let (who, at) = match (label_of(r), r.get_str("exported_at")) {
                (Ok(who), Ok(at)) => (who, at),
                _ => ("an unknown reviewer".to_string(), "at an unknown time"),
            };
            StoreError::Corrupt(format!(
                "the imported appraisal file of {who}, exported {at}: {}",
                refusal(&e)
            ))
        })?;
        Ok(RecordSet::from(read.file))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appraisal_export::tests::exportable;
    use crate::appraisal_export::{build_export, own_record_set, Built};
    use crate::reviewers::{give_consent, reviewer, ReviewerId};
    use crate::store::open_memory_store;
    use bmlib::quality::agreement::{agreement_report, read_tally, Rater};
    use rusqlite::Connection;
    use uuid::Uuid;

    /// `who`'s full export, as its file's text.
    fn exported(c: &mut Connection, who: ReviewerId) -> String {
        match build_export(c, who, true).unwrap() {
            Built::File(f) => String::from_utf8(f.bytes).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    /// `text` with the UUID of its reviewer and of each of its records
    /// replaced by a new one: the same answers from somebody else.
    fn from_somebody_else(text: &str) -> String {
        let f = read_appraisal_file(text.as_bytes()).unwrap().file;
        let uuids = [&f.reviewer.uuid]
            .into_iter()
            .chain(f.appraisals.iter().map(|a| &a.uuid))
            .chain(f.machine_runs.iter().map(|r| &r.uuid));
        uuids.fold(text.to_string(), |t, id| {
            t.replace(id.as_str(), &Uuid::new_v4().to_string())
        })
    }

    /// An import is listed with its counts and kept byte for byte; the same
    /// bytes again are not kept twice, and say when they came.
    #[test]
    fn a_file_is_kept_as_received_once() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        // A layout bmlib's writer does not make is kept too.
        let text = format!("\n {}\n", exported(&mut c, who));
        assert_eq!(
            import_file(&mut c, text.as_bytes()).unwrap(),
            Import::Stored
        );
        let files = imported_files(&mut c).unwrap();
        let uuid = reviewer(&mut c, who).unwrap().uuid;
        let f = &files[0];
        assert_eq!(files.len(), 1);
        assert_eq!(f.label, format!("Reviewer {}", &uuid[..8]));
        assert_eq!(f.expertise, "trainee");
        assert_eq!((f.appraisals, f.runs, f.rules_not_checked), (1, 2, 0));
        assert!(f.exported_at.ends_with('Z'), "{}", f.exported_at);
        let row = fetch_one(
            &mut c,
            "SELECT content, sha256 FROM imported_appraisal_files",
            &[],
        )
        .unwrap()
        .unwrap();
        assert_eq!(row.get_str("content").unwrap(), text);
        assert_eq!(row.get_str("sha256").unwrap(), sha256_hex(text.as_bytes()));
        let again = import_file(&mut c, text.as_bytes()).unwrap();
        let imported_at = f.imported_at.clone();
        assert_eq!(again, Import::Already { imported_at });
        assert_eq!(imported_files(&mut c).unwrap(), files);
    }

    /// The name stands in the list when the file carries it, and a later file
    /// of one reviewer is kept beside the earlier, the latest import first.
    #[test]
    fn a_later_file_stands_beside_the_earlier() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let unnamed = exported(&mut c, who);
        give_consent(&mut c, who, true).unwrap();
        let named = exported(&mut c, who);
        for text in [&unnamed, &named] {
            import_file(&mut c, text.as_bytes()).unwrap();
        }
        let files = imported_files(&mut c).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].label, "Ada");
        assert!(files[1].label.starts_with("Reviewer "));
    }

    /// A record under rules this bmlib does not know is kept, and counted.
    #[test]
    fn records_under_other_rules_are_counted() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let known = format!(
            "\"{}\"",
            bmlib::quality::rob2_algorithm::ROB2_ALGORITHM_VERSION
        );
        let text = exported(&mut c, who).replace(&known, "\"rob2-next\"");
        import_file(&mut c, text.as_bytes()).unwrap();
        assert_eq!(imported_files(&mut c).unwrap()[0].rules_not_checked, 3);
    }

    /// What bmlib refuses is refused in its words, and nothing is kept.
    #[test]
    fn a_refused_file_leaves_nothing() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let newer = exported(&mut c, who).replace("\"format_version\": 1", "\"format_version\": 2");
        for (bytes, says) in [
            (&b"not json"[..], "file: is not JSON (line 1, column "),
            (&b"\xff"[..], "file: is not UTF-8 (byte 0)"),
            (newer.as_bytes(), "format_version: "),
        ] {
            match import_file(&mut c, bytes) {
                Err(StoreError::Invalid(m)) => assert!(m.starts_with(says), "{m}"),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(imported_files(&mut c).unwrap(), []);
    }

    /// A removal deletes that file alone; one not stored is `NotFound`.
    #[test]
    fn a_removal_deletes_one_file() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let text = exported(&mut c, who);
        import_file(&mut c, text.as_bytes()).unwrap();
        import_file(&mut c, from_somebody_else(&text).as_bytes()).unwrap();
        let files = imported_files(&mut c).unwrap();
        remove_import(&mut c, files[0].id).unwrap();
        assert_eq!(imported_files(&mut c).unwrap(), files[1..]);
        assert!(matches!(
            remove_import(&mut c, files[0].id),
            Err(StoreError::NotFound(_))
        ));
        // Removed, the same bytes can come in again.
        assert_eq!(
            import_file(&mut c, from_somebody_else(&text).as_bytes()).unwrap(),
            Import::Stored
        );
    }

    /// A stored file that can no longer be read is named, never skipped.
    #[test]
    fn a_damaged_file_is_named() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        give_consent(&mut c, who, true).unwrap();
        let text = exported(&mut c, who);
        import_file(&mut c, text.as_bytes()).unwrap();
        execute(
            &mut c,
            "UPDATE imported_appraisal_files SET content = '{}'",
            &[],
        )
        .unwrap();
        match imported_record_sets(&mut c) {
            Err(StoreError::Corrupt(m)) => assert!(m.contains("file of Ada, exported 20"), "{m}"),
            other => panic!("{other:?}"),
        }
    }

    /// The round trip: this install's records against the same answers from
    /// somebody else's file agree in everything compared.
    #[test]
    fn the_same_answers_from_a_file_agree_fully() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let theirs = from_somebody_else(&exported(&mut c, who));
        import_file(&mut c, theirs.as_bytes()).unwrap();
        let mut sets = imported_record_sets(&mut c).unwrap();
        sets.push(own_record_set(&mut c, who).unwrap().set);
        let report = agreement_report(&sets);
        let human = |i: usize| matches!(report.raters[i], Rater::Human { .. });
        let pair = report
            .pairs
            .iter()
            .find(|p| human(p.a) && human(p.b))
            .unwrap();
        assert!(pair.items.contains_key("overall") && pair.items.contains_key("1.1"));
        for (item, tally) in &pair.items {
            let r = read_tally(item, tally);
            assert!(
                r.comparisons > 0 && r.same == r.comparisons,
                "{item}: {r:?}"
            );
            assert_eq!((tally.only_a, tally.only_b), (0, 0), "{item}");
        }
    }

    /// A file exported from this install is the same records, not a second
    /// rater's: nobody is compared with themselves.
    #[test]
    fn this_install_s_own_file_adds_no_rater() {
        let mut c = open_memory_store().unwrap();
        let (who, _, _) = exportable(&mut c);
        let own = own_record_set(&mut c, who).unwrap().set;
        let alone = agreement_report(std::slice::from_ref(&own));
        let text = exported(&mut c, who);
        import_file(&mut c, text.as_bytes()).unwrap();
        let mut sets = imported_record_sets(&mut c).unwrap();
        sets.push(own);
        assert_eq!(agreement_report(&sets), alone);
    }
}
