//! The Overview tab's command (design 2026-12-07, §4): one read of every
//! stored assessment of a paper for the reviewer appraising now. Blinding and
//! the marks of what was shown are the core's
//! ([`overview_view::overview_view`]); this file only finds the reviewer and
//! the paper and names the errors.

use studyanalyzer_core::config::NO_FULL_TEXT_YET;
use studyanalyzer_core::overview_view::{self, OverviewView};
use studyanalyzer_core::store::StoreError;
use tauri::{AppHandle, Runtime};

use crate::commands::{appraising, blocking, known_paper};
use crate::error::{CommandError, ErrorKind};
use crate::state::AppState;

/// The Overview of paper `paper_id` for the reviewer appraising now;
/// `invalid_input` while no reviewer is chosen ([`appraising`]) or the paper
/// is unknown, `not_full_text` for a paper with no text.
fn overview_with(s: &AppState, paper_id: &str, reveal: bool) -> Result<OverviewView, CommandError> {
    let mut db = s.connect()?;
    let reviewer = appraising(s, &mut db)?;
    let paper = known_paper(&mut db, paper_id)?;
    overview_view::overview_view(&mut db, &paper, reviewer, reveal).map_err(|e| match e {
        StoreError::NotFound(_) => {
            CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into())
        }
        e => e.into(),
    })
}

/// What the Overview tab opens with. `reveal` is *Show the machine's
/// verdict*: it shows the paper's verdict to a blind reviewer first (an open
/// appraisal not yet saved still withholds it), and every run drawn with a
/// RoB 2 result is recorded as shown to them.
#[tauri::command]
pub async fn overview<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    reveal: bool,
) -> Result<OverviewView, CommandError> {
    blocking(app, move |s| overview_with(s, &paper_id, reveal)).await
}
