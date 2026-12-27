//! The Transparency tab's four commands (design 2026-12-09, §5), shaped as
//! PRISMA's in `commands.rs` and built from its helpers. A transparency run
//! is no part of the blinded appraisal, so nothing here reads or records a
//! reviewer.

use std::sync::atomic::AtomicBool;

use studyanalyzer_core::config::{NO_FULL_TEXT_YET, RETRY_BASE_DELAY};
use studyanalyzer_core::interrogate;
use studyanalyzer_core::llm_settings;
use studyanalyzer_core::pico;
use studyanalyzer_core::store::{damage, PaperId, StoreError};
use studyanalyzer_core::transparency::{self, TransparencyContext, TransparencyEvent};
use studyanalyzer_core::transparency_store;
use studyanalyzer_core::transparency_view::{self, TransparencyRunView, TransparencyView};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::{
    blocking, event_sink, known_paper, not_found_is_input, run_room, stop_slot, stored_view,
    with_claim,
};
use crate::error::{CommandError, ErrorKind};
use crate::state::AppState;

/// What a second transparency run is refused with while one goes.
const TRANSPARENCY_RUNNING: &str = "A transparency assessment is already running.";

/// What a request for a transparency run that is not stored (or not this
/// paper's) is refused with.
const TRANSPARENCY_RUN_NOT_STORED: &str = "That transparency run is not stored.";

/// What the event log, the stop log and the stored-view error name the run as.
const WHAT: &str = "transparency";

/// What the tab of paper `paper_id` opens with; `not_full_text` for a paper
/// with no text.
fn transparency_with(s: &AppState, paper_id: &str) -> Result<TransparencyView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    transparency_view::transparency_view(&mut db, &paper).map_err(|e| match e {
        StoreError::NotFound(_) => {
            CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into())
        }
        e => e.into(),
    })
}

/// What the Transparency tab opens with (never runs anything);
/// `not_full_text` for a paper with no text.
#[tauri::command]
pub async fn transparency<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<TransparencyView, CommandError> {
    blocking(app, move |s| transparency_with(s, &paper_id)).await
}

/// The stored run `run_id`; `invalid_input` when there is none, and
/// `unreadable` with the reason when its rows are damaged ([`damage`]), so
/// the tab says so in a note of its own, as it does for the newest run (#195).
fn transparency_run_with(s: &AppState, run_id: i64) -> Result<TransparencyRunView, CommandError> {
    transparency_view::transparency_run_view(&mut s.connect()?, run_id).map_err(|e| {
        match damage(e) {
            Ok(why) => CommandError::new(ErrorKind::Unreadable, why),
            Err(e) => not_found_is_input(e, TRANSPARENCY_RUN_NOT_STORED),
        }
    })
}

/// One stored transparency run (an earlier one, from the tab's list).
#[tauri::command]
pub async fn transparency_run<R: Runtime>(
    app: AppHandle<R>,
    run_id: i64,
) -> Result<TransparencyRunView, CommandError> {
    blocking(app, move |s| transparency_run_with(s, run_id)).await
}

/// The `provider:model` a call on `paper` uses: for a fresh run
/// (`continue_run` `None`) the model chosen in Settings, checked as an ask
/// is (none is `needs_model`, then a paper without full text is refused);
/// for Continue, run `continue_run`'s own model and text, so neither check
/// applies. A run that is not the paper's is `invalid_input`.
fn transparency_model(
    db: &mut dyn bmlib::db::Db,
    paper: &PaperId,
    continue_run: Option<i64>,
) -> Result<String, CommandError> {
    let Some(run_id) = continue_run else {
        // Never a chat error, so no provider to name.
        return interrogate::ready_to_ask(db, paper).map_err(|e| CommandError::from_ask(e, ""));
    };
    match transparency_store::runs(db, paper)?
        .into_iter()
        .find(|r| r.id == run_id)
    {
        Some(r) => Ok(r.model),
        None => {
            log::warn!(
                "transparency run {run_id} is not one of paper {}'s",
                paper.as_str()
            );
            Err(CommandError::invalid_input(TRANSPARENCY_RUN_NOT_STORED))
        }
    }
}

