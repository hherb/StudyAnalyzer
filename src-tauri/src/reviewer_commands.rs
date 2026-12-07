//! The four commands that list, add, rename and choose the reviewers of this
//! install (design 2026-12-04). Each returns the whole [`ReviewersView`] after
//! its write, so the webview never patches a copy. Three more are the
//! export's (design §5, §7): a reviewer's consent given and withdrawn, and
//! the export itself, whose save dialog and write happen here, in Rust, so
//! the webview never holds a path.
//!
//! Choosing a reviewer (alone or while adding one) also sets
//! `confirmed_reviewer`, the reviewer chosen this launch, which the
//! appraising gate compares with the current one. Who is appraising cannot
//! change while the machine's evidence run goes, because that run was
//! started for the one appraising.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use studyanalyzer_core::appraisal_export::{build_export, record_export, Built};
use studyanalyzer_core::config::{EXPORT_FILE_EXTENSION, EXPORT_FILE_PREFIX};
use studyanalyzer_core::reviewers::{self as core, ReviewerId, ReviewersView};
use studyanalyzer_core::store::StoreError;
use tauri::{AppHandle, Runtime};

use crate::commands::{appraising, blocking, not_found_is_input};
use crate::error::CommandError;
use crate::state::{lock, AppState};

/// What a change of reviewer is refused with while an evidence run goes.
const SWITCH_WAITS: &str =
    "Stop the machine's assessment, or wait for it, before changing who is appraising.";

/// What a request for a reviewer that is not stored is refused with.
const REVIEWER_NOT_STORED: &str = "That reviewer is not stored.";

/// What opens the error when a reviewer was added, chosen or changed but the
/// list could not be read after it.
const REVIEWERS_STORED_UNREAD: &str =
    "The change to the reviewers was stored, but they could not be read again:";

/// The reviewers as the webview sees them now, read with the reviewer
/// chosen this launch.
fn view(s: &AppState, db: &mut dyn bmlib::db::Db) -> Result<ReviewersView, CommandError> {
    let confirmed = *lock(&s.confirmed_reviewer);
    Ok(core::reviewers_view(db, confirmed)?)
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
fn switch_allowed(
    s: &AppState,
    current: Option<ReviewerId>,
    to: Option<ReviewerId>,
) -> Result<(), CommandError> {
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
        *lock(&s.confirmed_reviewer) = Some(id);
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

/// The id of stored reviewer `raw`, sent by the webview; one not stored is
/// the user's input, [`REVIEWER_NOT_STORED`].
fn stored_id(db: &mut dyn bmlib::db::Db, raw: i64) -> Result<ReviewerId, CommandError> {
    core::stored_reviewer(db, raw).map_err(|e| not_found_is_input(e, REVIEWER_NOT_STORED))
}

/// Makes reviewer `reviewer_id` the one appraising now, and confirmed;
/// refused as [`switch_allowed`] does and when no such reviewer is stored.
fn choose_reviewer_with(s: &AppState, reviewer_id: i64) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let reviewer_id = stored_id(&mut db, reviewer_id)?;
    switch_allowed(s, core::current_reviewer(&mut db)?, Some(reviewer_id))?;
    core::choose_reviewer(&mut db, reviewer_id)
        .map_err(|e| not_found_is_input(e, REVIEWER_NOT_STORED))?;
    *lock(&s.confirmed_reviewer) = Some(reviewer_id);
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

/// Renames reviewer `reviewer_id` and sets their expertise; a rename of one
/// whose consent let their name into an export withdraws that consent
/// ([`core::update_reviewer`], #179).
fn update_reviewer_with(
    s: &AppState,
    reviewer_id: i64,
    name: &str,
    expertise: &str,
) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let reviewer_id = stored_id(&mut db, reviewer_id)?;
    core::update_reviewer(&mut db, reviewer_id, name, expertise).map_err(|e| match e {
        StoreError::NotFound(_) => not_found_is_input(e, REVIEWER_NOT_STORED),
        e => e.into(),
    })?;
    stored(s, &mut db)
}

/// Renames a stored reviewer and sets their declared expertise; a rename
/// withdraws a consent that let their name into an export (#179).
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

/// Sets whether reviewer `reviewer_id` is blind to the machine's verdicts.
fn set_reviewer_blinding_with(
    s: &AppState,
    reviewer_id: i64,
    blind: bool,
) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let reviewer_id = stored_id(&mut db, reviewer_id)?;
    core::set_blinding(&mut db, reviewer_id, blind)?;
    stored(s, &mut db)
}

