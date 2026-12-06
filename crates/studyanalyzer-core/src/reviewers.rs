//! Named reviewers (design 2026-12-04): who is appraising, with the
//! expertise they declare. The first reviewer added takes the appraisals and
//! first-shown marks made before there were reviewers, and becomes current.
//! The current reviewer is the `current_reviewer` setting. A reviewer's consent
//! to the export of their appraisals (design §5) is kept with them.

use bmlib::db::{execute, fetch_all, fetch_one, transaction_with, Db, Row, Value};
use serde::Serialize;
use uuid::Uuid;

use crate::config::{
    CHOOSE_REVIEWER_FIRST, CONSENT_TEXT, CONSENT_VERSION, CURRENT_REVIEWER_KEY, EXPERTISE_LEVELS,
    REVIEWER_NAME_MAX_CHARS,
};
use crate::pico_store::{optional, text_of};
use crate::store::{get_setting, last_id, set_setting, StoreError};

/// One reviewer as the webview sees them. The UUID stays in the core.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reviewer {
    /// The row id.
    pub id: i64,
    /// The private identifier; never sent to the webview.
    #[serde(skip)]
    pub uuid: String,
    /// The name as the reader typed it, trimmed.
    pub name: String,
    /// The declared expertise, one of [`EXPERTISE_LEVELS`].
    pub expertise: String,
    /// When the reviewer was added (UTC, SQLite's text form).
    pub created_at: String,
    /// When they agreed to the current consent text ([`CONSENT_TEXT`]);
    /// `None` when they have not, withdrew, or agreed to an earlier text.
    pub consented_at: Option<String>,
    /// Whether their name may be written into an exported file.
    pub name_in_export: bool,
}

/// The reviewers, who is current, and whether to ask who is appraising.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewersView {
    /// Every reviewer, oldest first.
    pub reviewers: Vec<Reviewer>,
    /// The current reviewer's id, if the setting names a stored reviewer.
    pub current: Option<i64>,
    /// Whether the reader must choose before appraising.
    pub ask: bool,
    /// What a reviewer agrees to before an export ([`CONSENT_TEXT`]).
    pub consent_text: &'static str,
}

/// The columns [`reviewer_of`] reads.
const REVIEWER_COLUMNS: &str =
    "id, uuid, name, expertise, created_at, consented_at, consent_version, name_in_export";

/// Reads a reviewer from a row of `reviewers`.
fn reviewer_of(r: &Row) -> Result<Reviewer, StoreError> {
    let consented_at = if r.get("consent_version")?.as_i64() == Some(i64::from(CONSENT_VERSION)) {
        optional(r, "consented_at", text_of).map_err(StoreError::Corrupt)?
    } else {
        None
    };
    Ok(Reviewer {
        id: r.get_i64("id")?,
        uuid: r.get_str("uuid")?.to_string(),
        name: r.get_str("name")?.to_string(),
        expertise: r.get_str("expertise")?.to_string(),
        created_at: r.get_str("created_at")?.to_string(),
        // A tick given with an earlier text is no tick: it was not agreed with this one.
        name_in_export: consented_at.is_some() && r.get_i64("name_in_export")? != 0,
        consented_at,
    })
}

