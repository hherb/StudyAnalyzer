//! Named reviewers (design 2026-12-04): who is appraising, with the
//! expertise they declare. The first reviewer added takes the appraisals and
//! first-shown marks made before there were reviewers, and becomes current.
//! The current reviewer is the `current_reviewer` setting. A reviewer's consent
//! to the export of their appraisals (design §5) is kept with them.

use bmlib::db::{execute, fetch_all, fetch_one, transaction_with, Db, Row, Value};
use serde::Serialize;
use std::sync::Once;
use uuid::Uuid;

use crate::config::{
    CHOOSE_REVIEWER_FIRST, CONSENT_TEXT, CONSENT_VERSION, CURRENT_REVIEWER_KEY, EXPERTISE_LEVELS,
    REVIEWER_NAME_MAX_CHARS,
};
use crate::pico_store::{optional, text_of};
use crate::store::{get_setting, last_id, set_setting, StoreError};

/// A reviewer's row id, kept apart from run, appraisal and other row ids so
/// that swapping them is a compile error. Only the core builds one: from a
/// stored row, a new reviewer, or a number the webview sent once
/// [`stored_reviewer`] has found it stored. It is not `Deserialize`, so no
/// command can take one unchecked. It goes to the webview as a bare number
/// (`serde(transparent)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ReviewerId(pub(crate) i64);

impl ReviewerId {
    /// The row id as the bare number the webview sends back, for tests that
    /// call a command as the webview would.
    pub fn get(self) -> i64 {
        self.0
    }
}

impl std::fmt::Display for ReviewerId {
    /// The bare row id, as logs have always shown it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<ReviewerId> for Value {
    /// Binds the row id in SQL.
    fn from(id: ReviewerId) -> Value {
        Value::from(id.0)
    }
}

/// One reviewer as the webview sees them. The UUID stays in the core.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reviewer {
    /// The row id.
    pub id: ReviewerId,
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
    /// Whether the consent they gave was to an earlier text, so the next
    /// export asks again (and `consented_at` is `None`).
    pub consent_outdated: bool,
    /// Whether their name may be written into an exported file.
    pub name_in_export: bool,
    /// Whether they are blind to the machine's verdicts (Overview design
    /// 2026-12-07, §5); on until they turn it off.
    pub blind: bool,
}

/// The reviewers, who is current, and whether to ask who is appraising.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewersView {
    /// Every reviewer, oldest first.
    pub reviewers: Vec<Reviewer>,
    /// The current reviewer's id, if the setting names a stored reviewer.
    pub current: Option<ReviewerId>,
    /// Whether the reader must choose before appraising.
    pub ask: bool,
    /// What a reviewer agrees to before an export ([`CONSENT_TEXT`]).
    pub consent_text: &'static str,
}

/// The columns [`reviewer_of`] reads.
const REVIEWER_COLUMNS: &str =
    "id, uuid, name, expertise, created_at, consented_at, consent_version, name_in_export, blind";

/// Logs the first consent to an earlier text read this launch.
static OUTDATED_LOGGED: Once = Once::new();

/// Reads a reviewer from a row of `reviewers`.
fn reviewer_of(r: &Row) -> Result<Reviewer, StoreError> {
    let version = match r.get("consent_version")? {
        Value::Null => None,
        Value::Int(v) => Some(*v),
        other => {
            return Err(StoreError::Corrupt(format!(
                "reviewer consent_version is not a number: {other:?}"
            )))
        }
    };
    let current = version == Some(i64::from(CONSENT_VERSION));
    let consented_at = if current {
        optional(r, "consented_at", text_of).map_err(StoreError::Corrupt)?
    } else {
        None
    };
    let outdated = version.filter(|_| !current);
    if let Some(v) = outdated {
        OUTDATED_LOGGED.call_once(|| {
            log::info!("a reviewer agreed to consent text {v}, not {CONSENT_VERSION}: asked again")
        });
    }
    let consent_outdated = outdated.is_some();
    let blind = match r.get_i64("blind")? {
        0 => false,
        1 => true,
        other => {
            return Err(StoreError::Corrupt(format!(
                "reviewer blind is not 0 or 1: {other}"
            )))
        }
    };
    Ok(Reviewer {
        id: ReviewerId(r.get_i64("id")?),
        uuid: r.get_str("uuid")?.to_string(),
        name: r.get_str("name")?.to_string(),
        expertise: r.get_str("expertise")?.to_string(),
        created_at: r.get_str("created_at")?.to_string(),
        // A tick given with an earlier text is no tick: it was not agreed with this one.
        name_in_export: consented_at.is_some() && r.get_i64("name_in_export")? != 0,
        consented_at,
        consent_outdated,
        blind,
    })
}

