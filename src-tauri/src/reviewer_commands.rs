//! The four commands that list, add, rename and choose the reviewers of this
//! install (design 2026-12-04). Each returns the whole [`ReviewersView`] after
//! its write, so the webview never patches a copy.
//!
//! Choosing a reviewer (alone or while adding one) also sets
//! `reviewer_confirmed`, the "a reviewer was chosen this launch" flag the
//! appraising gate reads. Who is appraising cannot change while the machine's
//! evidence run goes, because that run was started for the one appraising.

use std::sync::atomic::Ordering;

use studyanalyzer_core::reviewers::{self as core, ReviewersView};
use studyanalyzer_core::store::StoreError;
use tauri::{AppHandle, Runtime};

use crate::commands::{blocking, not_found_is_input};
use crate::error::CommandError;
use crate::state::AppState;

/// What a change of reviewer is refused with while an evidence run goes.
const SWITCH_WAITS: &str =
    "Stop the machine's assessment, or wait for it, before changing who is appraising.";

/// What a request for a reviewer that is not stored is refused with.
const REVIEWER_NOT_STORED: &str = "That reviewer is not stored.";

/// What opens the error when a reviewer was added, chosen or changed but the
/// list could not be read after it.
const REVIEWERS_STORED_UNREAD: &str =
    "The change to the reviewers was stored, but they could not be read again:";

/// The reviewers as the webview sees them now, read with the launch's
/// confirmation flag.
fn view(s: &AppState, db: &mut dyn bmlib::db::Db) -> Result<ReviewersView, CommandError> {
    Ok(core::reviewers_view(
        db,
        s.reviewer_confirmed.load(Ordering::SeqCst),
    )?)
}

/// [`view`] after a write that is stored, read on the write's own
/// connection: a failure to read it says the write is stored, so the reader
/// does not repeat it.
fn stored(s: &AppState, db: &mut dyn bmlib::db::Db) -> Result<ReviewersView, CommandError> {
    view(s, db)
        .map_err(|e| CommandError::new(e.kind, format!("{REVIEWERS_STORED_UNREAD} {}", e.message)))
}

/// Refuses (`invalid_input`, [`SWITCH_WAITS`]) a change of the current
/// reviewer to `to` while an evidence run goes. Choosing who is already
/// current, or the first reviewer, changes nobody, so it passes. `to` is
/// `None` for a reviewer about to be added.
fn switch_allowed(s: &AppState, current: Option<i64>, to: Option<i64>) -> Result<(), CommandError> {
    if s.evidence_stop.busy() && current.is_some() && current != to {
        log::info!("a change of reviewer was refused: an evidence run goes");
        return Err(CommandError::invalid_input(SWITCH_WAITS));
    }
    Ok(())
}

/// The reviewers of this install.
fn reviewers_with(s: &AppState) -> Result<ReviewersView, CommandError> {
    view(s, &mut s.connect()?)
}

/// The reviewers, who is current, and whether to ask who is appraising.
#[tauri::command]
pub async fn reviewers<R: Runtime>(app: AppHandle<R>) -> Result<ReviewersView, CommandError> {
    blocking(app, reviewers_with).await
}

/// Adds a reviewer; with `choose_new`, or as the first ever, they become
/// current (in the add's own transaction) and confirmed. Nobody else is
/// chosen: with a setting that names no reviewer the tab goes on asking. A
/// change of current reviewer while an evidence run goes is refused before
/// anything is added. What the store refuses is `invalid_input`.
fn add_reviewer_with(
    s: &AppState,
    name: &str,
    expertise: &str,
    choose_new: bool,
) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let id = if choose_new {
        switch_allowed(s, core::current_reviewer(&mut db)?, None)?;
        core::add_chosen_reviewer(&mut db, name, expertise)?
    } else {
        core::add_reviewer(&mut db, name, expertise)?
    };
    // What the store did, not a guess at it: the first ever is current too.
    if core::current_reviewer(&mut db)? == Some(id) {
        s.reviewer_confirmed.store(true, Ordering::SeqCst);
    }
    stored(s, &mut db)
}

