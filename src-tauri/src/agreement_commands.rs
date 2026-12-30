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
}