/// Checks a name and expertise; returns the trimmed name and its unique key
/// (the trimmed name in lower case). `own_id` is the reviewer being renamed,
/// who may keep their own name. Refusals are [`StoreError::Invalid`] with a
/// message for the user; nothing is cut.
fn checked(
    db: &mut dyn Db,
    own_id: Option<ReviewerId>,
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
        if Some(ReviewerId(row.get_i64("id")?)) != own_id {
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
pub fn add_reviewer(
    db: &mut dyn Db,
    name: &str,
    expertise: &str,
) -> Result<ReviewerId, StoreError> {
    add(db, name, expertise, false)
}

/// As [`add_reviewer`], and the new reviewer becomes current whether or not
/// they are the first, in the same transaction: an add that fails chooses
/// nobody, and one that is stored is never left unchosen.
pub fn add_chosen_reviewer(
    db: &mut dyn Db,
    name: &str,
    expertise: &str,
) -> Result<ReviewerId, StoreError> {
    add(db, name, expertise, true)
}

/// [`add_reviewer`]'s write; with `choose` the new reviewer becomes current
/// even when they are not the first.
fn add(
    db: &mut dyn Db,
    name: &str,
    expertise: &str,
    choose: bool,
) -> Result<ReviewerId, StoreError> {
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
        let id = ReviewerId(last_id(tx)?);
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
/// [`add_reviewer`]. A consent that lets their name into an exported file
/// covers the name shown when it was given (#179), so a change of the
/// trimmed name (case included) withdraws it whole: the next export asks
/// again. No such reviewer is [`StoreError::NotFound`].
pub fn update_reviewer(
    db: &mut dyn Db,
    id: ReviewerId,
    name: &str,
    expertise: &str,
) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        let before = reviewer(tx, id)?;
        let (name, key) = checked(tx, Some(id), name, expertise)?;
        let renamed = name != before.name;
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
        if renamed && before.name_in_export {
            withdraw(tx, id)?;
            log::info!("reviewer {id} renamed: the consent with their name is withdrawn");
        }
        log::info!("reviewer {id} updated");
        Ok(())
    })
}

/// Sets whether reviewer `id` is blind to the machine's verdicts. No such
/// reviewer is [`StoreError::NotFound`].
pub fn set_blinding(db: &mut dyn Db, id: ReviewerId, blind: bool) -> Result<(), StoreError> {
    exists(db, id)?;
    execute(
        db,
        "UPDATE reviewers SET blind = ? WHERE id = ?",
        &[Value::from(blind), Value::from(id)],
    )?;
    log::info!(
        "reviewer {id}: blinding {}",
        if blind { "on" } else { "off" }
    );
    Ok(())
}

/// The id of stored reviewer `raw`, a number the webview sent; no such
/// reviewer is [`StoreError::NotFound`]. The one way a command turns a number
/// into a [`ReviewerId`].
pub fn stored_reviewer(db: &mut dyn Db, raw: i64) -> Result<ReviewerId, StoreError> {
    let id = ReviewerId(raw);
    exists(db, id)?;
    Ok(id)
}

/// Fails with [`StoreError::NotFound`] unless reviewer `id` is stored.
fn exists(db: &mut dyn Db, id: ReviewerId) -> Result<(), StoreError> {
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
pub fn reviewer(db: &mut dyn Db, id: ReviewerId) -> Result<Reviewer, StoreError> {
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
pub fn give_consent(
    db: &mut dyn Db,
    id: ReviewerId,
    name_in_export: bool,
) -> Result<(), StoreError> {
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
pub fn withdraw_consent(db: &mut dyn Db, id: ReviewerId) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        withdraw(tx, id)?;
        log::info!("reviewer {id} withdrew their consent");
        Ok(())
    })
}

/// Clears reviewer `id`'s consent and name tick; the caller holds the
/// transaction and has checked they exist.
fn withdraw(db: &mut dyn Db, id: ReviewerId) -> Result<(), StoreError> {
    execute(
        db,
        "UPDATE reviewers SET consented_at = NULL, consent_version = NULL, name_in_export = 0
         WHERE id = ?",
        &[Value::from(id)],
    )?;
    Ok(())
}

