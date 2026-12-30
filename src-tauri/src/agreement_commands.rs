//! The agreement screen's command (design 2026-12-28, §8 and §9): the report
//! over the imported appraisal files and the records of the reviewer
//! appraising now. The mark, the notice before it and the withholding are the
//! core's ([`agreement_view`]); this file finds the reviewer.

use studyanalyzer_core::agreement_view::{agreement_view, AgreementView};
use tauri::{AppHandle, Runtime};

use crate::commands::{appraising, blocking};
use crate::error::CommandError;
use crate::state::AppState;

/// The agreement view of the reviewer appraising now; `invalid_input` while
/// none is chosen ([`appraising`]).
fn agreement_with(s: &AppState, open: bool) -> Result<AgreementView, CommandError> {
    let mut db = s.connect()?;
    let reviewer = appraising(s, &mut db)?;
    Ok(agreement_view(&mut db, reviewer, open)?)
}

/// What the agreement screen shows. `open` is the reader's *Open* after the
/// notice: it marks every paper the imported files hold as seen by them, so
/// an appraisal they start of one afterwards is not blind.
#[tauri::command]
pub async fn agreement<R: Runtime>(
    app: AppHandle<R>,
    open: bool,
) -> Result<AgreementView, CommandError> {
    blocking(app, move |s| agreement_with(s, open)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{reviewer, temp_state};
    use crate::error::ErrorKind;
    use crate::import_commands::tests::empty_file;
    use studyanalyzer_core::appraisal_import::import_file;

    /// With no reviewer the screen is `invalid_input`; with one and nothing
    /// imported it opens on an empty report.
    #[test]
    fn the_screen_needs_a_reviewer() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let e = agreement_with(&s, false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        reviewer(&mut s.connect().unwrap());
        let view = agreement_with(&s, false).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let AgreementView::Report { report } = view else {
            panic!("{view:?}");
        };
        assert_eq!((report.files, report.groups.len()), (0, 0));
        assert_eq!(report.raters.len(), 1);
    }

    /// `open` reaches the core: without it papers not yet marked are only
    /// said, however often; with it the report opens, and stays open.
    #[test]
    fn only_open_opens_the_report() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        reviewer(&mut db);
        let uuid = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
        let mut file: serde_json::Value = serde_json::from_str(&empty_file(uuid)).unwrap();
        file["machine_runs"] = serde_json::json!([{
            "uuid": uuid, "model": "m", "created_at": "2026-12-30T09:00:00Z",
            "paper": {
                "pmid": "1", "ppr": null, "doi": null, "pmc_id": null, "title": null,
                "text": {"converter_version": "jats-8", "sha256": "a".repeat(64)},
            },
            "status": "incomplete", "kind": null, "too_long": false, "appraisal": null, "steps": [],
            "versions": {
                "design_prompt": 1, "outcome_prompt": 1, "rob2_prompt": 1,
                "algorithm": "a", "ladder": "l", "ladder_settings": {},
            },
        }]);
        import_file(&mut db, file.to_string().as_bytes()).unwrap();
        let notice = AgreementView::Notice { papers: 1 };
        for _ in 0..2 {
            assert_eq!(agreement_with(&s, false).unwrap(), notice);
        }
        for open in [true, false] {
            let view = agreement_with(&s, open).unwrap();
            assert!(matches!(view, AgreementView::Report { .. }), "{view:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