/// Turns reviewer `reviewer_id`'s blinding to the machine's verdicts on or off.
#[tauri::command]
pub async fn set_reviewer_blinding<R: Runtime>(
    app: AppHandle<R>,
    reviewer_id: i64,
    blind: bool,
) -> Result<ReviewersView, CommandError> {
    blocking(app, move |s| {
        set_reviewer_blinding_with(s, reviewer_id, blind)
    })
    .await
}

/// Records that the reviewer appraising now agrees to the consent text, and
/// whether their name may be in an exported file.
fn give_consent_with(s: &AppState, name_included: bool) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let who = appraising(s, &mut db)?;
    core::give_consent(&mut db, who, name_included)?;
    stored(s, &mut db)
}

/// The reviewer appraising now agrees to the consent text shown to them;
/// `name_included` is their tick *My display name may be included*.
#[tauri::command]
pub async fn give_consent<R: Runtime>(
    app: AppHandle<R>,
    name_included: bool,
) -> Result<ReviewersView, CommandError> {
    blocking(app, move |s| give_consent_with(s, name_included)).await
}

/// Withdraws the consent of the reviewer appraising now.
fn withdraw_consent_with(s: &AppState) -> Result<ReviewersView, CommandError> {
    let mut db = s.connect()?;
    let who = appraising(s, &mut db)?;
    core::withdraw_consent(&mut db, who)?;
    stored(s, &mut db)
}

/// The reviewer appraising now withdraws their consent: nothing more is
/// exported until they agree again. Files already sent stay sent.
#[tauri::command]
pub async fn withdraw_consent<R: Runtime>(
    app: AppHandle<R>,
) -> Result<ReviewersView, CommandError> {
    blocking(app, withdraw_consent_with).await
}

/// What an export came to, as the webview is told. It never names the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ExportOutcome {
    /// There was nothing to send, so no dialog was shown.
    NothingNew {
        /// When the reviewer last exported (`YYYY-MM-DDTHH:MM:SSZ`), if ever.
        last: Option<String>,
    },
    /// The reviewer closed the save dialog; nothing was written or recorded.
    Cancelled,
    /// The file is written and the export recorded.
    Written {
        /// How many appraisals the file holds.
        appraisals: usize,
        /// How many machine runs the file holds.
        runs: usize,
        /// How many answers were left out because the rules no longer allow
        /// them.
        left_out: usize,
    },
}

/// Writes `bytes` to a new file at `path` (replacing one there, as the save
/// dialog asked the reader) and waits until they are on disk. A file that
/// was opened but not written whole is removed, so that no cut-off file is
/// left to be sent; if that fails too, the error says the file is there. A
/// file it replaced is gone by then, and the error says so. A file that
/// could not be opened is left as it was.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let replaced = path.exists();
    let mut file = File::create(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let Err(e) = written else {
        return Ok(());
    };
    let e = if replaced {
        log::error!("an export's failed write replaced an earlier file at its place");
        std::io::Error::new(
            e.kind(),
            format!(
                "{e}; the file it replaced is gone too: if that one was not sent yet, \
                 use Export all"
            ),
        )
    } else {
        e
    };
    match std::fs::remove_file(path) {
        Ok(()) => Err(e),
        Err(left) => {
            log::error!("an export's unfinished file could not be removed: {left}");
            Err(std::io::Error::new(
                e.kind(),
                format!(
                    "{e}; an unfinished file is left there and could not be removed ({left}): \
                     do not send it"
                ),
            ))
        }
    }
}