/// The current reviewer's id when the setting names a stored reviewer;
/// otherwise `None`, with a warning if the setting held anything. A failure
/// to read the database is returned, never taken for "no such reviewer".
pub fn current_reviewer(db: &mut dyn Db) -> Result<Option<ReviewerId>, StoreError> {
    let Some(value) = get_setting(db, CURRENT_REVIEWER_KEY)? else {
        return Ok(None);
    };
    if let Ok(id) = value.parse::<i64>().map(ReviewerId) {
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
pub fn choose_reviewer(db: &mut dyn Db, id: ReviewerId) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        exists(tx, id)?;
        set_setting(tx, CURRENT_REVIEWER_KEY, &id.to_string())?;
        log::info!("reviewer {id} chosen");
        Ok(())
    })
}

/// The reviewers and who is current, read in one transaction so `current`
/// is always one of them. `ask` is true when none is current, or when there
/// are several and the reviewer `confirmed` this launch (the one chosen in
/// it, if any) is not the current one.
pub fn reviewers_view(
    db: &mut dyn Db,
    confirmed: Option<ReviewerId>,
) -> Result<ReviewersView, StoreError> {
    transaction_with(db, |tx| {
        let reviewers = reviewers(tx)?;
        let current = current_reviewer(tx)?;
        let ask = current.is_none() || (reviewers.len() > 1 && confirmed != current);
        Ok(ReviewersView {
            reviewers,
            current,
            ask,
            consent_text: CONSENT_TEXT,
        })
    })
}