/// Adds a reviewer with the name and declared expertise given; `choose` makes
/// them the one appraising now.
#[tauri::command]
pub async fn add_reviewer<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    expertise: String,
    choose: bool,
) -> Result<ReviewersView, CommandError> {
    blocking(app, move |s| {
        add_reviewer_with(s, &name, &expertise, choose)
    })
    .await
}

/// Makes reviewer `reviewer_id` the one appraising now, and confirmed;
/// refused as [`switch_allowed`] does and when no such reviewer is stored.
fn choose_reviewer_with(s: &AppState, reviewer_id: i64) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    switch_allowed(s, core::current_reviewer(&mut db)?, Some(reviewer_id))?;
    core::choose_reviewer(&mut db, reviewer_id)
        .map_err(|e| not_found_is_input(e, REVIEWER_NOT_STORED))?;
    s.reviewer_confirmed.store(true, Ordering::SeqCst);
    stored(s, &mut db)
}

/// Makes a stored reviewer the one appraising now; refused while an evidence
/// run goes unless they already are.
#[tauri::command]
pub async fn choose_reviewer<R: Runtime>(
    app: AppHandle<R>,
    reviewer_id: i64,
) -> Result<ReviewersView, CommandError> {
    blocking(app, move |s| choose_reviewer_with(s, reviewer_id)).await
}

/// Renames reviewer `reviewer_id` and sets their expertise.
fn update_reviewer_with(
    s: &AppState,
    reviewer_id: i64,
    name: &str,
    expertise: &str,
) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    core::update_reviewer(&mut db, reviewer_id, name, expertise).map_err(|e| match e {
        StoreError::NotFound(_) => not_found_is_input(e, REVIEWER_NOT_STORED),
        e => e.into(),
    })?;
    stored(s, &mut db)
}