/// Runs the transparency assessment on paper `paper_id` and returns the
/// tab's view: a new run with the chosen model, or the rest of run
/// `continue_run` with its own ([`transparency_model`]). The model (and, for
/// a new run, the paper's text) and the provider's key are checked before the
/// provider is reached. Steps and condensations report to `on_event`.
fn run_transparency_with(
    s: &AppState,
    paper_id: &str,
    continue_run: Option<i64>,
    stop: &AtomicBool,
    on_event: &Channel<TransparencyEvent>,
) -> Result<TransparencyView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    let model = transparency_model(&mut db, &paper, continue_run)?;
    let (provider, client) = llm_settings::llm_client(&model, s.secrets.as_ref())?;
    // bmlib would report a missing key as a failed request, after the paper was read.
    if let Some(env_var) = llm_settings::missing_key(&provider, &client) {
        return Err(CommandError::needs_api_key(&provider, env_var));
    }
    let (window, reply_tokens) = run_room(s, &mut db, &client, &provider, &model)?;
    // PICO's builders: the chat and the condenser share the run's stop.
    let mut chat = pico::pico_chat(&client, &model, window, stop);
    let condenser = pico::pico_condenser_model(&client, &model, window, stop);
    let mut ctx = TransparencyContext {
        db: &mut db,
        chat: &mut chat,
        condenser_model: &condenser,
        model,
        window,
        reply_tokens,
        retry_delay: RETRY_BASE_DELAY,
        on_event: event_sink(on_event, WHAT),
    };
    match continue_run {
        Some(run_id) => transparency::continue_transparency(&mut ctx, run_id, stop),
        None => transparency::run_transparency(&mut ctx, &paper, stop),
    }
    .map_err(|e| CommandError::from_transparency(e, &provider))?;
    stored_view(WHAT, transparency_view::transparency_view(&mut db, &paper))
}

/// Runs the transparency assessment on the paper: with `continue_run`
/// `None`, a new run with the model chosen in Settings; with a run's id, the
/// steps that run has left, on its own model and text. One run at a time: a
/// second is `invalid_input`. [`stop_transparency`] stops it before its next
/// model call; the steps finished so far are kept, and the run is left for
/// Continue. Steps and condensations report to `on_event`. Returns the tab's
/// view.
#[tauri::command]
pub async fn run_transparency<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    continue_run: Option<i64>,
    on_event: Channel<TransparencyEvent>,
) -> Result<TransparencyView, CommandError> {
    // Claimed before the blocking task is queued, so a Stop pressed at once is not lost.
    let stop = app
        .try_state::<AppState>()
        .map(|s| s.transparency_stop.try_begin());
    blocking(app, move |s| {
        let claim = stop.ok_or_else(|| CommandError::internal("the app did not start"))?;
        with_claim(&s.transparency_stop, claim, TRANSPARENCY_RUNNING, |flag| {
            run_transparency_with(s, &paper_id, continue_run, flag, &on_event)
        })
    })
    .await
}

