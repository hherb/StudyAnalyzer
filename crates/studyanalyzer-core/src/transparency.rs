//! Running the transparency assessment on a paper (design 2026-12-09, §4,
//! §5): one question over the whole paper (or its digest) for all five
//! statements, then, when the paper was condensed, one re-check per
//! statement found not reported. Each step is stored the moment it finishes
//! ([`crate::transparency_store`]), which also adds the re-checks a condensed
//! reply needs, so this loop only ever runs what is pending. bmlib's
//! [`TransparencyAgent`] condenses, asks and checks the quotes; this sizes its
//! budget, retries, and honours a stop. Continue ([`continue_transparency`])
//! runs what an earlier call left.

use std::fmt;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use bmlib::context_processor::llm_processor::ContextModel;
use bmlib::context_processor::ProcessingConfig;
use bmlib::db::Db;
use bmlib::fulltext::canonical::CanonicalText;
use bmlib::quality::transparency_agent::{
    transparency_prompt_chars, LlmQueryCondenser, ProposalError, TransparencyAgent,
    TRANSPARENCY_PROMPT_VERSION,
};
use bmlib::quality::transparency_models::Statement;
use bmlib::quality::JsonChat;
use serde::Serialize;

use crate::config::{
    MIN_QUOTE_SIMILARITY, RETRIEVAL_ATTEMPTS, TRANSPARENCY_MIN_BUDGET_CHARS,
    TRANSPARENCY_TEMPERATURE,
};
use crate::interrogate::{full_text, AskError};
use crate::pico::{is_set, paper_budget_chars, PicoEvent, PicoRunError};
use crate::prisma::title_of;
use crate::retry::with_backoff;
use crate::store::{PaperId, StoreError};
use crate::transparency_store::{
    create_run, fail_step, pending_steps, reset_failed, run as stored_run, save_step, RunStatus,
    StepStatus,
};

/// What a transparency run works with: [`crate::prisma::PrismaContext`]'s
/// fields, with this tab's events.
pub struct TransparencyContext<'a> {
    /// The store.
    pub db: &'a mut dyn Db,
    /// The model, for the question and the re-checks.
    pub chat: &'a mut dyn JsonChat,
    /// The model, for condensing a long paper.
    pub condenser_model: &'a dyn ContextModel,
    /// The chosen `provider:model`, stored with a new run. Continue passes
    /// the run's own.
    pub model: String,
    /// The model's window in tokens, `None` when unknown.
    pub window: Option<u64>,
    /// The room for each reply in tokens: every call's `max_tokens`, and
    /// what the paper's budget keeps free (`prompt::reply_tokens`).
    pub reply_tokens: u64,
    /// The first backoff wait between attempts (the command passes
    /// `RETRY_BASE_DELAY`, tests zero).
    pub retry_delay: Duration,
    /// Told which step is running and how far a condensation has got.
    pub on_event: Arc<dyn Fn(TransparencyEvent) + Send + Sync>,
}

/// What the user sees while a transparency run works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransparencyEvent {
    /// A step has begun.
    Step {
        /// The steps of the run begun so far, this one included, from 1: on
        /// Continue, the steps done before plus those begun in this call.
        index: usize,
        /// The steps of the run as known now; it grows when a condensed reply
        /// adds re-checks, never below `index`.
        of: usize,
        /// What the step asks ([`step_label`]).
        label: String,
    },
    /// Batch `batch` of `batches` of a condensation is being condensed; as
    /// [`PicoEvent::Condensing`].
    Condensing {
        /// The batch being condensed, from 1.
        batch: usize,
        /// The batches at this level.
        batches: usize,
        /// How many times the batches have been condensed already.
        level: usize,
    },
    /// A condensation has ended, whether it succeeded or failed.
    Condensed,
    /// A condensation stage this version does not know, shown as bmlib
    /// words it.
    Other {
        /// bmlib's name for the stage.
        stage: String,
        /// bmlib's description of it.
        message: String,
    },
}

impl From<PicoEvent> for TransparencyEvent {
    /// The same condensation progress, as this tab's event.
    fn from(event: PicoEvent) -> Self {
        match event {
            PicoEvent::Condensing {
                batch,
                batches,
                level,
            } => TransparencyEvent::Condensing {
                batch,
                batches,
                level,
            },
            PicoEvent::Condensed => TransparencyEvent::Condensed,
            PicoEvent::Other { stage, message } => TransparencyEvent::Other { stage, message },
        }
    }
}

/// Why a call stopped short. A run already started keeps every step it
/// finished, whatever the error.
#[derive(Debug)]
pub enum TransparencyRunError {
    /// The paper has no canonical text.
    NoFullText,
    /// The text neither passed the full-text check nor was confirmed.
    NotFullText,
    /// The window leaves no room for the paper; `window` is the reported one,
    /// `None` when it was assumed.
    TooLong {
        /// The reported window, or `None` when assumed.
        window: Option<u64>,
    },
    /// The user stopped the run.
    Cancelled,
    /// Continue was asked of a run made with an earlier prompt version: it
    /// is kept as made, and only a new run uses today's prompt.
    EarlierRules,
    /// bmlib's agent failed, after the retries; the step is stored as failed.
    Proposal(ProposalError),
    /// The store failed.
    Store(StoreError),
    /// A defect in this code or the stored run, or Continue asked of a
    /// complete run.
    Internal(String),
}

impl From<StoreError> for TransparencyRunError {
    /// A store failure as the run's error.
    fn from(e: StoreError) -> Self {
        TransparencyRunError::Store(e)
    }
}