/// Checks a name and expertise; returns the trimmed name and its unique key
/// (the trimmed name in lower case). `own_id` is the reviewer being renamed,
/// who may keep their own name. Refusals are [`StoreError::Invalid`] with a
/// message for the user; nothing is cut.
fn checked(
    db: &mut dyn Db,
    own_id: Option<i64>,
    name: &str,
    expertise: &str,
) -> Result<(String, String), StoreError> {
    let name = name.trim();
    let refuse = |why: String| {
        log::info!("reviewer refused: {why}");
        Err(StoreError::Invalid(why))
    };
    if name.is_empty() {
        return refuse("A reviewer needs a name.".into());
    }
    if name.chars().count() > REVIEWER_NAME_MAX_CHARS {
        return refuse(format!(
            "A reviewer's name can be at most {REVIEWER_NAME_MAX_CHARS} characters."
        ));
    }
    if !EXPERTISE_LEVELS.contains(&expertise) {
        return refuse(format!(
            "Expertise must be one of: {}.",
            EXPERTISE_LEVELS.join(", ")
        ));
    }
    let key = name.to_lowercase();
    let held = fetch_one(
        db,
        "SELECT id, name FROM reviewers WHERE name_key = ?",
        &[Value::from(key.as_str())],
    )?;
    if let Some(row) = held {
        if Some(row.get_i64("id")?) != own_id {
            return refuse(format!(
                "There is already a reviewer named {}.",
                row.get_str("name")?
            ));
        }
    }
    Ok((name.to_string(), key))
}

/// Adds a reviewer and returns their id. The first reviewer also takes every
/// appraisal and shown mark that has none, and becomes current, in the same
/// transaction. A refused name or expertise is [`StoreError::Invalid`].
pub fn add_reviewer(db: &mut dyn Db, name: &str, expertise: &str) -> Result<i64, StoreError> {
    add(db, name, expertise, false)
}

/// As [`add_reviewer`], and the new reviewer becomes current whether or not
/// they are the first, in the same transaction: an add that fails chooses
/// nobody, and one that is stored is never left unchosen.
pub fn add_chosen_reviewer(
    db: &mut dyn Db,
    name: &str,
    expertise: &str,
) -> Result<i64, StoreError> {
    add(db, name, expertise, true)
}

/// [`add_reviewer`]'s write; with `choose` the new reviewer becomes current
/// even when they are not the first.
fn add(db: &mut dyn Db, name: &str, expertise: &str, choose: bool) -> Result<i64, StoreError> {
    transaction_with(db, |tx| {
        let (name, key) = checked(tx, None, name, expertise)?;
        let first = fetch_all(tx, "SELECT id FROM reviewers LIMIT 1", &[])?.is_empty();
        execute(
            tx,
            "INSERT INTO reviewers (uuid, name, name_key, expertise) VALUES (?, ?, ?, ?)",
            &[
                Value::from(Uuid::new_v4().to_string()),
                Value::from(name.as_str()),
                Value::from(key),
                Value::from(expertise),
            ],
        )?;
        let id = last_id(tx)?;
        if first {
            for table in ["evidence_appraisals", "evidence_shown_marks"] {
                execute(
                    tx,
                    &format!("UPDATE {table} SET reviewer_id = ? WHERE reviewer_id IS NULL"),
                    &[Value::from(id)],
                )?;
            }
        }
        if first || choose {
            set_setting(tx, CURRENT_REVIEWER_KEY, &id.to_string())?;
        }
        log::info!("reviewer {id} added (first: {first}, chosen: {choose})");
        Ok(id)
    })
}

/// Renames a reviewer and sets their expertise; the same checks as
/// [`add_reviewer`]. No such reviewer is [`StoreError::NotFound`].
pub fn update_reviewer(
    db: &mut dyn Db,
    id: i64,
    name: &str,
    expertise: &str,
) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        let (name, key) = checked(tx, Some(id), name, expertise)?;
        execute(
            tx,
            "UPDATE reviewers SET name = ?, name_key = ?, expertise = ? WHERE id = ?",
            &[
                Value::from(name),
                Value::from(key),
                Value::from(expertise),
                Value::from(id),
            ],
        )?;
        log::info!("reviewer {id} updated");
        Ok(())
    })
}

/// Fails with [`StoreError::NotFound`] unless reviewer `id` is stored.
fn exists(db: &mut dyn Db, id: i64) -> Result<(), StoreError> {
    match fetch_one(
        db,
        "SELECT id FROM reviewers WHERE id = ?",
        &[Value::from(id)],
    )? {
        Some(_) => Ok(()),
        None => Err(StoreError::NotFound(format!("reviewer {id}"))),
    }
}