/// Stops the running transparency assessment, if there is one ([`stop_slot`]).
#[tauri::command]
pub fn stop_transparency<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    stop_slot(&app, WHAT, |s| &s.transparency_stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{mock_app, temp_state};
    use crate::state::{Release, StopSlot};
    use bmlib::fulltext::canonical::{assess_full_text, canonical_from_markdown};
    use studyanalyzer_core::intake::SourceKind;
    use studyanalyzer_core::store;

    /// A paper with a full text (confirmed) and an incomplete transparency
    /// run on it by `model`; returns the paper and the run's id.
    fn paper_with_run(db: &mut dyn bmlib::db::Db, model: &str) -> (PaperId, i64) {
        let p = store::create_paper(db, &Default::default(), None).unwrap();
        let source = store::NewSource {
            kind: SourceKind::PlainText,
            origin: "paste".into(),
            file_name: None,
            bytes: b"# Funding\n\nFunded by NIH.".to_vec(),
            decoded: None,
        };
        let sid = store::save_source(db, &p, source, store::SourcePlace::App).unwrap();
        let text = canonical_from_markdown("# Funding\n\nFunded by NIH.");
        let assessment = assess_full_text(&text).unwrap();
        let cid = store::save_canonical(db, &p, sid, &text, &assessment).unwrap();
        store::confirm_full_text(db, &p, cid).unwrap();
        let run = transparency_store::create_run(db, &p, cid, model).unwrap();
        (p, run)
    }

    /// A fresh run with no model chosen is refused before the provider is
    /// reached, and stores nothing.
    #[test]
    fn a_run_needs_a_model() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let events = Channel::new(|_| Ok(()));
        let flag = AtomicBool::new(false);
        let e = run_transparency_with(&s, p.as_str(), None, &flag, &events).unwrap_err();
        let runs = transparency_store::runs(&mut db, &p).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NeedsModel);
        assert!(runs.is_empty());
    }

    /// A fresh run on a paper without full text is refused as
    /// `not_full_text` once a model is chosen, and stores nothing.
    #[test]
    fn a_fresh_run_needs_full_text() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        llm_settings::set_model(&mut db, "ollama:chosen").unwrap();
        let events = Channel::new(|_| Ok(()));
        let flag = AtomicBool::new(false);
        let e = run_transparency_with(&s, p.as_str(), None, &flag, &events).unwrap_err();
        let runs = transparency_store::runs(&mut db, &p).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NotFullText);
        assert!(runs.is_empty());
    }

    /// Continuing a run whose model has no key is `needs_api_key` for that
    /// model's provider, though the chosen one needs none.
    #[test]
    fn continue_needs_the_run_models_key() {
        // A key in the environment would send the run to the provider.
        if std::env::var_os("ANTHROPIC_API_KEY").is_some() {
            eprintln!("skipped: ANTHROPIC_API_KEY is set");
            return;
        }
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let (p, run) = paper_with_run(&mut db, "anthropic:run-model");
        llm_settings::set_model(&mut db, "ollama:chosen").unwrap();
        let events = Channel::new(|_| Ok(()));
        let flag = AtomicBool::new(false);
        let e = run_transparency_with(&s, p.as_str(), Some(run), &flag, &events).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NeedsApiKey);
        assert!(e.message.contains("ANTHROPIC_API_KEY"), "{}", e.message);
    }

    /// Continue runs on the run's own model, even with another chosen; a
    /// fresh run takes the chosen one; a run that is not the paper's is
    /// `invalid_input`.
    #[test]
    fn continue_uses_the_runs_model() {
        let mut db = store::open_memory_store().unwrap();
        let (p, run) = paper_with_run(&mut db, "anthropic:run-model");
        llm_settings::set_model(&mut db, "ollama:chosen").unwrap();
        assert_eq!(
            transparency_model(&mut db, &p, Some(run)).unwrap(),
            "anthropic:run-model"
        );
        assert_eq!(
            transparency_model(&mut db, &p, None).unwrap(),
            "ollama:chosen"
        );
        let other = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = transparency_model(&mut db, &other, Some(run)).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, TRANSPARENCY_RUN_NOT_STORED)
        );
    }

    /// The stop reaches this tab's run only; a second run is refused in its
    /// words.
    #[test]
    fn stop_and_one_run_at_a_time() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let (_app, h) = mock_app(s);
        let state = h.state::<AppState>();
        let held = Release::new(
            &state.transparency_stop,
            state.transparency_stop.try_begin().unwrap(),
        );
        assert!(!crate::commands::stop_prisma(h.clone()).unwrap());
        assert!(stop_transparency(h.clone()).unwrap());
        assert!(held.flag().load(std::sync::atomic::Ordering::SeqCst));
        drop(held);
        assert!(!stop_transparency(h.clone()).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        let slot = StopSlot::default();
        let _held = slot.try_begin();
        let e = with_claim(&slot, slot.try_begin(), TRANSPARENCY_RUNNING, |_| Ok(())).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, TRANSPARENCY_RUNNING)
        );
    }

    /// The tab of a paper with no text yet is `not_full_text`, and a run that
    /// is not stored is `invalid_input`; a stored run is served.
    #[test]
    fn views_without_text_or_run() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = transparency_with(&s, p.as_str()).unwrap_err();
        let missing = transparency_run_with(&s, 7).unwrap_err();
        let (q, run) = paper_with_run(&mut db, "m");
        let view = transparency_with(&s, q.as_str()).unwrap();
        let served = transparency_run_with(&s, run).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::NotFullText, NO_FULL_TEXT_YET)
        );
        assert_eq!(
            (missing.kind, missing.message.as_str()),
            (ErrorKind::InvalidInput, TRANSPARENCY_RUN_NOT_STORED)
        );
        assert_eq!(view.current.unwrap().id, run);
        assert_eq!(served.id, run);
    }

    /// A stored run whose reply cannot be read is `unreadable`, with the
    /// reason as its message (#195).
    #[test]
    fn a_damaged_run_is_unreadable() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let (_, run) = paper_with_run(&mut db, "m");
        bmlib::db::execute(
            &mut db,
            "UPDATE transparency_steps SET status = 'done', reply_json = '{\"statements\": 1}'
             WHERE run_id = ?",
            &[bmlib::db::Value::from(run)],
        )
        .unwrap();
        let e = transparency_run_with(&s, run).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::Unreadable);
        assert!(e.message.contains("its reply cannot be read"), "{e:?}");
    }
}
