//! The three commands of Settings' *Imported appraisals* (agreement design
//! 2026-12-28, §6): the list, the import and the removal. Rust shows the file
//! dialog and reads the files, so the webview never holds a path. Imports
//! belong to the install, so none of these asks who is appraising.

use std::path::{Path, PathBuf};

use bmlib::quality::appraisal_file::MAX_APPRAISAL_FILE_BYTES;
use serde::Serialize;
use studyanalyzer_core::appraisal_import::{self as core, Import, ImportedFile};
use tauri::{AppHandle, Runtime};

use crate::commands::{blocking, not_found_is_input, read_chosen_file};
use crate::error::CommandError;
use crate::state::AppState;

/// What removing an imported file that is not stored is refused with.
const IMPORT_NOT_STORED: &str = "That imported file is not stored.";

/// What importing one chosen file came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ImportOutcome {
    /// The file is kept.
    Imported {
        /// The file's name.
        name: String,
    },
    /// The same bytes were imported before; nothing changed.
    AlreadyImported {
        /// The file's name.
        name: String,
        /// When the earlier import was (UTC, SQLite's text form).
        imported_at: String,
    },
    /// The file could not be read or stored, is over the size cap, or is no
    /// appraisal file bmlib accepts; nothing of it is kept.
    NotImported {
        /// The file's name.
        name: String,
        /// Why: bmlib's own `<path>: <reason>` when its reader refused the
        /// file, otherwise the app's message.
        reason: String,
    },
}

/// Every imported file, the latest import first.
fn imported_with(s: &AppState) -> Result<Vec<ImportedFile>, CommandError> {
    Ok(core::imported_files(&mut s.connect()?)?)
}

/// The appraisal files imported from other reviewers, the latest import first.
#[tauri::command]
pub async fn imported_appraisals<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<ImportedFile>, CommandError> {
    blocking(app, imported_with).await
}

/// Reads the file at `path`, refused over bmlib's size cap before it is read
/// whole, and keeps it.
fn import_one(db: &mut dyn bmlib::db::Db, path: &Path) -> Result<Import, CommandError> {
    let (_, bytes) = read_chosen_file(path, MAX_APPRAISAL_FILE_BYTES)?;
    Ok(core::import_file(db, &bytes)?)
}

/// Imports the files `pick` gives (none when the reader cancels), each on its
/// own: one that fails is named with its reason and the others go on. The
/// outcomes stand in the files' order.
fn import_with(
    s: &AppState,
    pick: impl FnOnce() -> Result<Vec<PathBuf>, CommandError>,
) -> Result<Vec<ImportOutcome>, CommandError> {
    let paths = pick()?;
    if paths.is_empty() {
        log::info!("an import got no file from the dialog (cancelled, or it could not open)");
    }
    let mut db = s.connect()?;
    Ok(paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match import_one(&mut db, path) {
                Ok(Import::Stored) => ImportOutcome::Imported { name },
                Ok(Import::Already { imported_at }) => {
                    ImportOutcome::AlreadyImported { name, imported_at }
                }
                Err(e) => {
                    // Its place, not its name: a name can hold a person's.
                    log::warn!(
                        "appraisal file {} of {} was not imported: {}",
                        i + 1,
                        paths.len(),
                        e.message
                    );
                    ImportOutcome::NotImported {
                        name,
                        reason: e.message,
                    }
                }
            }
        })
        .collect())
}

/// Shows the file dialog; the files chosen, none when cancelled.
#[cfg(desktop)]
fn pick_paths<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<PathBuf>, CommandError> {
    use studyanalyzer_core::config::{EXPORT_FILE_EXTENSION, IMPORT_DIALOG_TITLE};
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_title(IMPORT_DIALOG_TITLE)
        .add_filter("JSON", &[EXPORT_FILE_EXTENSION])
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|chosen| {
            chosen.into_path().map_err(|e| {
                log::error!("a chosen appraisal file has no usable path: {e}");
                CommandError::internal(format!("A chosen file could not be located: {e}"))
            })
        })
        .collect()
}

/// Always refuses with `InvalidInput`: import on phones is a non-goal of the
/// first build (agreement design §2).
#[cfg(not(desktop))]
fn pick_paths<R: Runtime>(_app: &AppHandle<R>) -> Result<Vec<PathBuf>, CommandError> {
    log::warn!("appraisals cannot be imported on this device yet");
    Err(CommandError::invalid_input(
        "Appraisals cannot be imported on this device yet.",
    ))
}