/// Exports the appraisals of the reviewer appraising now: builds the file
/// (everything with `full`, else what changed since their last export), asks
/// `save` where it goes (given the suggested name; `None` when the reader
/// cancels), writes it, and only then records the export. With nothing to
/// send `save` is never asked. A write that fails records nothing, so the
/// next export holds the same records; a record that fails after the write
/// says the file is written.
fn export_with(
    s: &AppState,
    full: bool,
    save: impl FnOnce(&str) -> Result<Option<PathBuf>, CommandError>,
) -> Result<ExportOutcome, CommandError> {
    let mut db = s.connect()?;
    let who = appraising(s, &mut db)?;
    let pending = match build_export(&mut db, who, full)? {
        Built::Nothing { last } => return Ok(ExportOutcome::NothingNew { last }),
        Built::File(pending) => pending,
    };
    // `YYYY-MM-DDTHHMMSSZ`: the time keeps a second export that day from
    // suggesting the first one's name; colons are not allowed in Windows names.
    let stamp = pending.exported_at.replace(':', "");
    let Some(path) = save(&format!(
        "{EXPORT_FILE_PREFIX}{stamp}.{EXPORT_FILE_EXTENSION}"
    ))?
    else {
        log::info!("an export by reviewer {who} got no place from the save dialog (cancelled, or it could not open)");
        return Ok(ExportOutcome::Cancelled);
    };
    write_whole(&path, &pending.bytes).map_err(|e| {
        log::error!("an export by reviewer {who} could not be written: {e}");
        CommandError::internal(format!(
            "The file could not be written: {e}. Nothing was recorded as exported."
        ))
    })?;
    record_export(&mut db, &pending).map_err(|e| {
        log::error!("export {} was written but not recorded: {e}", pending.uuid);
        let e = CommandError::from(e);
        CommandError::new(
            e.kind,
            format!(
                "The file was written ({} appraisals, {} machine runs, {} answers left out), \
                 but the export could not be recorded, so the next export will hold the same \
                 appraisals again: {}",
                pending.appraisals, pending.runs, pending.left_out, e.message
            ),
        )
    })?;
    Ok(ExportOutcome::Written {
        appraisals: pending.appraisals,
        runs: pending.runs,
        left_out: pending.left_out,
    })
}

/// Shows the save dialog with `name` suggested; the place chosen, or `None`
/// when cancelled.
#[cfg(desktop)]
fn save_path<R: Runtime>(app: &AppHandle<R>, name: &str) -> Result<Option<PathBuf>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    let Some(chosen) = app
        .dialog()
        .file()
        .set_title(studyanalyzer_core::config::EXPORT_DIALOG_TITLE)
        .set_file_name(name)
        .add_filter("JSON", &[EXPORT_FILE_EXTENSION])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    chosen.into_path().map(Some).map_err(|e| {
        log::error!("the place chosen for the export has no usable path: {e}");
        CommandError::internal(format!("The place chosen could not be located: {e}"))
    })
}

/// Always refuses with `InvalidInput`: phones get the share sheet in the
/// main design's phase 4 (reviewers design §2, a non-goal here).
#[cfg(not(desktop))]
fn save_path<R: Runtime>(
    _app: &AppHandle<R>,
    _name: &str,
) -> Result<Option<PathBuf>, CommandError> {
    log::warn!("appraisals cannot be exported on this device yet");
    Err(CommandError::invalid_input(
        "Appraisals cannot be exported on this device yet.",
    ))
}

