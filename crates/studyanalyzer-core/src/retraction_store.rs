//! The stored inputs of a paper's retraction status (design 2026-12-08,
//! §5.2–5.3): Crossref's raw answer for the paper's DOI, the record's
//! publication types, the Retraction Watch copy in use and the last failed
//! download. The verdict itself is never stored: it is made from these each
//! time the Overview is built.

use bmlib::db::{execute, fetch_one, transaction, Db, Value};
use bmlib::publications::normalize_doi;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::config::{
    CROSSREF_CHECK_MAX_AGE_DAYS, RETRACTION_WATCH_FAILED_KEY, RETRACTION_WATCH_IN_USE_KEY,
    RETRACTION_WATCH_RETRY_HOURS,
};
use crate::store::{delete_setting, get_setting, set_setting, PaperId, StoreError};

/// Hours in a day, to compare SQLite's day counts with an hour limit.
const HOURS_PER_DAY: f64 = 24.0;

/// Seconds in an hour, to give what is left of a wait in hours as a
/// [`Duration`].
const SECONDS_PER_HOUR: f64 = 3600.0;

/// Crossref's stored answer about a paper's DOI.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredCrossref {
    /// The DOI it was asked about, as stored.
    pub doi: String,
    /// When it was asked (SQLite's `datetime('now')`, UTC).
    pub asked_at: String,
    /// Whether it is still good: younger than [`CROSSREF_CHECK_MAX_AGE_DAYS`]
    /// and not a failure (a failure is asked again at the next open, §5.3).
    pub fresh: bool,
    /// The HTTP status and body Crossref sent, or why no answer came.
    pub answer: Result<(u16, Vec<u8>), String>,
}

/// The Retraction Watch copy in use: its SHA-256 and how many notices its
/// index holds, so the next copy's count can be checked against it without
/// rebuilding this one (§5.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InUse {
    /// The copy's full SHA-256, lower-case hex.
    pub sha256: String,
    /// The notices its index holds (`RetractionIndex::len`).
    pub notices: usize,
}

/// The last failed download, as stored under [`RETRACTION_WATCH_FAILED_KEY`].
#[derive(Debug, Serialize, Deserialize)]
struct Failure {
    /// When it failed (SQLite's `datetime('now')`, UTC).
    at: String,
    /// Why, in words.
    reason: String,
}

/// A failed download that still keeps the next one back ([`recent_failure`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RecentFailure {
    /// Why it failed, in words.
    pub reason: String,
    /// How long until the download may be tried again: what is left of
    /// [`RETRACTION_WATCH_RETRY_HOURS`] since it failed.
    pub retry_in: Duration,
}

/// Crossref's stored answer for `paper`, when one is stored for `doi`
/// (both normalised, so case and a `doi.org` prefix do not matter); `None`
/// when none is, or the one stored is for another DOI (the paper's DOI
/// changed since).
///
/// # Errors
///
/// A database failure, or a row this code did not write
/// ([`StoreError::Corrupt`]).
pub fn crossref_answer(
    db: &mut dyn Db,
    paper: &PaperId,
    doi: &str,
) -> Result<Option<StoredCrossref>, StoreError> {
    let Some(row) = fetch_one(
        db,
        "SELECT doi, asked_at, http_status, body, error,
                julianday('now') - julianday(asked_at) AS age
         FROM crossref_checks WHERE paper_id = ?",
        &[Value::from(paper.as_str())],
    )?
    else {
        return Ok(None);
    };
    let stored = row.get_str("doi")?.to_string();
    if normalize_doi(Some(&stored)).is_none()
        || normalize_doi(Some(&stored)) != normalize_doi(Some(doi))
    {
        return Ok(None);
    }
    let corrupt = |what: &str| {
        StoreError::Corrupt(format!(
            "paper {}'s Crossref answer: {what}",
            paper.as_str()
        ))
    };
    let answer = match (row.get("http_status")?, row.get("body")?, row.get("error")?) {
        (Value::Int(status), Value::Blob(body), Value::Null) => Ok((
            u16::try_from(*status).map_err(|_| corrupt("its status is not an HTTP status"))?,
            body.clone(),
        )),
        (Value::Null, Value::Null, Value::Text(why)) => Err(why.clone()),
        _ => return Err(corrupt("neither an answer nor a failure")),
    };
    let age = match row.get("age")? {
        Value::Real(days) => *days,
        _ => return Err(corrupt("its time is not a date")),
    };
    Ok(Some(StoredCrossref {
        doi: stored,
        asked_at: row.get_str("asked_at")?.to_string(),
        fresh: answer.is_ok() && age < CROSSREF_CHECK_MAX_AGE_DAYS,
        answer,
    }))
}