/// The id of the reviewer appraising now, or
/// `Invalid(CHOOSE_REVIEWER_FIRST)` exactly when [`reviewers_view`] would ask.
pub fn appraising(
    db: &mut dyn Db,
    confirmed: Option<ReviewerId>,
) -> Result<ReviewerId, StoreError> {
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
    pub(crate) fn me(c: &mut Connection) -> ReviewerId {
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

    /// A new reviewer is blind.
    #[test]
    fn a_new_reviewer_is_blind() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        assert!(reviewer(&mut c, a).unwrap().blind);
    }

    /// A reviewer stored before migration 20 is blind after it, as migration
    /// 20 promises (#187).
    #[test]
    fn migration_20_keeps_existing_reviewers_blind() {
        let mut c = bmlib::db::open_memory().unwrap();
        bmlib::db::run_migrations(
            &mut c,
            crate::schema::migrations().into_iter().take(19).collect(),
        )
        .unwrap();
        // As version 19's code stored it: no blind column yet.
        let blind = "SELECT 1 AS one FROM pragma_table_info('reviewers') WHERE name = 'blind'";
        assert!(fetch_one(&mut c, blind, &[]).unwrap().is_none());
        execute(
            &mut c,
            "INSERT INTO reviewers (uuid, name, name_key, expertise)
             VALUES ('00000000-0000-4000-8000-000000000000', 'Ada', 'ada', 'trainee')",
            &[],
        )
        .unwrap();
        bmlib::db::run_migrations(&mut c, crate::schema::migrations()).unwrap();
        let ada = reviewers(&mut c).unwrap();
        assert_eq!(ada.len(), 1);
        assert!(ada[0].blind);
    }

    /// Blinding is kept per reviewer and can be turned back on.
    #[test]
    fn set_blinding_is_kept_per_reviewer() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        let b = add_reviewer(&mut c, "Ben", "specialist").unwrap();
        set_blinding(&mut c, a, false).unwrap();
        assert!(!reviewer(&mut c, a).unwrap().blind);
        assert!(reviewer(&mut c, b).unwrap().blind);
        set_blinding(&mut c, a, true).unwrap();
        assert!(reviewer(&mut c, a).unwrap().blind);
    }

    /// No such reviewer is `NotFound`.
    #[test]
    fn set_blinding_of_no_reviewer_is_not_found() {
        let mut c = open_memory_store().unwrap();
        assert!(matches!(
            set_blinding(&mut c, ReviewerId(999), false),
            Err(StoreError::NotFound(_))
        ));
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
            give_consent(&mut c, ReviewerId(99), true),
            withdraw_consent(&mut c, ReviewerId(99)),
            reviewer(&mut c, ReviewerId(99)).map(|_| ()),
        ] {
            assert!(matches!(refused, Err(StoreError::NotFound(_))));
        }
        assert_eq!(
            reviewers_view(&mut c, None).unwrap().consent_text,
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
            update_reviewer(&mut c, ReviewerId(99), "Zed", "student"),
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
            assert!(reviewers_view(&mut c, Some(ReviewerId(99))).unwrap().ask);
        }
    }

    /// `appraising` refuses exactly when the view asks: with several
    /// reviewers, unless the one confirmed this launch is the current one.
    #[test]
    fn the_gate() {
        let mut c = open_memory_store().unwrap();
        let refused = |r: Result<ReviewerId, StoreError>| matches!(r, Err(StoreError::Invalid(m)) if m == CHOOSE_REVIEWER_FIRST);
        assert!(refused(appraising(&mut c, Some(ReviewerId(1)))));
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        assert_eq!(appraising(&mut c, None).unwrap(), a);
        assert!(!reviewers_view(&mut c, None).unwrap().ask);
        let b = add_reviewer(&mut c, "Ben", "trainee").unwrap();
        assert!(refused(appraising(&mut c, None)));
        assert_eq!(appraising(&mut c, Some(a)).unwrap(), a);
        choose_reviewer(&mut c, b).unwrap();
        assert_eq!(appraising(&mut c, Some(b)).unwrap(), b);
        // A current reviewer set by another writer than the one confirmed asks.
        assert!(refused(appraising(&mut c, Some(a))));
        assert!(reviewers_view(&mut c, Some(a)).unwrap().ask);
        assert!(matches!(
            choose_reviewer(&mut c, ReviewerId(99)),
            Err(StoreError::NotFound(_))
        ));
    }

    /// A consent to an earlier text reads as outdated, not as none given;
    /// one never given, withdrawn or current is not outdated (#180).
    #[test]
    fn a_consent_to_an_earlier_text_is_outdated() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        let outdated = |c: &mut Connection| reviewer(c, a).unwrap().consent_outdated;
        assert!(!outdated(&mut c));
        give_consent(&mut c, a, true).unwrap();
        assert!(!outdated(&mut c));
        execute(&mut c, "UPDATE reviewers SET consent_version = 0", &[]).unwrap();
        assert!(outdated(&mut c));
        assert_eq!(reviewer(&mut c, a).unwrap().consented_at, None);
        give_consent(&mut c, a, false).unwrap();
        assert!(!outdated(&mut c));
        execute(&mut c, "UPDATE reviewers SET consent_version = 0", &[]).unwrap();
        withdraw_consent(&mut c, a).unwrap();
        assert!(!outdated(&mut c));
        // A version that is not a number is damage, never "no consent".
        execute(&mut c, "UPDATE reviewers SET consent_version = 'x'", &[]).unwrap();
        assert!(matches!(reviewer(&mut c, a), Err(StoreError::Corrupt(_))));
    }

    /// A number the webview sends becomes an id only when it is stored.
    #[test]
    fn a_sent_id_is_checked_against_the_store() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        assert_eq!(stored_reviewer(&mut c, a.get()).unwrap(), a);
        assert!(matches!(
            stored_reviewer(&mut c, a.get() + 1),
            Err(StoreError::NotFound(_))
        ));
    }

    /// A rename withdraws a consent that lets the name into a file (#179);
    /// an expertise change, the same name, or a consent without the name
    /// keeps it.
    #[test]
    fn a_rename_withdraws_a_consent_with_the_name() {
        let mut c = open_memory_store().unwrap();
        let a = add_reviewer(&mut c, "Ada", "trainee").unwrap();
        let read = |c: &mut Connection| {
            let r = reviewer(c, a).unwrap();
            (r.consented_at.is_some(), r.name_in_export)
        };
        give_consent(&mut c, a, true).unwrap();
        update_reviewer(&mut c, a, " Ada ", "specialist").unwrap();
        assert_eq!(read(&mut c), (true, true));
        update_reviewer(&mut c, a, "ada", "specialist").unwrap();
        assert_eq!(read(&mut c), (false, false));
        give_consent(&mut c, a, false).unwrap();
        update_reviewer(&mut c, a, "Ada Lovelace", "specialist").unwrap();
        assert_eq!(read(&mut c), (true, false));
    }

    /// The name limit counts characters, not bytes; NFC and NFD forms of a
    /// name are two names, as `to_lowercase` does not normalise.
    #[test]
    fn the_name_limit_counts_characters() {
        let mut c = open_memory_store().unwrap();
        add_reviewer(&mut c, &"é".repeat(80), "student").unwrap();
        assert!(matches!(
            add_reviewer(&mut c, &"é".repeat(81), "student"),
            Err(StoreError::Invalid(_))
        ));
        add_reviewer(&mut c, "\u{c9}mile", "student").unwrap();
        add_reviewer(&mut c, "E\u{301}mile", "student").unwrap();
        assert_eq!(reviewers(&mut c).unwrap().len(), 3);
    }
}