/// Renames a stored reviewer and sets their declared expertise.
#[tauri::command]
pub async fn update_reviewer<R: Runtime>(
    app: AppHandle<R>,
    reviewer_id: i64,
    name: String,
    expertise: String,
) -> Result<ReviewersView, CommandError> {
    blocking(app, move |s| {
        update_reviewer_with(s, reviewer_id, &name, &expertise)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::appraising;
    use crate::commands::tests::temp_state;
    use crate::error::ErrorKind;

    /// With none stored the first reviewer is current and confirmed whatever
    /// `choose` says, so a second one added without it does not ask.
    #[test]
    fn the_first_reviewer_is_chosen() {
        let (s, _) = temp_state();
        let v = add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        assert_eq!((v.current, v.ask), (Some(v.reviewers[0].id), false));
        assert!(s.reviewer_confirmed.load(Ordering::SeqCst));
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        assert_eq!((v.current, v.ask), (Some(v.reviewers[0].id), false));
    }

    /// With a setting that names no stored reviewer, an add without `choose`
    /// chooses nobody: the tab asks, and the gate stays shut.
    #[test]
    fn an_add_never_replaces_a_damaged_setting() {
        use studyanalyzer_core::config::CURRENT_REVIEWER_KEY;
        use studyanalyzer_core::store::set_setting;
        let (s, _) = temp_state();
        add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        s.reviewer_confirmed.store(false, Ordering::SeqCst);
        let mut db = s.connect().unwrap();
        set_setting(&mut db, CURRENT_REVIEWER_KEY, "99").unwrap();
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        assert_eq!((v.current, v.ask), (None, true));
        assert!(!s.reviewer_confirmed.load(Ordering::SeqCst));
        assert!(appraising(&s, &mut db).is_err());
    }

    /// An update is returned in the view; a taken name is the user's input
    /// and changes nothing.
    #[test]
    fn an_update_is_returned_in_the_view() {
        let (s, _) = temp_state();
        let v = add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        let ada = v.reviewers[0].id;
        add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        let v = update_reviewer_with(&s, ada, "Ada L.", "specialist").unwrap();
        assert_eq!(
            (
                v.reviewers[0].name.as_str(),
                v.reviewers[0].expertise.as_str()
            ),
            ("Ada L.", "specialist")
        );
        let e = update_reviewer_with(&s, ada, "bo", "student").unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert_eq!(reviewers_with(&s).unwrap(), v);
    }

    /// Two reviewers ask until one is chosen this launch, then the gate opens.
    #[test]
    fn a_second_reviewer_asks_until_one_is_chosen() {
        let (s, _) = temp_state();
        add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        s.reviewer_confirmed.store(false, Ordering::SeqCst);
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        assert!(v.ask);
        let mut db = s.connect().unwrap();
        assert!(appraising(&s, &mut db).is_err());
        let v = choose_reviewer_with(&s, v.reviewers[1].id).unwrap();
        assert!(!v.ask);
        assert_eq!(appraising(&s, &mut db).unwrap(), v.reviewers[1].id);
    }

    /// At launch with two reviewers the one who appraised last is current but
    /// asked; choosing them confirms the launch without changing who is current.
    #[test]
    fn the_current_reviewer_can_choose_themselves() {
        let (s, _) = temp_state();
        add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        s.reviewer_confirmed.store(false, Ordering::SeqCst);
        let v = reviewers_with(&s).unwrap();
        let current = v.current.unwrap();
        assert!(v.ask);
        let mut db = s.connect().unwrap();
        assert!(appraising(&s, &mut db).is_err());
        let v = choose_reviewer_with(&s, current).unwrap();
        assert_eq!((v.current, v.ask), (Some(current), false));
        assert_eq!(appraising(&s, &mut db).unwrap(), current);
    }

    /// Adding with `choose` makes the new reviewer current.
    #[test]
    fn adding_with_choose_switches() {
        let (s, _) = temp_state();
        add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        let v = add_reviewer_with(&s, "Bo", "trainee", true).unwrap();
        assert_eq!((v.current, v.ask), (Some(v.reviewers[1].id), false));
    }

    /// A run in progress refuses a switch (and an add that would switch),
    /// leaving nothing added; adding without `choose` and re-choosing the
    /// current reviewer still work.
    #[test]
    fn a_switch_waits_for_a_run() {
        let (s, _) = temp_state();
        let v = add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        let ada = v.reviewers[0].id;
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        let bo = v.reviewers[1].id;
        let _held = s.evidence_stop.try_begin().unwrap();
        for e in [
            choose_reviewer_with(&s, bo).unwrap_err(),
            add_reviewer_with(&s, "Cy", "trainee", true).unwrap_err(),
        ] {
            assert_eq!(
                (e.kind, e.message.as_str()),
                (ErrorKind::InvalidInput, SWITCH_WAITS)
            );
        }
        let v = reviewers_with(&s).unwrap();
        assert_eq!((v.current, v.reviewers.len()), (Some(ada), 2));
        assert_eq!(choose_reviewer_with(&s, ada).unwrap().current, Some(ada));
        let v = add_reviewer_with(&s, "Cy", "trainee", false).unwrap();
        assert_eq!((v.current, v.reviewers.len()), (Some(ada), 3));
    }

    /// A blank name and a reviewer that is not stored are the user's input.
    #[test]
    fn what_the_store_refuses_is_invalid_input() {
        let (s, _) = temp_state();
        let e = add_reviewer_with(&s, "  ", "trainee", false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        for e in [
            choose_reviewer_with(&s, 99).unwrap_err(),
            update_reviewer_with(&s, 99, "Ada", "trainee").unwrap_err(),
        ] {
            assert_eq!(
                (e.kind, e.message.as_str()),
                (ErrorKind::InvalidInput, REVIEWER_NOT_STORED)
            );
        }
    }
}