/// Imports the appraisal files the reader chooses in the file dialog; what
/// each came to, in order. Empty when the dialog was cancelled.
#[tauri::command]
pub async fn import_appraisals<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<ImportOutcome>, CommandError> {
    let handle = app.clone();
    blocking(app, move |s| import_with(s, || pick_paths(&handle))).await
}

/// Deletes the stored copy of imported file `import_id`.
fn remove_with(s: &AppState, import_id: i64) -> Result<(), CommandError> {
    core::remove_import(&mut s.connect()?, import_id)
        .map_err(|e| not_found_is_input(e, IMPORT_NOT_STORED))
}

/// Deletes this install's copy of an imported file, once the reader confirmed
/// it; the original stays with its reviewer.
#[tauri::command]
pub async fn remove_imported_appraisals<R: Runtime>(
    app: AppHandle<R>,
    import_id: i64,
) -> Result<(), CommandError> {
    blocking(app, move |s| remove_with(s, import_id)).await
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::commands::tests::{not_stored, temp_state};
    use crate::error::ErrorKind;

    /// An appraisal file that holds no record, from the reviewer `uuid`: the
    /// least bmlib's reader accepts.
    pub(crate) fn empty_file(uuid: &str) -> String {
        serde_json::json!({
            "format": "bmlib.rob_appraisals",
            "format_version": 1,
            "export": {
                "uuid": uuid, "kind": "full", "exported_at": "2026-12-30T10:00:00Z",
                "producer": {"app": "a", "app_version": "1", "bmlib_version": "1"},
            },
            "reviewer": {
                "uuid": uuid, "name": null, "expertise": "trainee",
                "consent": {"version": 1, "given_at": "2026-12-30T09:00:00Z", "name_included": false},
            },
            "appraisals": [],
            "machine_runs": [],
        })
        .to_string()
    }

    /// Of several files each has its own outcome, in order: a bad one, a
    /// missing one, one over the cap and a repeat stop none of the others.
    #[test]
    fn each_file_has_its_own_outcome() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let good = empty_file("7c9e6679-7425-40de-944b-e07fc1f90ae7");
        std::fs::write(dir.join("bad.json"), "{}").unwrap();
        std::fs::write(dir.join("a.json"), &good).unwrap();
        std::fs::write(dir.join("copy.json"), &good).unwrap();
        // Sparse: only its length is large.
        let big = std::fs::File::create(dir.join("big.json")).unwrap();
        big.set_len(MAX_APPRAISAL_FILE_BYTES as u64 + 1).unwrap();
        let names = ["bad.json", "gone.json", "big.json", "a.json", "copy.json"];
        let paths = names.iter().map(|n| dir.join(n)).collect();
        let got = import_with(&s, || Ok(paths)).unwrap();
        let list = imported_with(&s).unwrap();
        assert_eq!(list.len(), 1);
        for (outcome, (at, says)) in got.iter().zip([
            ("bad.json", "format: is missing"),
            ("gone.json", "The file could not be read: "),
            (
                "big.json",
                "This file is 128.0 MB; the largest file StudyAnalyzer opens is 128.0 MB.",
            ),
        ]) {
            match outcome {
                ImportOutcome::NotImported { name, reason } => {
                    assert_eq!(name, at);
                    assert!(reason.starts_with(says), "{reason}");
                    assert!(!reason.contains(dir.to_str().unwrap()), "{reason}");
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(
            got[3..],
            [
                ImportOutcome::Imported {
                    name: "a.json".into()
                },
                ImportOutcome::AlreadyImported {
                    name: "copy.json".into(),
                    imported_at: list[0].imported_at.clone()
                },
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A cancelled dialog imports nothing and is no error, with no reviewer
    /// stored either.
    #[test]
    fn a_cancelled_dialog_imports_nothing() {
        let (s, _) = temp_state();
        assert_eq!(import_with(&s, || Ok(Vec::new())).unwrap(), []);
        assert_eq!(imported_with(&s).unwrap(), []);
    }

    /// A removal takes the file off the list; one not stored is the user's input.
    #[test]
    fn a_removal_is_by_id() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.json");
        std::fs::write(&path, empty_file("7c9e6679-7425-40de-944b-e07fc1f90ae7")).unwrap();
        import_with(&s, || Ok(vec![path.clone()])).unwrap();
        let id = imported_with(&s).unwrap()[0].id;
        remove_with(&s, id).unwrap();
        assert_eq!(imported_with(&s).unwrap(), []);
        assert!(path.exists(), "the original stays");
        let e = remove_with(&s, not_stored()).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, IMPORT_NOT_STORED)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