/// Every reviewer, oldest first.
pub fn reviewers(db: &mut dyn Db) -> Result<Vec<Reviewer>, StoreError> {
    fetch_all(
        db,
        &format!("SELECT {REVIEWER_COLUMNS} FROM reviewers ORDER BY id"),
        &[],
    )?
    .iter()
    .map(reviewer_of)
    .collect()
}

/// Reviewer `id`, or [`StoreError::NotFound`].
pub fn reviewer(db: &mut dyn Db, id: i64) -> Result<Reviewer, StoreError> {
    fetch_one(
        db,
        &format!("SELECT {REVIEWER_COLUMNS} FROM reviewers WHERE id = ?"),
        &[Value::from(id)],
    )?
    .map(|r| reviewer_of(&r))
    .transpose()?
    .ok_or_else(|| StoreError::NotFound(format!("reviewer {id}")))
}

/// Records that reviewer `id` agrees now to the current consent text
/// ([`CONSENT_VERSION`]), and whether their name may be in an exported file.
/// Called again to change that tick, it stamps the time again: the time is
/// when this text and this tick were agreed. No such reviewer is
/// [`StoreError::NotFound`].
pub fn give_consent(db: &mut dyn Db, id: i64, name_in_export: bool) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        execute(
            tx,
            "UPDATE reviewers SET consented_at = datetime('now'), consent_version = ?,
                                  name_in_export = ? WHERE id = ?",
            &[
                Value::from(i64::from(CONSENT_VERSION)),
                Value::from(name_in_export),
                Value::from(id),
            ],
        )?;
        log::info!("reviewer {id} consented to text {CONSENT_VERSION} (name: {name_in_export})");
        Ok(())
    })
}

/// Withdraws reviewer `id`'s consent, and their name's with it: no export
/// until they agree again. Files already written stay where they were sent.
/// No such reviewer is [`StoreError::NotFound`].
pub fn withdraw_consent(db: &mut dyn Db, id: i64) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        execute(
            tx,
            "UPDATE reviewers SET consented_at = NULL, consent_version = NULL, name_in_export = 0
             WHERE id = ?",
            &[Value::from(id)],
        )?;
        log::info!("reviewer {id} withdrew their consent");
        Ok(())
    })
}

/// The current reviewer's id when the setting names a stored reviewer;
/// otherwise `None`, with a warning if the setting held anything. A failure
/// to read the database is returned, never taken for "no such reviewer".
pub fn current_reviewer(db: &mut dyn Db) -> Result<Option<i64>, StoreError> {
    let Some(value) = get_setting(db, CURRENT_REVIEWER_KEY)? else {
        return Ok(None);
    };
    if let Ok(id) = value.parse::<i64>() {
        match exists(db, id) {
            Ok(()) => return Ok(Some(id)),
            Err(StoreError::NotFound(_)) => {}
            Err(e) => return Err(e),
        }
    }
    log::warn!("the current reviewer setting {value:?} names no stored reviewer");
    Ok(None)
}

/// Makes reviewer `id` current. No such reviewer is [`StoreError::NotFound`].
pub fn choose_reviewer(db: &mut dyn Db, id: i64) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        set_setting(tx, CURRENT_REVIEWER_KEY, &id.to_string())?;
        log::info!("reviewer {id} chosen");
        Ok(())
    })
}

/// The reviewers and who is current. `ask` is true when none is current, or
/// when there are several and the reader has not `confirmed` the choice.
pub fn reviewers_view(db: &mut dyn Db, confirmed: bool) -> Result<ReviewersView, StoreError> {
    let reviewers = reviewers(db)?;
    let current = current_reviewer(db)?;
    let ask = current.is_none() || (reviewers.len() > 1 && !confirmed);
    Ok(ReviewersView {
        reviewers,
        current,
        ask,
        consent_text: CONSENT_TEXT,
    })
}