/// Stores Crossref's answer for `paper`'s `doi`, replacing any earlier one:
/// the HTTP status and body as sent, or why none came.
///
/// # Errors
///
/// A database failure.
pub fn save_crossref(
    db: &mut dyn Db,
    paper: &PaperId,
    doi: &str,
    answer: Result<(u16, &[u8]), &str>,
) -> Result<(), StoreError> {
    let (status, body, error) = match answer {
        Ok((status, body)) => (
            Value::from(i64::from(status)),
            Value::Blob(body.to_vec()),
            Value::Null,
        ),
        Err(why) => (Value::Null, Value::Null, Value::from(why)),
    };
    transaction(db, |tx| {
        execute(
            tx,
            "INSERT OR REPLACE INTO crossref_checks (paper_id, doi, http_status, body, error)
             VALUES (?, ?, ?, ?, ?)",
            &[
                Value::from(paper.as_str()),
                Value::from(doi),
                status,
                body,
                error,
            ],
        )?;
        Ok(())
    })?;
    Ok(())
}

/// The publication types of `paper`'s record, once looked up (an empty list:
/// a record with none, or no record); `None` before.
///
/// # Errors
///
/// A database failure, or JSON this code did not write.
pub fn publication_types(
    db: &mut dyn Db,
    paper: &PaperId,
) -> Result<Option<Vec<String>>, StoreError> {
    fetch_one(
        db,
        "SELECT types_json FROM publication_types WHERE paper_id = ?",
        &[Value::from(paper.as_str())],
    )?
    .map(|row| {
        let json = row.get_str("types_json")?;
        serde_json::from_str(json).map_err(|e| {
            StoreError::Corrupt(format!(
                "paper {}'s publication types are not readable: {e}",
                paper.as_str()
            ))
        })
    })
    .transpose()
}

/// Stores the publication types of `paper`'s record, replacing any earlier.
///
/// # Errors
///
/// A database failure.
pub fn save_publication_types(
    db: &mut dyn Db,
    paper: &PaperId,
    types: &[String],
) -> Result<(), StoreError> {
    let json = serde_json::to_string(types)
        .map_err(|e| StoreError::Invalid(format!("publication types: {e}")))?;
    transaction(db, |tx| {
        execute(
            tx,
            "INSERT OR REPLACE INTO publication_types (paper_id, types_json) VALUES (?, ?)",
            &[Value::from(paper.as_str()), Value::from(json)],
        )?;
        Ok(())
    })?;
    Ok(())
}

/// The Retraction Watch copy in use, `None` before the first.
///
/// # Errors
///
/// A database failure, or a setting this code did not write.
pub fn export_in_use(db: &mut dyn Db) -> Result<Option<InUse>, StoreError> {
    get_setting(db, RETRACTION_WATCH_IN_USE_KEY)?
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|e| StoreError::Corrupt(format!("the Retraction Watch copy in use: {e}")))
        })
        .transpose()
}

/// Records `used` as the Retraction Watch copy in use.
///
/// # Errors
///
/// A database failure.
pub fn set_export_in_use(db: &mut dyn Db, used: &InUse) -> Result<(), StoreError> {
    let json = serde_json::to_string(used)
        .map_err(|e| StoreError::Invalid(format!("the copy in use: {e}")))?;
    set_setting(db, RETRACTION_WATCH_IN_USE_KEY, &json)
}

/// Why the last download of the export failed and how long it still keeps
/// the next one back, while that was less than
/// [`RETRACTION_WATCH_RETRY_HOURS`] ago; `None` otherwise. A failure dated
/// in the future (the clock was set back) is stored again as made now, so
/// it holds the download one wait, not until the clock passes its date.
///
/// # Errors
///
/// A database failure, or a setting this code did not write.
pub fn recent_failure(db: &mut dyn Db) -> Result<Option<RecentFailure>, StoreError> {
    let Some(json) = get_setting(db, RETRACTION_WATCH_FAILED_KEY)? else {
        return Ok(None);
    };
    let failure: Failure = serde_json::from_str(&json)
        .map_err(|e| StoreError::Corrupt(format!("the last failed download: {e}")))?;
    let row = fetch_one(
        db,
        "SELECT julianday('now') - julianday(?) AS age",
        &[Value::from(failure.at.as_str())],
    )?;
    let age = match row.as_ref().map(|r| r.get("age")).transpose()? {
        Some(Value::Real(days)) => *days,
        _ => {
            return Err(StoreError::Corrupt(format!(
                "the last failed download's time {:?} is not a date",
                failure.at
            )))
        }
    };
    if age < 0.0 {
        log::warn!(
            "the last failed download is dated in the future ({}); it counts from now",
            failure.at
        );
        set_failure(db, &failure.reason)?;
    }
    let left = RETRACTION_WATCH_RETRY_HOURS - (age * HOURS_PER_DAY).max(0.0);
    Ok((left > 0.0).then(|| RecentFailure {
        reason: failure.reason,
        retry_in: Duration::from_secs_f64(left * SECONDS_PER_HOUR),
    }))
}

