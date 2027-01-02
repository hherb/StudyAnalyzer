//! The work the next launch names if the app is ended while it runs (design
//! 2027-01-01, §6). An answer is stored only when it ends and a PICO run only
//! when it is done, so one cut off with the app (iOS ends an app it needs the
//! memory of) would vanish without a word. While one runs, a row in
//! `settings` says so, one row per kind. Only one PICO run is going at a
//! time; of two answers going at once (the app does not refuse a second) the
//! row names the later one, and is gone once that one ends.

use bmlib::db::{execute, transaction, Db, Value};
use serde::{Deserialize, Serialize};

use crate::config::{RUNNING_ANSWER_KEY, RUNNING_PICO_KEY};
use crate::store::{
    delete_setting, get_setting, paper_by_id, paper_title, set_setting, StoreError,
};

/// A piece of work that stores nothing until it ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Work {
    /// An answer to a question about a paper.
    Answer {
        /// The paper asked about.
        paper_id: String,
        /// The question, to put back in its box.
        question: String,
    },
    /// A PICO extraction of a paper.
    Pico {
        /// The paper.
        paper_id: String,
    },
}

impl Work {
    /// The `settings` row this kind of work is kept in while it runs.
    fn key(&self) -> &'static str {
        match self {
            Work::Answer { .. } => RUNNING_ANSWER_KEY,
            Work::Pico { .. } => RUNNING_PICO_KEY,
        }
    }

    /// The row's value.
    fn row(&self) -> Result<String, StoreError> {
        serde_json::to_string(self).map_err(|e| StoreError::Invalid(format!("running work: {e}")))
    }
}

/// Which kind of work was interrupted; served as `answer` or `pico`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    /// An answer.
    Answer,
    /// A PICO extraction.
    Pico,
}

/// Work that was running when the app was ended, for the next launch to name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Interrupted {
    /// What it was.
    pub kind: WorkKind,
    /// The paper it was about.
    pub paper_id: String,
    /// That paper's title.
    pub title: String,
    /// An answer's question; none for PICO.
    pub question: Option<String>,
}

/// Records that `work` began. Call [`ended`] when it ends, however it ends.
///
/// # Errors
///
/// A database failure.
pub fn began(db: &mut dyn Db, work: &Work) -> Result<(), StoreError> {
    set_setting(db, work.key(), &work.row()?)
}

/// Records that `work` ended. The row of later work of the same kind is
/// left alone (an answer that ends after the next one began).
///
/// # Errors
///
/// A database failure.
pub fn ended(db: &mut dyn Db, work: &Work) -> Result<(), StoreError> {
    let row = work.row()?;
    transaction(db, |tx| {
        execute(
            tx,
            "DELETE FROM settings WHERE key = ? AND value = ?",
            &[Value::from(work.key()), Value::from(row.as_str())],
        )?;
        Ok(())
    })?;
    Ok(())
}