/// Exports the appraisals of the reviewer appraising now to a file they
/// choose in the save dialog: with `full` everything, otherwise what is new
/// or changed since their last export. Refused without their consent.
#[tauri::command]
pub async fn export_appraisals<R: Runtime>(
    app: AppHandle<R>,
    full: bool,
) -> Result<ExportOutcome, CommandError> {
    let handle = app.clone();
    blocking(app, move |s| {
        export_with(s, full, |name| save_path(&handle, name))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::appraising;
    use crate::commands::tests::{not_stored, temp_state};
    use crate::error::ErrorKind;

    /// With none stored the first reviewer is current and confirmed whatever
    /// `choose` says, so a second one added without it does not ask.
    #[test]
    fn the_first_reviewer_is_chosen() {
        let (s, _) = temp_state();
        let v = add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        assert_eq!((v.current, v.ask), (Some(v.reviewers[0].id), false));
        assert_eq!(*lock(&s.confirmed_reviewer), Some(v.reviewers[0].id));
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
        *lock(&s.confirmed_reviewer) = None;
        let mut db = s.connect().unwrap();
        set_setting(&mut db, CURRENT_REVIEWER_KEY, "99").unwrap();
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        assert_eq!((v.current, v.ask), (None, true));
        assert_eq!(*lock(&s.confirmed_reviewer), None);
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
        let v = update_reviewer_with(&s, ada.get(), "Ada L.", "specialist").unwrap();
        assert_eq!(
            (
                v.reviewers[0].name.as_str(),
                v.reviewers[0].expertise.as_str()
            ),
            ("Ada L.", "specialist")
        );
        let e = update_reviewer_with(&s, ada.get(), "bo", "student").unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert_eq!(reviewers_with(&s).unwrap(), v);
    }

    /// Two reviewers ask until one is chosen this launch, then the gate opens.
    #[test]
    fn a_second_reviewer_asks_until_one_is_chosen() {
        let (s, _) = temp_state();
        add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        *lock(&s.confirmed_reviewer) = None;
        let v = add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        assert!(v.ask);
        let mut db = s.connect().unwrap();
        assert!(appraising(&s, &mut db).is_err());
        let v = choose_reviewer_with(&s, v.reviewers[1].id.get()).unwrap();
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
        *lock(&s.confirmed_reviewer) = None;
        let v = reviewers_with(&s).unwrap();
        let current = v.current.unwrap();
        assert!(v.ask);
        let mut db = s.connect().unwrap();
        assert!(appraising(&s, &mut db).is_err());
        let v = choose_reviewer_with(&s, current.get()).unwrap();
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
            choose_reviewer_with(&s, bo.get()).unwrap_err(),
            add_reviewer_with(&s, "Cy", "trainee", true).unwrap_err(),
        ] {
            assert_eq!(
                (e.kind, e.message.as_str()),
                (ErrorKind::InvalidInput, SWITCH_WAITS)
            );
        }
        let v = reviewers_with(&s).unwrap();
        assert_eq!((v.current, v.reviewers.len()), (Some(ada), 2));
        assert_eq!(
            choose_reviewer_with(&s, ada.get()).unwrap().current,
            Some(ada)
        );
        let v = add_reviewer_with(&s, "Cy", "trainee", false).unwrap();
        assert_eq!((v.current, v.reviewers.len()), (Some(ada), 3));
    }

    /// The blinding setting is returned in the view; a reviewer not stored is
    /// the user's input.
    #[test]
    fn blinding_is_returned_in_the_view() {
        let (s, _) = temp_state();
        let v = add_reviewer_with(&s, "Ada", "trainee", false).unwrap();
        let ada = v.reviewers[0].id;
        assert!(v.reviewers[0].blind);
        let v = set_reviewer_blinding_with(&s, ada.get(), false).unwrap();
        assert!(!v.reviewers[0].blind);
        let e = set_reviewer_blinding_with(&s, not_stored(), false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
    }

    /// A blank name and a reviewer that is not stored are the user's input.
    #[test]
    fn what_the_store_refuses_is_invalid_input() {
        let (s, _) = temp_state();
        let e = add_reviewer_with(&s, "  ", "trainee", false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        for e in [
            choose_reviewer_with(&s, not_stored()).unwrap_err(),
            update_reviewer_with(&s, not_stored(), "Ada", "trainee").unwrap_err(),
        ] {
            assert_eq!(
                (e.kind, e.message.as_str()),
                (ErrorKind::InvalidInput, REVIEWER_NOT_STORED)
            );
        }
    }
    /// A state whose only reviewer has consented and was shown one run, the
    /// least an export can hold; returns it with a folder that exists.
    fn exportable() -> (AppState, PathBuf) {
        use bmlib::db::{execute, Value};
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let who = crate::commands::tests::reviewer(&mut db);
        give_consent_with(&s, false).unwrap();
        let (_, run) = crate::evidence_commands::tests::paper_with_evidence_run(&mut db, "m");
        execute(
            &mut db,
            "INSERT INTO evidence_shown_marks (run_id, reviewer_id, first_shown_at)
             VALUES (?, ?, datetime('now'))",
            &[Value::from(run), Value::from(who)],
        )
        .unwrap();
        (s, dir)
    }

    /// A save closure for an export that must not reach the dialog.
    fn no_dialog(_: &str) -> Result<Option<PathBuf>, CommandError> {
        panic!("the save dialog was shown");
    }

    /// An export is written under the suggested name (date and time, never the
    /// reviewer), bmlib reads it, and it is recorded: the next one has
    /// nothing new and shows no dialog, while *Export all* writes again.
    #[test]
    fn an_export_is_written_and_recorded() {
        use bmlib::quality::appraisal_file::read_appraisal_file;
        let (s, dir) = exportable();
        let mut written = None;
        let outcome = export_with(&s, false, |name| {
            assert!(name.starts_with("studyanalyzer-appraisals-20"), "{name}");
            assert!(name.ends_with("Z.json") && !name.contains(':'), "{name}");
            assert!(!name.contains("Ada"), "{name}");
            written = Some(dir.join(name));
            Ok(written.clone())
        })
        .unwrap();
        let wrote = ExportOutcome::Written {
            appraisals: 0,
            runs: 1,
            left_out: 0,
        };
        assert_eq!(outcome, wrote);
        let read = read_appraisal_file(&std::fs::read(written.unwrap()).unwrap()).unwrap();
        assert_eq!(read.file.machine_runs.len(), 1);
        assert!(matches!(
            export_with(&s, false, no_dialog).unwrap(),
            ExportOutcome::NothingNew { last: Some(_) }
        ));
        let all = export_with(&s, true, |name| Ok(Some(dir.join(format!("all-{name}")))));
        assert_eq!(all.unwrap(), wrote);
    }

    /// A cancelled dialog and a write that fails record nothing: the next
    /// export still holds the run. The failure says nothing was recorded.
    #[test]
    fn an_export_not_written_records_nothing() {
        let (s, dir) = exportable();
        assert_eq!(
            export_with(&s, false, |_| Ok(None)).unwrap(),
            ExportOutcome::Cancelled
        );
        let gone = dir.join("no-such-folder").join("x.json");
        let e = export_with(&s, false, |_| Ok(Some(gone))).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Internal);
        assert!(
            e.message.starts_with("The file could not be written: ")
                && e.message.ends_with("Nothing was recorded as exported."),
            "{}",
            e.message
        );
        assert!(matches!(
            export_with(&s, false, |name| Ok(Some(dir.join(name)))).unwrap(),
            ExportOutcome::Written { runs: 1, .. }
        ));
    }

    /// Without a consent, after it is withdrawn, and while the tab would ask
    /// who is appraising, nothing is exported and no dialog is shown.
    #[test]
    fn an_export_needs_consent_and_a_chosen_reviewer() {
        use studyanalyzer_core::config::{CHOOSE_REVIEWER_FIRST, CONSENT_FIRST};
        let (s, _) = exportable();
        let v = withdraw_consent_with(&s).unwrap();
        assert_eq!(v.reviewers[0].consented_at, None);
        let e = export_with(&s, false, no_dialog).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, CONSENT_FIRST)
        );
        let v = give_consent_with(&s, true).unwrap();
        assert!(v.reviewers[0].consented_at.is_some() && v.reviewers[0].name_in_export);
        add_reviewer_with(&s, "Bo", "trainee", false).unwrap();
        *lock(&s.confirmed_reviewer) = None;
        for e in [
            export_with(&s, true, no_dialog).unwrap_err(),
            give_consent_with(&s, true).unwrap_err(),
            withdraw_consent_with(&s).unwrap_err(),
        ] {
            assert_eq!(
                (e.kind, e.message.as_str()),
                (ErrorKind::InvalidInput, CHOOSE_REVIEWER_FIRST)
            );
        }
    }
}