impl fmt::Display for TransparencyRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The refusals PICO shares read as PICO's, so every tab says the same.
        match self {
            TransparencyRunError::NoFullText => write!(f, "{}", PicoRunError::NoFullText),
            TransparencyRunError::NotFullText => write!(f, "{}", PicoRunError::NotFullText),
            TransparencyRunError::TooLong { window } => {
                write!(f, "{}", PicoRunError::TooLong { window: *window })
            }
            TransparencyRunError::Cancelled => {
                write!(f, "The transparency assessment was stopped.")
            }
            TransparencyRunError::EarlierRules => write!(
                f,
                "This transparency run was made with an earlier prompt, so it cannot be \
                 continued; re-run it instead."
            ),
            TransparencyRunError::Proposal(e) => write!(f, "{e}"),
            TransparencyRunError::Store(e) => write!(f, "{e}"),
            TransparencyRunError::Internal(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for TransparencyRunError {}

/// The name of `statement` as the tab and the status line show it.
pub fn statement_label(statement: Statement) -> &'static str {
    match statement {
        Statement::Funding => "Funding",
        Statement::ConflictsOfInterest => "Conflicts of interest",
        Statement::DataAvailability => "Data availability",
        Statement::AuthorContributions => "Author contributions",
        Statement::Registration => "Registration",
    }
}

/// What a step asks, in words: the question for `None`, a re-check of
/// `statement` otherwise.
pub fn step_label(statement: Option<Statement>) -> String {
    match statement {
        None => "All five statements".into(),
        Some(s) => format!("Re-check: {}", statement_label(s)),
    }
}

/// The stored word of a failed step's error kind.
fn proposal_kind(e: &ProposalError) -> &'static str {
    match e {
        ProposalError::EmptyInput => "empty_input",
        ProposalError::CondensationFailed(_) => "condensation_failed",
        ProposalError::RequestFailed { .. } => "request_failed",
        ProposalError::Unreadable(_) => "unreadable",
        ProposalError::Stopped => "stopped",
        ProposalError::InvalidSimilarity => "invalid_similarity",
        // bmlib may add kinds; the message still names it.
        _ => "other",
    }
}

/// The characters of paper a run can send to a model with `window` tokens:
/// [`crate::pico::budget_chars`]'s arithmetic over the question for all five
/// statements, which bmlib measures with the longest condense query, so it
/// covers every re-check too. `None` when that is under
/// [`TRANSPARENCY_MIN_BUDGET_CHARS`].
pub fn budget_chars(window: Option<u64>, reply: u64, title: &str) -> Option<usize> {
    paper_budget_chars(
        window,
        reply,
        transparency_prompt_chars(&Statement::ALL),
        title,
        TRANSPARENCY_MIN_BUDGET_CHARS,
    )
}

/// Starts a transparency run on `paper`'s latest text and returns its id.
/// The paper's budget is sized before any call, so a window too small is
/// refused with nothing stored. The question runs, then any re-check its
/// reply needs, each stored as it finishes.
///
/// A stop or a failure keeps every step finished (a reply that arrives as
/// Stop is pressed included) and returns [`TransparencyRunError::Cancelled`]
/// or the failure. The run is left incomplete for [`continue_transparency`],
/// unless the reply kept at a stop was its last step's: that run is complete.
pub fn run_transparency(
    ctx: &mut TransparencyContext,
    paper: &PaperId,
    stop: &AtomicBool,
) -> Result<i64, TransparencyRunError> {
    let result = run_inner(ctx, paper, stop);
    log_failure(&result, &format!("paper {}", paper.as_str()));
    result
}

/// Continues run `run_id` on its own canonical text, even if the paper has a
/// newer one: its failed steps are made pending again, then every pending
/// step runs as in [`run_transparency`], with `ctx.model`, which must be the
/// run's (the command passes it; another is refused as
/// [`TransparencyRunError::Internal`], so no step is stored under a model that
/// did not answer it). A complete run is refused as [`TransparencyRunError::Internal`],
/// a run made with an earlier prompt as
/// [`TransparencyRunError::EarlierRules`], a window too small for the paper as
/// [`TransparencyRunError::TooLong`]; no such run is [`StoreError::NotFound`].
pub fn continue_transparency(
    ctx: &mut TransparencyContext,
    run_id: i64,
    stop: &AtomicBool,
) -> Result<i64, TransparencyRunError> {
    let result = continue_inner(ctx, run_id, stop);
    log_failure(&result, &format!("transparency run {run_id}"));
    result
}

/// Logs a call's failure as the other run tabs do: a stop as info, a store
/// failure or defect as an error, a model failure or a refusal as a warning.
fn log_failure(result: &Result<i64, TransparencyRunError>, what: &str) {
    match result {
        Ok(_) => {}
        Err(TransparencyRunError::Cancelled) => log::info!("{what}: transparency run stopped"),
        Err(e @ (TransparencyRunError::Store(_) | TransparencyRunError::Internal(_))) => {
            log::error!("{what}: transparency run failed: {e}")
        }
        Err(e) => log::warn!("{what}: transparency run failed: {e}"),
    }
}

/// [`run_transparency`] without the logging.
fn run_inner(
    ctx: &mut TransparencyContext,
    paper: &PaperId,
    stop: &AtomicBool,
) -> Result<i64, TransparencyRunError> {
    let stored = full_text(ctx.db, paper).map_err(|e| match e {
        AskError::NoFullText => TransparencyRunError::NoFullText,
        AskError::NotFullText => TransparencyRunError::NotFullText,
        AskError::Store(e) => TransparencyRunError::Store(e),
        other => TransparencyRunError::Internal(other.to_string()),
    })?;
    let canonical = &stored.text;
    let budget = budget_chars(ctx.window, ctx.reply_tokens, title_of(canonical))
        .ok_or(TransparencyRunError::TooLong { window: ctx.window })?;
    cancelled(stop)?;
    let run_id = create_run(ctx.db, paper, stored.id, &ctx.model)?;
    with_agent(ctx, budget, stop, |db, agent, calls| {
        drive(db, agent, calls, run_id, canonical, 0)
    })?;
    Ok(run_id)
}