/// The work that began and never ended, the answer first, and forgets it: a
/// second call gives nothing. Call it once at launch, before any work can
/// begin. A row that cannot be read is removed and logged; work on a paper
/// that is no longer stored is left out. The rows are forgotten only once
/// all of them are read: a failure before that keeps them for the next
/// launch. A row that cannot be forgotten is logged, and its work is named
/// again at the next launch.
///
/// # Errors
///
/// A database failure while reading; nothing is forgotten then.
pub fn interrupted(db: &mut dyn Db) -> Result<Vec<Interrupted>, StoreError> {
    let mut out = Vec::new();
    let mut read = Vec::new();
    for key in [RUNNING_ANSWER_KEY, RUNNING_PICO_KEY] {
        let Some(row) = get_setting(db, key)? else {
            continue;
        };
        read.push(key);
        let work = match serde_json::from_str::<Work>(&row) {
            Ok(work) if work.key() == key => work,
            Ok(_) => {
                log::error!("the record of running work in {key} is of another kind; removed");
                continue;
            }
            Err(e) => {
                log::error!("the record of running work in {key} cannot be read; removed: {e}");
                continue;
            }
        };
        let (kind, paper_id, question) = match work {
            Work::Answer { paper_id, question } => (WorkKind::Answer, paper_id, Some(question)),
            Work::Pico { paper_id } => (WorkKind::Pico, paper_id, None),
        };
        let Some(paper) = paper_by_id(db, &paper_id)? else {
            log::info!("work on paper {paper_id} was interrupted, but the paper is gone");
            continue;
        };
        out.push(Interrupted {
            kind,
            title: paper_title(db, &paper)?,
            paper_id,
            question,
        });
    }
    for key in read {
        if let Err(e) = delete_setting(db, key) {
            log::error!("the record of running work in {key} could not be removed: {e}");
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{create_paper, open_memory_store};

    /// A stored paper titled `title`: its id.
    fn paper(db: &mut dyn Db, title: &str) -> String {
        create_paper(db, &Default::default(), Some(title))
            .unwrap()
            .as_str()
            .to_string()
    }

    /// An answer to `question` about `paper_id`.
    fn answer(paper_id: &str, question: &str) -> Work {
        Work::Answer {
            paper_id: paper_id.into(),
            question: question.into(),
        }
    }

    /// Work that began and never ended is named with its paper's title,
    /// once.
    #[test]
    fn interrupted_work_is_named_once() {
        let mut db = open_memory_store().unwrap();
        let p = paper(&mut db, "A trial of X");
        began(&mut db, &answer(&p, "Was it blinded?")).unwrap();
        assert_eq!(
            interrupted(&mut db).unwrap(),
            vec![Interrupted {
                kind: WorkKind::Answer,
                paper_id: p,
                title: "A trial of X".into(),
                question: Some("Was it blinded?".into()),
            }]
        );
        assert!(interrupted(&mut db).unwrap().is_empty());
    }

    /// Work that ended, however it ended, is not named.
    #[test]
    fn ended_work_is_not_named() {
        let mut db = open_memory_store().unwrap();
        let p = paper(&mut db, "T");
        let (a, pico) = (answer(&p, "q"), Work::Pico { paper_id: p });
        began(&mut db, &a).unwrap();
        began(&mut db, &pico).unwrap();
        ended(&mut db, &a).unwrap();
        ended(&mut db, &pico).unwrap();
        ended(&mut db, &pico).unwrap();
        assert!(interrupted(&mut db).unwrap().is_empty());
    }

    /// An older answer that ends after a newer one began does not take the
    /// newer one's row with it.
    #[test]
    fn the_end_of_an_older_answer_keeps_the_newer_row() {
        let mut db = open_memory_store().unwrap();
        let p = paper(&mut db, "T");
        let (older, newer) = (answer(&p, "first"), answer(&p, "second"));
        began(&mut db, &older).unwrap();
        began(&mut db, &newer).unwrap();
        ended(&mut db, &older).unwrap();
        let left = interrupted(&mut db).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].question.as_deref(), Some("second"));
    }

    /// An answer and a PICO run cut off together are both named, the
    /// answer first.
    #[test]
    fn an_answer_and_a_pico_run_are_both_named() {
        let mut db = open_memory_store().unwrap();
        let (a, b) = (paper(&mut db, "A"), paper(&mut db, "B"));
        began(
            &mut db,
            &Work::Pico {
                paper_id: b.clone(),
            },
        )
        .unwrap();
        began(&mut db, &answer(&a, "q")).unwrap();
        let left = interrupted(&mut db).unwrap();
        assert_eq!(
            left.iter()
                .map(|i| (i.kind, i.title.as_str(), i.question.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                (WorkKind::Answer, "A", Some("q")),
                (WorkKind::Pico, "B", None)
            ]
        );
        assert_eq!(left[1].paper_id, b);
    }

    /// A row that cannot be read, or that names the other kind, is removed
    /// and does not hide the other row.
    #[test]
    fn an_unreadable_row_is_removed_and_hides_nothing() {
        let mut db = open_memory_store().unwrap();
        let p = paper(&mut db, "T");
        set_setting(&mut db, RUNNING_ANSWER_KEY, "not json").unwrap();
        began(
            &mut db,
            &Work::Pico {
                paper_id: p.clone(),
            },
        )
        .unwrap();
        let left = interrupted(&mut db).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].kind, WorkKind::Pico);
        assert_eq!(get_setting(&mut db, RUNNING_ANSWER_KEY).unwrap(), None);

        let pico_row = serde_json::to_string(&Work::Pico { paper_id: p }).unwrap();
        set_setting(&mut db, RUNNING_ANSWER_KEY, &pico_row).unwrap();
        assert!(interrupted(&mut db).unwrap().is_empty());
        assert_eq!(get_setting(&mut db, RUNNING_ANSWER_KEY).unwrap(), None);
    }

    /// Work on a paper that is no longer stored is left out, and its row
    /// removed.
    #[test]
    fn a_paper_no_longer_stored_is_left_out() {
        let mut db = open_memory_store().unwrap();
        began(&mut db, &answer("no-such-paper", "q")).unwrap();
        assert!(interrupted(&mut db).unwrap().is_empty());
        assert_eq!(get_setting(&mut db, RUNNING_ANSWER_KEY).unwrap(), None);
    }

    /// A failure while reading forgets nothing: the next launch names the
    /// work.
    #[test]
    fn a_failed_read_keeps_the_rows() {
        let mut db = open_memory_store().unwrap();
        let (a, b) = (paper(&mut db, "A"), paper(&mut db, "B"));
        began(&mut db, &answer(&a, "q")).unwrap();
        began(&mut db, &Work::Pico { paper_id: b }).unwrap();
        // With the table of papers away, looking a paper up fails.
        execute(&mut db, "ALTER TABLE papers RENAME TO papers_away", &[]).unwrap();
        assert!(interrupted(&mut db).is_err());
        execute(&mut db, "ALTER TABLE papers_away RENAME TO papers", &[]).unwrap();
        assert_eq!(interrupted(&mut db).unwrap().len(), 2);
    }

    /// The webview is sent the kind as `answer` or `pico`.
    #[test]
    fn the_kind_is_served_in_lower_case() {
        assert_eq!(
            serde_json::to_value([WorkKind::Answer, WorkKind::Pico]).unwrap(),
            serde_json::json!(["answer", "pico"])
        );
    }
}