/// The id of the reviewer appraising now, or
/// `Invalid(CHOOSE_REVIEWER_FIRST)` exactly when [`reviewers_view`] would ask.
pub fn appraising(db: &mut dyn Db, confirmed: bool) -> Result<i64, StoreError> {
    let view = reviewers_view(db, confirmed)?;
    match view.current {
        Some(id) if !view.ask => Ok(id),
        _ => Err(StoreError::Invalid(CHOOSE_REVIEWER_FIRST.into())),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rusqlite::Connection;

    use crate::store::{open_memory_store, set_setting};

    /// The first reviewer's id, adding Ada (a trainee) when there is none.
    pub(crate) fn me(c: &mut Connection) -> i64 {
        match reviewers(c).unwrap().first() {
            Some(r) => r.id,
            None => add_reviewer(c, "Ada", "trainee").unwrap(),
        }
    }

    /// Fields are kept as given; UUIDs are lower-case 36 characters and differ.
    #[test]
    fn a_reviewer_is_added_and_listed() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        let b = add_reviewer(&mut c, "Ben", "specialist").unwrap();
        let all = reviewers(&mut c).unwrap();
        assert_eq!(all.iter().map(|r| r.id).collect::<Vec<_>>(), vec![a, b]);
        assert_eq!(all[0].name, "Ada");
        assert_eq!(all[0].expertise, "trainee");
        assert!(!all[0].created_at.is_empty());
        assert_eq!(all[0].uuid.len(), 36);
        assert_eq!(all[0].uuid, all[0].uuid.to_lowercase());
        assert_ne!(all[0].uuid, all[1].uuid);
    }

    /// A reviewer has not consented until they do; giving it again changes
    /// the name tick, and withdrawing clears both. A consent to an earlier
    /// text reads as none, its name tick too, and no such reviewer is
    /// `NotFound`.
    #[test]
    fn consent_is_given_changed_and_withdrawn() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        let read = |c: &mut Connection| {
            let r = reviewer(c, a).unwrap();
            (r.consented_at.is_some(), r.name_in_export)
        };
        assert_eq!(read(&mut c), (false, false));
        give_consent(&mut c, a, false).unwrap();
        assert_eq!(read(&mut c), (true, false));
        give_consent(&mut c, a, true).unwrap();
        assert_eq!(read(&mut c), (true, true));
        assert_eq!(reviewers(&mut c).unwrap()[0], reviewer(&mut c, a).unwrap());
        execute(&mut c, "UPDATE reviewers SET consent_version = 0", &[]).unwrap();
        assert_eq!(read(&mut c), (false, false));
        give_consent(&mut c, a, true).unwrap();
        withdraw_consent(&mut c, a).unwrap();
        assert_eq!(read(&mut c), (false, false));
        for refused in [
            give_consent(&mut c, 99, true),
            withdraw_consent(&mut c, 99),
            reviewer(&mut c, 99).map(|_| ()),
        ] {
            assert!(matches!(refused, Err(StoreError::NotFound(_))));
        }
        assert_eq!(
            reviewers_view(&mut c, true).unwrap().consent_text,
            CONSENT_TEXT
        );
    }

    /// Bad names and expertise are refused and store nothing; edge sizes pass.
    #[test]
    fn a_name_is_checked() {
        let mut c = open_memory_store().unwrap();
        let blank = "A reviewer needs a name.";
        let long = "A reviewer's name can be at most 80 characters.";
        for (name, expertise, wording) in [
            ("", "trainee", Some(blank)),
            ("   ", "trainee", Some(blank)),
            (&"a".repeat(81), "trainee", Some(long)),
            ("Ada", "guru", None),
        ] {
            match add_reviewer(&mut c, name, expertise) {
                Err(StoreError::Invalid(m)) => {
                    if let Some(w) = wording {
                        assert_eq!(m, w);
                    }
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(reviewers(&mut c).unwrap().is_empty());
        add_reviewer(&mut c, &"a".repeat(80), "student").unwrap();
        add_reviewer(&mut c, "  Ada  ", "student").unwrap();
        assert_eq!(reviewers(&mut c).unwrap()[1].name, "Ada");
    }

    /// Names are unique ignoring case, including non-ASCII.
    #[test]
    fn names_are_unique_without_case() {
        let mut c = open_memory_store().unwrap();
        let e = add_reviewer(&mut c, "Émile", "student").unwrap();
        match add_reviewer(&mut c, " ÉMILE ", "student") {
            Err(StoreError::Invalid(m)) => assert!(m.contains("Émile"), "{m}"),
            other => panic!("{other:?}"),
        }
        update_reviewer(&mut c, e, "ÉMILE", "trainee").unwrap();
        assert_eq!(reviewers(&mut c).unwrap()[0].name, "ÉMILE");
        let b = add_reviewer(&mut c, "Ben", "student").unwrap();
        assert!(matches!(
            update_reviewer(&mut c, b, "émile", "student"),
            Err(StoreError::Invalid(_))
        ));
        assert!(matches!(
            update_reviewer(&mut c, 99, "Zed", "student"),
            Err(StoreError::NotFound(_))
        ));
    }

    /// Only the first reviewer becomes current.
    #[test]
    fn the_first_reviewer_is_current_and_later_ones_are_not() {
        let mut c = open_memory_store().unwrap();
        assert_eq!(current_reviewer(&mut c).unwrap(), None);
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        assert_eq!(current_reviewer(&mut c).unwrap(), Some(a));
        add_reviewer(&mut c, "Ben", "trainee").unwrap();
        assert_eq!(current_reviewer(&mut c).unwrap(), Some(a));
    }

    /// An add that chooses makes a later reviewer current; a refused one
    /// chooses nobody.
    #[test]
    fn an_add_can_choose() {
        let mut c = open_memory_store().unwrap();
        let a = add_chosen_reviewer(&mut c, "Ada", "trainee").unwrap();
        let b = add_chosen_reviewer(&mut c, "Ben", "trainee").unwrap();
        assert_eq!(current_reviewer(&mut c).unwrap(), Some(b));
        assert!(add_chosen_reviewer(&mut c, "ben", "trainee").is_err());
        assert_eq!(current_reviewer(&mut c).unwrap(), Some(b));
        assert_eq!(
            reviewers(&mut c)
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![a, b]
        );
    }

    /// A setting that names no stored reviewer counts as none, so it asks.
    #[test]
    fn a_setting_naming_no_reviewer_asks() {
        let mut c = open_memory_store().unwrap();
        add_reviewer(&mut c, "Ada", "trainee").unwrap();
        for value in ["x", "99"] {
            set_setting(&mut c, CURRENT_REVIEWER_KEY, value).unwrap();
            assert_eq!(current_reviewer(&mut c).unwrap(), None);
            assert!(reviewers_view(&mut c, true).unwrap().ask);
        }
    }

    /// `appraising` refuses exactly when the view asks.
    #[test]
    fn the_gate() {
        let mut c = open_memory_store().unwrap();
        assert!(matches!(
            appraising(&mut c, true),
            Err(StoreError::Invalid(m)) if m == CHOOSE_REVIEWER_FIRST
        ));
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        assert_eq!(appraising(&mut c, false).unwrap(), a);
        assert!(!reviewers_view(&mut c, false).unwrap().ask);
        let b = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        assert!(matches!(
            appraising(&mut c, false),
            Err(StoreError::Invalid(m)) if m == CHOOSE_REVIEWER_FIRST
        ));
        assert_eq!(appraising(&mut c, true).unwrap(), a);
        choose_reviewer(&mut c, b).unwrap();
        assert_eq!(appraising(&mut c, true).unwrap(), b);
        assert!(matches!(
            choose_reviewer(&mut c, 99),
            Err(StoreError::NotFound(_))
        ));
    }
}
