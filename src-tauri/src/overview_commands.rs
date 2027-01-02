//! The Overview tab's command (design 2026-12-07, §4): one read of every
//! stored assessment of a paper for the reviewer appraising now. Blinding and
//! the marks of what was shown are the core's
//! ([`overview_view::overview_view`]); this file finds the reviewer and the
//! paper, names the errors, reads the paper's retraction status with this
//! launch's index, and starts a refresh of that index when `wants_refresh`
//! says so.

use studyanalyzer_core::config::CONTACT_EMAIL_KEY;
use studyanalyzer_core::config::NO_FULL_TEXT_YET;
use studyanalyzer_core::overview_view::{self, OverviewView};
use studyanalyzer_core::retraction;
use studyanalyzer_core::retraction_store::today;
use studyanalyzer_core::store;
use tauri::{AppHandle, Runtime};

use crate::commands::{appraising, blocking, known_paper};
use crate::error::{CommandError, ErrorKind};
use crate::retraction_commands::{refresh_retraction_watch, wants_refresh};
use crate::state::{lock, AppState};

/// The Overview of paper `paper_id` for the reviewer appraising now, its
/// retraction status read with the index held this launch, and whether a
/// refresh of that index is wanted (`wants_refresh`);
/// `invalid_input` while no reviewer is chosen ([`appraising`]) or the paper
/// is unknown, `not_full_text` for a paper with no text. The text is checked
/// here, so any other missing row keeps its own error.
fn overview_with(
    s: &AppState,
    paper_id: &str,
    reveal: bool,
) -> Result<(OverviewView, bool), CommandError> {
    let mut db = s.connect()?;
    let reviewer = appraising(s, &mut db)?;
    let paper = known_paper(&mut db, paper_id)?;
    if store::latest_canonical_id(&mut db, &paper)?.is_none() {
        return Err(CommandError::new(
            ErrorKind::NotFullText,
            NO_FULL_TEXT_YET.into(),
        ));
    }
    let index = lock(&s.retraction.index).clone();
    let email_set =
        store::get_setting(&mut db, CONTACT_EMAIL_KEY)?.is_some_and(|e| !e.trim().is_empty());
    let retraction = retraction::retraction_view(&mut db, &paper, &index, email_set)?;
    let view = overview_view::overview_view(&mut db, &paper, reviewer, reveal, retraction)?;
    let today = today(&mut db)?;
    let expensive = crate::phone::network_is_expensive();
    Ok((
        view,
        wants_refresh(&s.retraction, email_set, expensive, &today),
    ))
}

/// What the Overview tab opens with. `reveal` is *Show the machine's
/// verdict*: it shows the paper's verdict to a blind reviewer first, as
/// turning blinding off does with no `reveal` (an open appraisal not yet
/// saved still withholds it), and every run drawn with a RoB 2 result is
/// recorded as shown to them. A refresh of the Retraction Watch index is
/// started when one is wanted; its event reloads the tab.
#[tauri::command]
pub async fn overview<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    reveal: bool,
) -> Result<OverviewView, CommandError> {
    let (view, refresh) =
        blocking(app.clone(), move |s| overview_with(s, &paper_id, reveal)).await?;
    if refresh {
        refresh_retraction_watch(&app);
    }
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{reviewer, temp_state};
    use crate::evidence_commands::tests::paper_with_evidence_run;
    use studyanalyzer_core::retraction::RetractionState;

    /// With no reviewer the tab is `invalid_input`; with one, a paper with no
    /// text is `not_full_text`, and a paper with text opens on that text.
    #[test]
    fn refusals_and_the_opening_view() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let (p, _) = paper_with_evidence_run(&mut db, "anthropic:m");
        let e = overview_with(&s, p.as_str(), false).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        reviewer(&mut db);
        let bare = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = overview_with(&s, bare.as_str(), false).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::NotFullText, NO_FULL_TEXT_YET)
        );
        let (view, _) = overview_with(&s, p.as_str(), false).unwrap();
        let cid = store::latest_canonical_id(&mut db, &p).unwrap().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(view.canonical_id, cid);
    }

    /// Before the launch's refresh builds an index, the paper's retraction
    /// status waits, with no verdict, and a refresh is wanted.
    #[test]
    fn the_view_waits_while_no_index_is_built() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let (p, _) = paper_with_evidence_run(&mut db, "anthropic:m");
        reviewer(&mut db);
        let (view, refresh) = overview_with(&s, p.as_str(), false).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(view.retraction.state, RetractionState::Waiting);
        assert!(refresh);
    }
}