/// Records a failed download of the export now, with `reason`.
///
/// # Errors
///
/// A database failure.
pub fn set_failure(db: &mut dyn Db, reason: &str) -> Result<(), StoreError> {
    let at = today_with(db, "datetime('now')")?;
    let json = serde_json::to_string(&Failure {
        at,
        reason: reason.to_string(),
    })
    .map_err(|e| StoreError::Invalid(format!("a failed download: {e}")))?;
    set_setting(db, RETRACTION_WATCH_FAILED_KEY, &json)
}

/// Forgets the last failed download (a download succeeded).
///
/// # Errors
///
/// A database failure.
pub fn clear_failure(db: &mut dyn Db) -> Result<(), StoreError> {
    delete_setting(db, RETRACTION_WATCH_FAILED_KEY)
}

/// Today's date in UTC, `YYYY-MM-DD`, as SQLite tells it.
///
/// # Errors
///
/// A database failure.
pub fn today(db: &mut dyn Db) -> Result<String, StoreError> {
    today_with(db, "date('now')")
}

/// The text SQLite gives for `expression` (a date function of `now`).
fn today_with(db: &mut dyn Db, expression: &str) -> Result<String, StoreError> {
    let row = fetch_one(db, &format!("SELECT {expression} AS t"), &[])?
        .ok_or_else(|| StoreError::Corrupt(format!("SQLite gave no {expression}")))?;
    Ok(row.get_str("t")?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{create_paper, open_memory_store, PaperId};
    use bmlib::db::{execute, Value};
    use rusqlite::Connection;

    /// A fresh store and one paper in it.
    fn paper() -> (Connection, PaperId) {
        let mut db = open_memory_store().unwrap();
        let p = create_paper(&mut db, &Default::default(), None).unwrap();
        (db, p)
    }

    /// An answer saved reads back fresh, found by the DOI in any case.
    #[test]
    fn a_saved_answer_reads_back_fresh() {
        let (mut db, p) = paper();
        save_crossref(&mut db, &p, "10.1/X", Ok((200, b"{}"))).unwrap();
        let got = crossref_answer(&mut db, &p, "10.1/x").unwrap().unwrap();
        assert!(got.fresh);
        assert_eq!(got.answer, Ok((200, b"{}".to_vec())));
    }

    /// A failure is stored and named, and is never fresh (§5.3).
    #[test]
    fn a_failed_answer_is_never_fresh() {
        let (mut db, p) = paper();
        save_crossref(&mut db, &p, "10.1/x", Err("timed out")).unwrap();
        let got = crossref_answer(&mut db, &p, "10.1/x").unwrap().unwrap();
        assert!(!got.fresh);
        assert_eq!(got.answer, Err("timed out".to_string()));
    }

    /// An answer older than seven days is not fresh.
    #[test]
    fn an_old_answer_is_not_fresh() {
        let (mut db, p) = paper();
        save_crossref(&mut db, &p, "10.1/x", Ok((200, b"{}"))).unwrap();
        execute(
            &mut db,
            "UPDATE crossref_checks SET asked_at = datetime('now', '-8 days')",
            &[],
        )
        .unwrap();
        assert!(
            !crossref_answer(&mut db, &p, "10.1/x")
                .unwrap()
                .unwrap()
                .fresh
        );
    }

    /// An answer stored for the DOI the paper had before is not its answer now.
    #[test]
    fn an_answer_for_another_doi_is_not_the_papers() {
        let (mut db, p) = paper();
        save_crossref(&mut db, &p, "10.1/a", Ok((200, b"{}"))).unwrap();
        assert_eq!(crossref_answer(&mut db, &p, "10.1/b").unwrap(), None);
        // A later save replaces it.
        save_crossref(&mut db, &p, "10.1/b", Err("x")).unwrap();
        assert!(crossref_answer(&mut db, &p, "10.1/b").unwrap().is_some());
        assert_eq!(crossref_answer(&mut db, &p, "10.1/a").unwrap(), None);
    }

    /// Publication types round-trip; an empty list is a lookup that found none.
    #[test]
    fn types_round_trip() {
        let (mut db, p) = paper();
        assert_eq!(publication_types(&mut db, &p).unwrap(), None);
        let types = vec![
            "Journal Article".to_string(),
            "Retracted Publication".to_string(),
        ];
        save_publication_types(&mut db, &p, &types).unwrap();
        assert_eq!(publication_types(&mut db, &p).unwrap(), Some(types));
        save_publication_types(&mut db, &p, &[]).unwrap();
        assert_eq!(publication_types(&mut db, &p).unwrap(), Some(vec![]));
    }

    /// The copy in use and the last failure round-trip; a failure older than
    /// the retry wait is no longer recent.
    #[test]
    fn in_use_and_failure_round_trip() {
        let (mut db, _) = paper();
        assert_eq!(export_in_use(&mut db).unwrap(), None);
        let used = InUse {
            sha256: "ab".into(),
            notices: 7,
        };
        set_export_in_use(&mut db, &used).unwrap();
        assert_eq!(export_in_use(&mut db).unwrap(), Some(used));
        assert_eq!(recent_failure(&mut db).unwrap(), None);
        set_failure(&mut db, "x").unwrap();
        let recent = recent_failure(&mut db).unwrap().expect("it just failed");
        let wait = Duration::from_secs_f64(RETRACTION_WATCH_RETRY_HOURS * SECONDS_PER_HOUR);
        assert_eq!(recent.reason, "x");
        assert!(recent.retry_in <= wait && recent.retry_in > wait - Duration::from_secs(60));
        // Dated in the future (the clock was set back): the full wait, never
        // more, and from now on, not until the clock passes that date.
        let ahead = r#"{"at":"2999-01-01 00:00:00","reason":"x"}"#;
        execute(
            &mut db,
            "UPDATE settings SET value = ? WHERE key = ?",
            &[Value::from(ahead), Value::from(RETRACTION_WATCH_FAILED_KEY)],
        )
        .unwrap();
        assert_eq!(recent_failure(&mut db).unwrap().unwrap().retry_in, wait);
        let stored = get_setting(&mut db, RETRACTION_WATCH_FAILED_KEY).unwrap();
        assert!(
            !stored.unwrap().contains("2999"),
            "it is stored as made now"
        );
        // Part of the wait gone: what is left of it; all of it gone: nothing.
        let aged = |db: &mut Connection, hours: &str| {
            execute(
                db,
                "UPDATE settings SET value = json_object('at', datetime('now', ?), 'reason', 'x')
                 WHERE key = ?",
                &[Value::from(hours), Value::from(RETRACTION_WATCH_FAILED_KEY)],
            )
            .unwrap();
            recent_failure(db).unwrap().map(|f| f.retry_in)
        };
        let hour = Duration::from_secs(3600);
        let left = aged(&mut db, "-23 hours").expect("an hour is left");
        assert!(left <= hour && left > hour - Duration::from_secs(60));
        assert_eq!(aged(&mut db, "-25 hours"), None);
        let old = r#"{"at":"2000-01-01 00:00:00","reason":"x"}"#;
        execute(
            &mut db,
            "UPDATE settings SET value = ? WHERE key = ?",
            &[Value::from(old), Value::from(RETRACTION_WATCH_FAILED_KEY)],
        )
        .unwrap();
        assert_eq!(recent_failure(&mut db).unwrap(), None);
        set_failure(&mut db, "y").unwrap();
        clear_failure(&mut db).unwrap();
        assert_eq!(recent_failure(&mut db).unwrap(), None);
    }

    /// A damaged setting is reported, never read as nothing.
    #[test]
    fn a_damaged_setting_is_corrupt() {
        let (mut db, _) = paper();
        crate::store::set_setting(&mut db, RETRACTION_WATCH_IN_USE_KEY, "{").unwrap();
        assert!(matches!(
            export_in_use(&mut db),
            Err(StoreError::Corrupt(_))
        ));
    }

    /// Today is an ISO date.
    #[test]
    fn today_is_a_date() {
        let (mut db, _) = paper();
        let t = today(&mut db).unwrap();
        assert_eq!(t.len(), 10);
        assert_eq!(&t[4..5], "-");
    }
}