/// [`continue_transparency`] without the logging.
fn continue_inner(
    ctx: &mut TransparencyContext,
    run_id: i64,
    stop: &AtomicBool,
) -> Result<i64, TransparencyRunError> {
    let run = stored_run(ctx.db, run_id)?
        .ok_or_else(|| StoreError::NotFound(format!("transparency run {run_id}")))?;
    if run.prompt_version != i64::from(TRANSPARENCY_PROMPT_VERSION) {
        return Err(TransparencyRunError::EarlierRules);
    }
    if ctx.model != run.model {
        return Err(TransparencyRunError::Internal(format!(
            "transparency run {run_id} was made with {}: {} cannot continue it",
            run.model, ctx.model
        )));
    }
    if run.status() == RunStatus::Complete {
        return Err(TransparencyRunError::Internal(format!(
            "transparency run {run_id} is complete: there is nothing to continue"
        )));
    }
    let budget = budget_chars(ctx.window, ctx.reply_tokens, title_of(&run.text))
        .ok_or(TransparencyRunError::TooLong { window: ctx.window })?;
    // A stop already set keeps the failed steps' messages.
    cancelled(stop)?;
    reset_failed(ctx.db, run_id)?;
    let done = run
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::Done)
        .count();
    with_agent(ctx, budget, stop, |db, agent, calls| {
        drive(db, agent, calls, run_id, &run.text, done)
    })?;
    Ok(run_id)
}

/// What every call of a run shares: where its events go, the first backoff
/// wait, and the stop.
struct Calls<'s> {
    /// The context's listener.
    on_event: Arc<dyn Fn(TransparencyEvent) + Send + Sync>,
    /// The first backoff wait.
    delay: Duration,
    /// Set when the user pressed Stop.
    stop: &'s AtomicBool,
}

impl Calls<'_> {
    /// Whether a retry may cure `e`: a request that failed but may succeed
    /// again (never a 401 or 404), and only while not stopped. A
    /// condensation's failed request is a [`ProposalError::RequestFailed`]
    /// too, so it is retried the same way.
    fn retryable(&self, e: &ProposalError) -> bool {
        matches!(
            e,
            ProposalError::RequestFailed {
                retryable: true,
                ..
            }
        ) && !is_set(self.stop)
    }

    /// `e` as the run's error: [`TransparencyRunError::Cancelled`] once
    /// stopped (a failure under way still reaches the log), else
    /// [`TransparencyRunError::Proposal`].
    fn failed(&self, e: ProposalError) -> TransparencyRunError {
        if is_set(self.stop) || matches!(e, ProposalError::Stopped) {
            if !matches!(e, ProposalError::Stopped) {
                log::warn!("a transparency call failed as it stopped: {e}");
            }
            TransparencyRunError::Cancelled
        } else {
            TransparencyRunError::Proposal(e)
        }
    }

    /// Tells the listener `event`.
    fn emit(&self, event: TransparencyEvent) {
        (self.on_event)(event);
    }
}

/// Builds the agent for `ctx` (its chat, a condenser over its condenser
/// model reporting progress as events, the reply room as every call's
/// `max_tokens`, `budget` characters of paper, and `stop`) and runs `body`
/// with the store and it.
fn with_agent<T>(
    ctx: &mut TransparencyContext,
    budget: usize,
    stop: &AtomicBool,
    body: impl FnOnce(&mut dyn Db, &mut TransparencyAgent, &Calls) -> Result<T, TransparencyRunError>,
) -> Result<T, TransparencyRunError> {
    let max_tokens = i64::try_from(ctx.reply_tokens).unwrap_or(i64::MAX);
    let calls = Calls {
        on_event: Arc::clone(&ctx.on_event),
        delay: ctx.retry_delay,
        stop,
    };
    let on_event = Arc::clone(&ctx.on_event);
    let mut condenser =
        LlmQueryCondenser::new(ctx.condenser_model, TRANSPARENCY_TEMPERATURE, max_tokens)
            .with_progress(move |info| {
                if let Some(event) = PicoEvent::from_progress(info) {
                    on_event(event.into());
                }
            });
    let mut agent = TransparencyAgent::new(&mut *ctx.chat)
        .with_condenser(&mut condenser)
        .with_temperature(TRANSPARENCY_TEMPERATURE)
        .with_max_tokens(max_tokens)
        .with_condense_config(ProcessingConfig::default().with_max_context_chars(budget))
        .with_stop(stop);
    body(&mut *ctx.db, &mut agent, &calls)
}

/// Runs run `run_id`'s pending steps on `canonical` in id order until none
/// is left. Each step is asked (retried) and its reply stored at once; the
/// store adds the re-checks a condensed reply needs. A stop (checked before
/// each step, and after a reply, which is kept) ends the call as
/// [`TransparencyRunError::Cancelled`]; any other failure fails the step and
/// ends the call with it.
///
/// Each step begun is announced as [`TransparencyEvent::Step`], counted on
/// from `done`, the steps an earlier call finished (0 for a new run).
fn drive(
    db: &mut dyn Db,
    agent: &mut TransparencyAgent,
    calls: &Calls,
    run_id: i64,
    canonical: &CanonicalText,
    done: usize,
) -> Result<(), TransparencyRunError> {
    let title = title_of(canonical);
    let mut begun = done;
    loop {
        let pending = pending_steps(db, run_id)?;
        let Some(step) = pending.first() else {
            return Ok(());
        };
        cancelled(calls.stop)?;
        begun += 1;
        calls.emit(TransparencyEvent::Step {
            index: begun,
            of: begun - 1 + pending.len(),
            label: step_label(step.statement),
        });
        let asked = with_backoff(
            RETRIEVAL_ATTEMPTS,
            calls.delay,
            |e| calls.retryable(e),
            || match step.statement {
                None => agent.assess(title, &canonical.text, MIN_QUOTE_SIMILARITY),
                Some(s) => agent.recheck(title, &canonical.text, s, MIN_QUOTE_SIMILARITY),
            },
        );
        match asked {
            Ok(reply) => {
                save_step(db, step.id, &reply)?;
                // The reply is kept; what is left runs at the next Continue.
                cancelled(calls.stop)?;
            }
            Err(e) => {
                let kind = proposal_kind(&e);
                let e = calls.failed(e);
                if let TransparencyRunError::Proposal(_) = &e {
                    if let Err(store) = fail_step(db, step.id, kind, &e.to_string()) {
                        // The store's failure is returned; the model's must not be lost.
                        log::warn!("transparency run {run_id}: step {} failed: {e}", step.id);
                        return Err(store.into());
                    }
                }
                return Err(e);
            }
        }
    }
}

/// [`TransparencyRunError::Cancelled`] once `stop` is set.
fn cancelled(stop: &AtomicBool) -> Result<(), TransparencyRunError> {
    if is_set(stop) {
        Err(TransparencyRunError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::{MIN_REPLY_TOKENS, UNKNOWN_WINDOW_FIT_TOKENS};
    use crate::identifiers::Identifiers;
    use crate::intake::SourceKind;
    use crate::store::{
        confirm_full_text, create_paper, open_memory_store, save_canonical, save_source, NewSource,
        SourcePlace,
    };
    use crate::transparency_store::{latest_run, StepKind, StoredTransparencyRun};
    use crate::transparency_view::transparency_run_view;
    use bmlib::agents::{ChatJsonError, ChatJsonOutcome};
    use bmlib::fulltext::canonical::{assess_full_text, canonical_from_markdown};
    use bmlib::llm::LLMMessage;
    use bmlib::quality::transparency_agent::{
        EMPTY_DIGEST_EXPLANATION, TRANSPARENCY_CONDENSE_QUERY,
    };
    use bmlib::quality::transparency_models::StatementJudgement;
    use rusqlite::Connection;
    use serde_json::{json, Value};
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    /// A small trial with its end-matter.
    pub(crate) const TRIAL: &str = "# Statins trial\n\n## Methods\n\nWe randomised 200 adults.\n\n## Funding\n\nThis study was funded by the National Heart Foundation.\n";

    /// The funding sentence every answered statement quotes.
    pub(crate) const FUNDED: &str = "This study was funded by the National Heart Foundation.";

    /// What the fake condenser model returns for any call.
    const DIGEST: &str = "This study was funded by the National Heart Foundation.";

    /// A window the whole trial fits in.
    const WIDE: Option<u64> = Some(1_000_000);

    /// Stores `md` as a new confirmed text of `p`; returns its id.
    pub(crate) fn add_text(c: &mut Connection, p: &PaperId, md: &str) -> i64 {
        let canonical = canonical_from_markdown(md);
        let sid = save_source(
            c,
            p,
            NewSource {
                kind: SourceKind::Markdown,
                origin: "paste".into(),
                file_name: None,
                bytes: md.as_bytes().to_vec(),
                decoded: None,
            },
            SourcePlace::App,
        )
        .unwrap();
        let a = assess_full_text(&canonical).unwrap();
        let cid = save_canonical(c, p, sid, &canonical, &a).unwrap();
        confirm_full_text(c, p, cid).unwrap();
        cid
    }

    /// A store holding one paper with `md` as its text, and that text's id.
    pub(crate) fn store_with(md: &str) -> (Connection, PaperId, i64) {
        let mut c = open_memory_store().unwrap();
        let ids = Identifiers {
            pmid: Some("1".into()),
            ..Default::default()
        };
        let p = create_paper(&mut c, &ids, Some("Trial")).unwrap();
        let cid = add_text(&mut c, &p, md);
        (c, p, cid)
    }

    /// The trial with `n` sentences of filler, too long for a tight window.
    fn long_trial(n: usize) -> String {
        let filler: Vec<String> = (0..n)
            .map(|i| format!("Filler sentence number {i} says nothing."))
            .collect();
        format!("{TRIAL}\n{}\n", filler.join(" "))
    }

    /// One scripted reply of the fake chat.
    type Reply = Result<Value, ChatJsonError>;

    /// How the fake chat answers call `n` (0-based) asking `asked`.
    type Respond = Box<dyn FnMut(usize, &[Statement]) -> Reply + Send>;

    /// A chat that answers through a closure, records the statements each
    /// call asked, and can set `stop` during a given call.
    pub(crate) struct FakeChat<'s> {
        respond: Respond,
        asked: Vec<Vec<Statement>>,
        stop_on: Option<(usize, &'s AtomicBool)>,
    }

    impl<'s> FakeChat<'s> {
        /// A chat answering through `respond`.
        pub(crate) fn new(
            respond: impl FnMut(usize, &[Statement]) -> Reply + Send + 'static,
        ) -> Self {
            FakeChat {
                respond: Box::new(respond),
                asked: Vec::new(),
                stop_on: None,
            }
        }

        /// Sets `stop` during call `at`.
        fn stopping(mut self, at: usize, stop: &'s AtomicBool) -> Self {
            self.stop_on = Some((at, stop));
            self
        }
    }

    impl JsonChat for FakeChat<'_> {
        fn chat_json(
            &mut self,
            messages: &[LLMMessage],
            _temperature: f64,
            _max_tokens: i64,
            _max_retries: usize,
            _require_dict: bool,
        ) -> Result<ChatJsonOutcome, ChatJsonError> {
            let n = self.asked.len();
            let asked = asked_statements(&messages.last().unwrap().content);
            self.asked.push(asked.clone());
            if let Some((at, stop)) = self.stop_on {
                if at == n {
                    stop.store(true, Ordering::SeqCst);
                }
            }
            (self.respond)(n, &asked).map(|value| ChatJsonOutcome {
                value,
                attempts: 1,
                repaired: false,
            })
        }
    }

    /// The statements a question defines (a line `funding: who paid …`).
    fn asked_statements(prompt: &str) -> Vec<Statement> {
        prompt
            .lines()
            .filter_map(|l| Statement::parse(l.split_once(':')?.0))
            .collect()
    }

    /// A reply judging each of `asked` as `judge` says, quoting [`FUNDED`]
    /// for every judgement but `not_reported`.
    pub(crate) fn answer(asked: &[Statement], judge: impl Fn(Statement) -> &'static str) -> Reply {
        let statements: Vec<Value> = asked
            .iter()
            .map(|s| {
                let j = judge(*s);
                let quotes: Vec<&str> = if j == "not_reported" { vec![] } else { vec![FUNDED] };
                json!({"statement": s.as_str(), "judgement": j, "explanation": "Because.", "quotes": quotes})
            })
            .collect();
        Ok(json!({ "statements": statements, "funders": [], "conflicts": [], "registry_ids": [] }))
    }

    /// A transport failure a retry may cure.
    fn transport() -> Reply {
        Err(ChatJsonError::Transport {
            message: "connection reset".into(),
            attempts: 1,
            retryable: true,
            status: None,
        })
    }

    /// A refusal no retry cures, such as a 401.
    fn refused() -> Reply {
        Err(ChatJsonError::Transport {
            message: "HTTP 401".into(),
            attempts: 1,
            retryable: false,
            status: Some(401),
        })
    }

    /// A condenser model returning [`DIGEST`].
    #[derive(Default)]
    pub(crate) struct FakeModel;

    impl ContextModel for FakeModel {
        fn complete(&self, _prompt: &str, _t: f64, _m: i64) -> Result<String, String> {
            Ok(DIGEST.to_string())
        }

        fn complete_json(&self, _prompt: &str, _t: f64, _m: i64) -> Result<Value, String> {
            Err("not used by the condenser".to_string())
        }
    }

    /// A context over `c`, `chat` and `model`, with zero retry delay, events
    /// kept in `events`.
    fn context<'a, 's: 'a>(
        c: &'a mut Connection,
        chat: &'a mut FakeChat<'s>,
        model: &'a dyn ContextModel,
        window: Option<u64>,
        events: Arc<Mutex<Vec<TransparencyEvent>>>,
    ) -> TransparencyContext<'a> {
        TransparencyContext {
            db: c,
            chat,
            condenser_model: model,
            model: "ollama:m".into(),
            window,
            reply_tokens: MIN_REPLY_TOKENS,
            retry_delay: Duration::ZERO,
            on_event: Arc::new(move |e| events.lock().unwrap().push(e)),
        }
    }

    /// The smallest window (in steps of 64 tokens) that leaves the paper a
    /// budget: [`long_trial`] is condensed in it.
    fn tight_window() -> Option<u64> {
        (0..)
            .map(|k| k * 64)
            .find(|&w| budget_chars(Some(w), MIN_REPLY_TOKENS, "Statins trial").is_some())
    }

    /// The stored run `id`.
    fn stored(c: &mut Connection, id: i64) -> StoredTransparencyRun {
        stored_run(c, id).unwrap().unwrap()
    }

    /// The step labels the events announced, in order.
    fn labels(events: &Mutex<Vec<TransparencyEvent>>) -> Vec<String> {
        events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                TransparencyEvent::Step { label, .. } => Some(label.clone()),
                _ => None,
            })
            .collect()
    }

    /// Each step the events announced as `(index, of)`, in order.
    fn steps(events: &Mutex<Vec<TransparencyEvent>>) -> Vec<(usize, usize)> {
        events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                TransparencyEvent::Step { index, of, .. } => Some((*index, *of)),
                _ => None,
            })
            .collect()
    }

    /// A paper that fits is one question over the whole text, cited, complete.
    #[test]
    fn a_short_paper_is_one_step() {
        let (mut c, p, _) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let events = Arc::default();
        let mut chat = FakeChat::new(|_, asked| answer(asked, |_| "reported"));
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::clone(&events));
        let id = run_transparency(&mut ctx, &p, &stop).unwrap();
        assert_eq!(chat.asked, vec![Statement::ALL.to_vec()]);
        let run = stored(&mut c, id);
        assert_eq!(run.status(), RunStatus::Complete);
        let reply = run.steps[0].reply.as_ref().unwrap();
        assert_eq!(reply.condensed_from_chars, None);
        assert_eq!(reply.statements[0].quoted.citations.len(), 1);
        assert_eq!(labels(&events), vec!["All five statements"]);
    }

    /// A condensed paper's `not_reported` statements are each re-checked,
    /// alone, and the run completes; the count grows as they are added.
    #[test]
    fn a_condensed_paper_is_rechecked() {
        let (mut c, p, _) = store_with(&long_trial(600));
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let events = Arc::default();
        let mut chat = FakeChat::new(|_, asked| {
            answer(asked, |s| match s {
                Statement::Funding => "reported",
                _ => "not_reported",
            })
        });
        let mut ctx = context(
            &mut c,
            &mut chat,
            &model,
            tight_window(),
            Arc::clone(&events),
        );
        let id = run_transparency(&mut ctx, &p, &stop).unwrap();
        assert_eq!(chat.asked.len(), 5);
        assert_eq!(chat.asked[1], vec![Statement::ConflictsOfInterest]);
        let run = stored(&mut c, id);
        assert_eq!(run.status(), RunStatus::Complete);
        assert_eq!(run.steps.len(), 5);
        assert!(run.steps[1..].iter().all(|s| s.kind() == StepKind::Recheck));
        assert!(run.steps[0]
            .reply
            .as_ref()
            .unwrap()
            .condensed_from_chars
            .is_some());
        // The question is announced as the only step; its reply adds four.
        assert_eq!(steps(&events), vec![(1, 1), (2, 5), (3, 5), (4, 5), (5, 5)]);
        assert_eq!(labels(&events).last().unwrap(), "Re-check: Registration");
        // The condenser's progress reaches the listener as this tab's events,
        // after the step that condenses was announced.
        let events = events.lock().unwrap();
        let first = |wanted: fn(&TransparencyEvent) -> bool| events.iter().position(wanted);
        let condensing = first(|e| matches!(e, TransparencyEvent::Condensing { batch: 1, .. }));
        let condensed = first(|e| matches!(e, TransparencyEvent::Condensed));
        assert!(Some(0) < condensing && condensing < condensed, "{events:?}");
    }

    /// A condenser model that keeps [`DIGEST`] for the question and nothing
    /// for a re-check (its prompt lacks the question's condense query).
    struct EmptyForRechecks;

    impl ContextModel for EmptyForRechecks {
        fn complete(&self, prompt: &str, _t: f64, _m: i64) -> Result<String, String> {
            let question = prompt.contains(TRANSPARENCY_CONDENSE_QUERY);
            Ok(if question {
                DIGEST.to_string()
            } else {
                String::new()
            })
        }

        fn complete_json(&self, _prompt: &str, _t: f64, _m: i64) -> Result<Value, String> {
            Err("not used by the condenser".to_string())
        }
    }

    /// bmlib #909: a re-check whose condensed paper keeps nothing is a done
    /// step, read `not_reported` with bmlib's explanation and no request to
    /// the model, and the tab shows it re-checked with nothing owed.
    #[test]
    fn a_recheck_that_condenses_to_nothing_is_done_and_shown() {
        let (mut c, p, _) = store_with(&long_trial(600));
        let stop = AtomicBool::new(false);
        let mut chat = FakeChat::new(|_, asked| answer(asked, |_| "not_reported"));
        let mut ctx = context(
            &mut c,
            &mut chat,
            &EmptyForRechecks,
            tight_window(),
            Arc::default(),
        );
        let id = run_transparency(&mut ctx, &p, &stop).unwrap();
        assert_eq!(chat.asked, vec![Statement::ALL.to_vec()]);
        let run = stored(&mut c, id);
        assert_eq!(run.status(), RunStatus::Complete);
        assert_eq!(run.steps.len(), 6);
        assert!(run.steps.iter().all(|s| s.status == StepStatus::Done));
        let view = transparency_run_view(&mut c, id).unwrap();
        for s in &view.statements {
            assert_eq!(s.judgement.as_deref(), Some("not_reported"));
            assert!(s.rechecked && !s.recheck_owed);
            assert_eq!(s.explanation.as_deref(), Some(EMPTY_DIGEST_EXPLANATION));
            assert!(s.quotes.citations.is_empty());
        }
    }

    /// Each condensation event of PICO's is this tab's, field for field.
    #[test]
    fn condensation_events_are_pico_s() {
        let condensing = PicoEvent::Condensing {
            batch: 2,
            batches: 3,
            level: 1,
        };
        assert_eq!(
            TransparencyEvent::from(condensing),
            TransparencyEvent::Condensing {
                batch: 2,
                batches: 3,
                level: 1
            }
        );
        assert_eq!(
            TransparencyEvent::from(PicoEvent::Condensed),
            TransparencyEvent::Condensed
        );
        let other = PicoEvent::Other {
            stage: "s".into(),
            message: "m".into(),
        };
        assert_eq!(
            TransparencyEvent::from(other),
            TransparencyEvent::Other {
                stage: "s".into(),
                message: "m".into()
            }
        );
    }

    /// A failure after the retries fails the step; Continue asks it again,
    /// with the run's own text, and completes the run.
    #[test]
    fn a_failed_step_is_continued() {
        let (mut c, p, cid) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|n, asked| {
            if n < RETRIEVAL_ATTEMPTS as usize {
                transport()
            } else {
                answer(asked, |_| "reported")
            }
        });
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Proposal(_))), "{r:?}");
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        let run = stored(&mut c, id);
        assert_eq!(run.steps[0].status, StepStatus::Failed);
        assert_eq!(run.steps[0].error.as_ref().unwrap().kind, "request_failed");
        // A newer text does not move Continue off the run's own.
        add_text(
            &mut c,
            &p,
            "# Other\n\nAnother text entirely, long enough.\n",
        );
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        assert_eq!(continue_transparency(&mut ctx, id, &stop).unwrap(), id);
        let run = stored(&mut c, id);
        assert_eq!(run.canonical_id, cid);
        assert_eq!(run.status(), RunStatus::Complete);
        // The quote is the run's own text's: on the newer one it is not found.
        let funding = &run.steps[0].reply.as_ref().unwrap().statements[0];
        assert_eq!(funding.judgement, StatementJudgement::Reported);
        assert_eq!(funding.quoted.citations.len(), 1);
        assert_eq!(run.steps[0].error, None);
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        assert!(matches!(
            continue_transparency(&mut ctx, id, &stop),
            Err(TransparencyRunError::Internal(_))
        ));
        // Another model's chat never continues it (#195).
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        ctx.model = "ollama:other".into();
        let r = continue_transparency(&mut ctx, id, &stop);
        assert!(
            matches!(&r, Err(TransparencyRunError::Internal(why)) if why.contains("ollama:other")),
            "{r:?}"
        );
    }

    /// A refusal is not retried.
    #[test]
    fn a_refusal_is_not_retried() {
        let (mut c, p, _) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, _| refused());
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(
            matches!(
                r,
                Err(TransparencyRunError::Proposal(
                    ProposalError::RequestFailed { .. }
                ))
            ),
            "{r:?}"
        );
        assert_eq!(chat.asked.len(), 1);
    }

    /// A call that fails as Stop is pressed is not retried and does not fail
    /// its step: the step stays pending, without an error.
    #[test]
    fn a_failure_at_a_stop_leaves_the_step_pending() {
        let (mut c, p, cid) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, _| transport()).stopping(0, &stop);
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Cancelled)), "{r:?}");
        assert_eq!(chat.asked.len(), 1);
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        let run = stored(&mut c, id);
        assert_eq!(
            (run.steps[0].status, &run.steps[0].error),
            (StepStatus::Pending, &None)
        );
    }

    /// A reply bmlib cannot read, and cannot on its own second ask, fails the
    /// step as `unreadable` without a backoff retry on top; Continue with a
    /// good reply completes the run.
    #[test]
    fn an_unreadable_reply_fails_the_step() {
        let (mut c, p, cid) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|n, asked| {
            if n < 2 {
                Ok(json!({}))
            } else {
                answer(asked, |_| "reported")
            }
        });
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(
            matches!(
                r,
                Err(TransparencyRunError::Proposal(ProposalError::Unreadable(_)))
            ),
            "{r:?}"
        );
        assert_eq!(chat.asked.len(), 2);
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        let run = stored(&mut c, id);
        assert_eq!(run.steps[0].status, StepStatus::Failed);
        assert_eq!(run.steps[0].error.as_ref().unwrap().kind, "unreadable");
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        continue_transparency(&mut ctx, id, &stop).unwrap();
        assert_eq!(stored(&mut c, id).status(), RunStatus::Complete);
    }

    /// A claim whose quote is not in the paper is stored as not reported and
    /// unbacked, the quote kept as not found, and cites nothing.
    #[test]
    fn an_unlocated_quote_is_stored_unbacked() {
        let (mut c, p, cid) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let lost = "The sponsor had no role in the design of the study.";
        let mut chat = FakeChat::new(move |_, asked| {
            let statements: Vec<Value> = asked
                .iter()
                .map(|s| json!({"statement": s.as_str(), "judgement": "reported", "explanation": "Because.", "quotes": [lost]}))
                .collect();
            Ok(
                json!({ "statements": statements, "funders": [], "conflicts": [], "registry_ids": [] }),
            )
        });
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let id = run_transparency(&mut ctx, &p, &stop).unwrap();
        let run = stored(&mut c, id);
        let funding = &run.steps[0].reply.as_ref().unwrap().statements[0];
        assert_eq!(
            (funding.judgement, funding.model_judgement, funding.unbacked),
            (
                StatementJudgement::NotReported,
                StatementJudgement::Reported,
                true
            )
        );
        assert_eq!(funding.quoted.quotes_not_found, vec![lost.to_string()]);
        assert!(funding.quoted.citations.is_empty());
        assert!(!crate::transparency_store::has_citations(&mut c, cid).unwrap());
    }

    /// Continue after a stop asks each pending re-check alone, never the
    /// question again, counting on from the steps done; a re-check that
    /// fails leaves the question done and the later ones pending.
    #[test]
    fn continue_runs_the_pending_rechecks() {
        let (mut c, p, cid) = store_with(&long_trial(600));
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        // Call 0 is the question; call 2 (the second re-check) is refused once.
        let mut chat = FakeChat::new(|n, asked| {
            if n == 2 {
                refused()
            } else {
                answer(asked, |_| "not_reported")
            }
        })
        .stopping(0, &stop);
        let mut ctx = context(&mut c, &mut chat, &model, tight_window(), Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Cancelled)), "{r:?}");
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        stop.store(false, Ordering::SeqCst);

        let events = Arc::default();
        let mut ctx = context(
            &mut c,
            &mut chat,
            &model,
            tight_window(),
            Arc::clone(&events),
        );
        let r = continue_transparency(&mut ctx, id, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Proposal(_))), "{r:?}");
        let run = stored(&mut c, id);
        let statuses: Vec<_> = run.steps.iter().map(|s| s.status).collect();
        assert_eq!(
            statuses,
            vec![
                StepStatus::Done,
                StepStatus::Done,
                StepStatus::Failed,
                StepStatus::Pending,
                StepStatus::Pending,
                StepStatus::Pending,
            ]
        );
        assert_eq!(run.steps[2].error.as_ref().unwrap().kind, "request_failed");
        assert_eq!(steps(&events), vec![(2, 6), (3, 6)]);

        let events = Arc::default();
        let mut ctx = context(
            &mut c,
            &mut chat,
            &model,
            tight_window(),
            Arc::clone(&events),
        );
        continue_transparency(&mut ctx, id, &stop).unwrap();
        assert_eq!(stored(&mut c, id).status(), RunStatus::Complete);
        assert_eq!(steps(&events), vec![(3, 6), (4, 6), (5, 6), (6, 6)]);
        // One question, then one statement a call: seven calls with the refusal.
        assert_eq!(chat.asked.len(), 7);
        assert_eq!(chat.asked[0], Statement::ALL.to_vec());
        assert!(chat.asked[1..].iter().all(|a| a.len() == 1));
        assert_eq!(chat.asked[3], vec![Statement::ConflictsOfInterest]);
    }

    /// A reply that arrives as Stop is pressed is kept; the re-checks it
    /// added stay pending for Continue.
    #[test]
    fn a_reply_kept_at_a_stop() {
        let (mut c, p, cid) = store_with(&long_trial(600));
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat =
            FakeChat::new(|_, asked| answer(asked, |_| "not_reported")).stopping(0, &stop);
        let mut ctx = context(&mut c, &mut chat, &model, tight_window(), Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Cancelled)), "{r:?}");
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        let run = stored(&mut c, id);
        assert_eq!(run.steps[0].status, StepStatus::Done);
        assert_eq!(run.steps.len(), 6);
        assert_eq!(run.status(), RunStatus::Incomplete);
        assert_eq!(chat.asked.len(), 1);
    }

    /// Continue refuses a run made with an earlier prompt.
    #[test]
    fn continue_refuses_an_earlier_prompt() {
        let (mut c, p, cid) = store_with(TRIAL);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        bmlib::db::execute(
            &mut c,
            "UPDATE transparency_runs SET prompt_version = 0",
            &[],
        )
        .unwrap();
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, asked| answer(asked, |_| "reported"));
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        assert!(matches!(
            continue_transparency(&mut ctx, id, &stop),
            Err(TransparencyRunError::EarlierRules)
        ));
        assert!(chat.asked.is_empty());
    }

    /// No text and a window too small ask nothing, and the second stores
    /// nothing.
    #[test]
    fn refusals_store_nothing() {
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, asked| answer(asked, |_| "reported"));
        let mut c = open_memory_store().unwrap();
        let p = create_paper(&mut c, &Identifiers::default(), Some("T")).unwrap();
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        assert!(matches!(
            run_transparency(&mut ctx, &p, &stop),
            Err(TransparencyRunError::NoFullText)
        ));
        let (mut c, p, _) = store_with(TRIAL);
        let mut ctx = context(&mut c, &mut chat, &model, Some(64), Arc::default());
        assert!(matches!(
            run_transparency(&mut ctx, &p, &stop),
            Err(TransparencyRunError::TooLong { window: Some(64) })
        ));
        assert!(chat.asked.is_empty());
        assert_eq!(run_count(&mut c), 0);
    }

    /// The transparency runs stored in `c`.
    fn run_count(c: &mut Connection) -> i64 {
        bmlib::db::fetch_one(c, "SELECT count(*) AS n FROM transparency_runs", &[])
            .unwrap()
            .unwrap()
            .get_i64("n")
            .unwrap()
    }

    /// A text that neither passed the full-text check nor was confirmed, and
    /// a stop set before the run starts, ask nothing and store no run.
    #[test]
    fn an_unconfirmed_text_and_an_early_stop_store_nothing() {
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, asked| answer(asked, |_| "reported"));
        let mut c = open_memory_store().unwrap();
        let p = create_paper(&mut c, &Identifiers::default(), Some("T")).unwrap();
        let md = "Just a body.\n";
        let canonical = canonical_from_markdown(md);
        let source = NewSource {
            kind: SourceKind::Markdown,
            origin: "paste".into(),
            file_name: None,
            bytes: md.as_bytes().to_vec(),
            decoded: None,
        };
        let sid = save_source(&mut c, &p, source, SourcePlace::App).unwrap();
        let a = assess_full_text(&canonical).unwrap();
        save_canonical(&mut c, &p, sid, &canonical, &a).unwrap();
        let stop = AtomicBool::new(false);
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::NotFullText)), "{r:?}");
        assert_eq!(run_count(&mut c), 0);

        let (mut c, p, _) = store_with(TRIAL);
        let stop = AtomicBool::new(true);
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = run_transparency(&mut ctx, &p, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Cancelled)), "{r:?}");
        assert_eq!(run_count(&mut c), 0);
        assert!(chat.asked.is_empty());
    }

    /// Continue with the stop already set, or with a window too small for the
    /// paper, asks nothing and leaves a failed step failed, with its error;
    /// Continue on a run that is not stored says so.
    #[test]
    fn a_refused_continue_leaves_failed_steps_failed() {
        let (mut c, p, cid) = store_with(TRIAL);
        let stop = AtomicBool::new(false);
        let model = FakeModel;
        let mut chat = FakeChat::new(|_, _| refused());
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        run_transparency(&mut ctx, &p, &stop).unwrap_err();
        let id = latest_run(&mut c, &p, cid).unwrap().unwrap();
        let failed = stored(&mut c, id).steps[0].clone();
        assert_eq!(failed.status, StepStatus::Failed);

        stop.store(true, Ordering::SeqCst);
        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = continue_transparency(&mut ctx, id, &stop);
        assert!(matches!(r, Err(TransparencyRunError::Cancelled)), "{r:?}");
        stop.store(false, Ordering::SeqCst);
        let mut ctx = context(&mut c, &mut chat, &model, Some(64), Arc::default());
        let r = continue_transparency(&mut ctx, id, &stop);
        assert!(
            matches!(r, Err(TransparencyRunError::TooLong { window: Some(64) })),
            "{r:?}"
        );
        let after = stored(&mut c, id).steps[0].clone();
        assert_eq!(
            (after.status, after.error),
            (StepStatus::Failed, failed.error)
        );
        assert_eq!(chat.asked.len(), 1);

        let mut ctx = context(&mut c, &mut chat, &model, WIDE, Arc::default());
        let r = continue_transparency(&mut ctx, id + 1, &stop);
        assert!(
            matches!(r, Err(TransparencyRunError::Store(StoreError::NotFound(_)))),
            "{r:?}"
        );
    }

    /// The refusals PICO shares read as PICO's; a stop and an earlier prompt
    /// have this tab's words; the rest read as the error they carry.
    #[test]
    fn errors_in_words() {
        type E = TransparencyRunError;
        for (ours, pico) in [
            (E::NoFullText, PicoRunError::NoFullText),
            (E::NotFullText, PicoRunError::NotFullText),
            (
                E::TooLong { window: Some(64) },
                PicoRunError::TooLong { window: Some(64) },
            ),
            (
                E::TooLong { window: None },
                PicoRunError::TooLong { window: None },
            ),
        ] {
            assert_eq!(ours.to_string(), pico.to_string());
        }
        assert_eq!(
            E::Cancelled.to_string(),
            "The transparency assessment was stopped."
        );
        assert_eq!(
            E::EarlierRules.to_string(),
            "This transparency run was made with an earlier prompt, so it cannot be continued; \
             re-run it instead."
        );
        assert_eq!(
            E::Proposal(ProposalError::Stopped).to_string(),
            ProposalError::Stopped.to_string()
        );
        let store = StoreError::NotFound("transparency run 7".into());
        assert_eq!(
            E::from(StoreError::NotFound("transparency run 7".into())).to_string(),
            store.to_string()
        );
        assert_eq!(E::Internal("a defect".into()).to_string(), "a defect");
    }

    /// The paper's budget is what the window leaves after the reply, the
    /// question and the title, and none below the minimum; an unknown window
    /// is sized as the one assumed.
    #[test]
    fn the_budget_is_what_the_window_leaves() {
        let tight = tight_window().unwrap();
        assert_eq!(
            budget_chars(Some(tight - 64), MIN_REPLY_TOKENS, "Statins trial"),
            None
        );
        let least = budget_chars(Some(tight), MIN_REPLY_TOKENS, "Statins trial").unwrap();
        assert!(least >= TRANSPARENCY_MIN_BUDGET_CHARS);
        let wide = budget_chars(WIDE, MIN_REPLY_TOKENS, "Statins trial").unwrap();
        assert!(wide > least);
        // A larger reply and a longer title each leave the paper less.
        assert!(budget_chars(WIDE, MIN_REPLY_TOKENS + 1000, "Statins trial").unwrap() < wide);
        assert!(
            budget_chars(WIDE, MIN_REPLY_TOKENS, &"Statins trial ".repeat(100)).unwrap() < wide
        );
        assert_eq!(
            budget_chars(None, MIN_REPLY_TOKENS, "Statins trial"),
            budget_chars(
                Some(UNKNOWN_WINDOW_FIT_TOKENS),
                MIN_REPLY_TOKENS,
                "Statins trial"
            )
        );
    }

    /// The labels the status line and the failed-step lines use.
    #[test]
    fn step_labels() {
        assert_eq!(step_label(None), "All five statements");
        assert_eq!(
            step_label(Some(Statement::ConflictsOfInterest)),
            "Re-check: Conflicts of interest"
        );
        assert_eq!(proposal_kind(&ProposalError::Stopped), "stopped");
    }
}
