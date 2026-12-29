//! Transparency runs on one paper (design 2026-12-09, §5), stored step by
//! step. A run starts with one `pending` [`StepKind::Assess`] step asking all
//! five statements; each step is stored the moment it finishes, so a run that
//! is stopped or fails keeps what it finished and Continue runs only what is
//! left. A run is on one canonical text, so every stored span points into it.
//!
//! A done step holds bmlib's reply whole ([`TransparencyReply::to_json`]):
//! its judgements as bmlib read them, its facts, and its citations as
//! code-point spans into the run's text. Reading it back never judges again.
//! Which answer is shown for a statement (the newest re-check's, else the
//! question's) is the view's call ([`crate::transparency_view`]); the store
//! keeps every answer. A run is complete when every step is done.

use bmlib::db::{execute, fetch_all, fetch_one, transaction_with, Db, Row, Value};
use bmlib::fulltext::canonical::CanonicalText;
use bmlib::quality::transparency_agent::TRANSPARENCY_PROMPT_VERSION;
use bmlib::quality::transparency_models::StatementJudgement;
use bmlib::quality::transparency_models::{Quoted, Statement, TransparencyReply};
use serde::Serialize;

use crate::prisma_store::vocabulary;
use crate::store::{canonical_by_id, last_id, PaperId, StoreError};

// The stored vocabulary below mirrors the `CHECK` constraints of migration 22
// (`schema.rs`); it is the schema's, not a setting, so it lives here.

vocabulary! {
    /// What a step asks, as `transparency_steps.kind` stores it.
    StepKind {
        /// All five statements over the paper (or its digest).
        Assess = "assess",
        /// One statement a condensed reply found not reported, asked alone
        /// over a digest made for it (§4.3).
        Recheck = "recheck",
    }
}

vocabulary! {
    /// Where a step stands, as `transparency_steps.status` stores it.
    StepStatus {
        /// Not yet asked: Continue runs it.
        Pending = "pending",
        /// Asked and stored, with its reply.
        Done = "done",
        /// Its call failed after its retries; it holds no reply.
        Failed = "failed",
    }
}

vocabulary! {
    /// Where a run stands: derived from its steps, never stored.
    RunStatus {
        /// A step is still pending or failed.
        Incomplete = "incomplete",
        /// Every step is done.
        Complete = "complete",
    }
}

impl StepKind {
    /// What a step asking `statement` is: a re-check of that statement, or
    /// the question (all five) for `None`. A step holds its statement only,
    /// so its kind and statement cannot disagree.
    pub fn asking(statement: Option<Statement>) -> Self {
        match statement {
            Some(_) => StepKind::Recheck,
            None => StepKind::Assess,
        }
    }
}

/// A step left to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingStep {
    /// The step's row id.
    pub id: i64,
    /// The statement a re-check asks; `None` for [`StepKind::Assess`].
    pub statement: Option<Statement>,
}

impl PendingStep {
    /// What it asks ([`StepKind::asking`]).
    pub fn kind(&self) -> StepKind {
        StepKind::asking(self.statement)
    }
}

/// Why a step failed, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepError {
    /// The error's kind (bmlib's, or the run's).
    pub kind: String,
    /// The error in words.
    pub message: String,
}

/// One stored step.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredStep {
    /// The step's row id; id order is the order the steps were asked in.
    pub id: i64,
    /// The statement a re-check asks; `None` for [`StepKind::Assess`].
    pub statement: Option<Statement>,
    /// Where it stands.
    pub status: StepStatus,
    /// The reply, set exactly when the step is done.
    pub reply: Option<TransparencyReply>,
    /// Why it failed. A step Continue made pending again keeps its last
    /// error until it is saved, so the view can still name it.
    pub error: Option<StepError>,
}

impl StoredStep {
    /// What it asks ([`StepKind::asking`]).
    pub fn kind(&self) -> StepKind {
        StepKind::asking(self.statement)
    }
}

/// A stored run with its steps and the text its spans point into.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredTransparencyRun {
    /// The run's row id.
    pub id: i64,
    /// The canonical text it ran on.
    pub canonical_id: i64,
    /// That text.
    pub text: CanonicalText,
    /// The `provider:model` that ran it.
    pub model: String,
    /// bmlib's `TRANSPARENCY_PROMPT_VERSION` when it was made.
    pub prompt_version: i64,
    /// When it was started (UTC, `YYYY-MM-DD HH:MM:SS`).
    pub created_at: String,
    /// Its steps, in id order.
    pub steps: Vec<StoredStep>,
}

impl StoredTransparencyRun {
    /// Complete when every step is done.
    pub fn status(&self) -> RunStatus {
        status_of(self.steps.iter().map(|s| s.status))
    }
}

/// One line of a paper's run list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TransparencyRunSummary {
    /// The run's row id.
    pub id: i64,
    /// The canonical text it ran on.
    pub canonical_id: i64,
    /// The model that ran it.
    pub model: String,
    /// When it was started (UTC, `YYYY-MM-DD HH:MM:SS`).
    pub created_at: String,
    /// Where it stands.
    pub status: RunStatus,
    /// Whether it was made with another prompt than today's: Continue
    /// refuses it, so it never holds back a new run.
    pub earlier_rules: bool,
}

/// [`RunStatus::Complete`] when every one of `steps` is done.
fn status_of(mut steps: impl Iterator<Item = StepStatus>) -> RunStatus {
    if steps.all(|s| s == StepStatus::Done) {
        RunStatus::Complete
    } else {
        RunStatus::Incomplete
    }
}

/// Starts a run on canonical text `canonical_id` of `paper` with `model`:
/// the run, at bmlib's current prompt version, and its one `pending` assess
/// step, in one transaction. Returns the run's id. A text that is not
/// `paper`'s is [`StoreError::Corrupt`], and nothing is written.
pub fn create_run(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
    model: &str,
) -> Result<i64, StoreError> {
    if canonical_by_id(db, paper, canonical_id)?.is_none() {
        return Err(StoreError::Corrupt(format!(
            "canonical text {canonical_id} is not paper {}'s",
            paper.as_str()
        )));
    }
    transaction_with(db, |tx| {
        execute(
            tx,
            "INSERT INTO transparency_runs (paper_id, canonical_id, model, prompt_version)
             VALUES (?, ?, ?, ?)",
            &[
                Value::from(paper.as_str()),
                Value::from(canonical_id),
                Value::from(model),
                Value::from(i64::from(TRANSPARENCY_PROMPT_VERSION)),
            ],
        )?;
        let run_id = last_id(tx)?;
        insert_step(tx, run_id, None)?;
        Ok(run_id)
    })
}

/// Inserts a `pending` step: the assess step for `None`, a re-check of
/// `statement` otherwise.
fn insert_step(
    db: &mut dyn Db,
    run_id: i64,
    statement: Option<Statement>,
) -> Result<(), StoreError> {
    let kind = StepKind::asking(statement);
    execute(
        db,
        "INSERT INTO transparency_steps (run_id, kind, statement, status) VALUES (?, ?, ?, ?)",
        &[
            Value::from(run_id),
            Value::from(kind.as_str()),
            Value::from(statement.map(Statement::as_str)),
            Value::from(StepStatus::Pending.as_str()),
        ],
    )?;
    Ok(())
}

/// The run's `pending` steps in id order: what is left to ask.
pub fn pending_steps(db: &mut dyn Db, run_id: i64) -> Result<Vec<PendingStep>, StoreError> {
    let rows = fetch_all(
        db,
        "SELECT id, kind, statement FROM transparency_steps
         WHERE run_id = ? AND status = ? ORDER BY id",
        &[
            Value::from(run_id),
            Value::from(StepStatus::Pending.as_str()),
        ],
    )?;
    rows.iter()
        .map(|r| {
            let id = r.get_i64("id")?;
            let (_, statement) = kind_and_statement(r).map_err(|e| step_corrupt(id, &e))?;
            Ok(PendingStep { id, statement })
        })
        .collect()
}

/// [`StoreError::Corrupt`] naming step `id` and `why`.
fn step_corrupt(id: i64, why: &str) -> StoreError {
    StoreError::Corrupt(format!("transparency step {id}: {why}"))
}

/// A step row's kind and statement, which must agree: a statement exactly
/// on a re-check.
fn kind_and_statement(r: &Row) -> Result<(StepKind, Option<Statement>), String> {
    let kind = r.get_str("kind").map_err(|e| e.to_string())?;
    let kind = StepKind::parse(kind).ok_or_else(|| format!("unknown kind {kind:?}"))?;
    let statement = match r.get("statement").map_err(|e| e.to_string())?.as_str() {
        Some(s) => Some(Statement::parse(s).ok_or_else(|| format!("unknown statement {s:?}"))?),
        None => None,
    };
    match (kind, statement) {
        (StepKind::Assess, None) | (StepKind::Recheck, Some(_)) => Ok((kind, statement)),
        _ => Err("its kind and statement disagree".into()),
    }
}

/// Step `step_id`'s run and kind, refusing a step that is not pending: a
/// missing step is [`StoreError::NotFound`], one done or failed
/// [`StoreError::Corrupt`].
fn pending_step(db: &mut dyn Db, step_id: i64) -> Result<(i64, StepKind), StoreError> {
    let row = fetch_one(
        db,
        "SELECT run_id, kind, statement, status FROM transparency_steps WHERE id = ?",
        &[Value::from(step_id)],
    )?
    .ok_or_else(|| StoreError::NotFound(format!("transparency step {step_id}")))?;
    let (kind, _) = kind_and_statement(&row).map_err(|e| step_corrupt(step_id, &e))?;
    let status = row.get_str("status")?;
    if status != StepStatus::Pending.as_str() {
        return Err(step_corrupt(
            step_id,
            &format!("it is {status}, not pending"),
        ));
    }
    Ok((row.get_i64("run_id")?, kind))
}

/// Stores `reply` on pending step `step_id`, marks it done and clears the
/// error an earlier failure left, in one transaction with its follow-ups: on an assess step whose reply was
/// condensed, one `pending` re-check per statement shown `not_reported`, in
/// [`Statement::ALL`] order (§4.3), so no crash can complete a run that
/// skipped them. A re-check adds none. A step that is not pending is
/// [`StoreError::Corrupt`] and nothing is written; no such step is
/// [`StoreError::NotFound`].
pub fn save_step(
    db: &mut dyn Db,
    step_id: i64,
    reply: &TransparencyReply,
) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        let (run_id, kind) = pending_step(tx, step_id)?;
        execute(
            tx,
            "UPDATE transparency_steps
             SET status = ?, reply_json = ?, error_kind = NULL, error_message = NULL
             WHERE id = ?",
            &[
                Value::from(StepStatus::Done.as_str()),
                Value::from(reply.to_json().to_string()),
                Value::from(step_id),
            ],
        )?;
        if kind == StepKind::Assess && reply.condensed_from_chars.is_some() {
            for statement in rechecks_due(reply) {
                insert_step(tx, run_id, Some(statement))?;
            }
        }
        Ok(())
    })
}

/// The statements a condensed reply shows `not_reported`, in
/// [`Statement::ALL`] order: what a re-check asks again.
fn rechecks_due(reply: &TransparencyReply) -> Vec<Statement> {
    Statement::ALL
        .into_iter()
        .filter(|s| {
            reply
                .statements
                .iter()
                .any(|a| a.statement == *s && a.judgement == StatementJudgement::NotReported)
        })
        .collect()
}

/// Marks pending step `step_id` failed with the error's `kind` and `message`
/// to show. A step that is not pending is [`StoreError::Corrupt`]; no such
/// step is [`StoreError::NotFound`].
pub fn fail_step(
    db: &mut dyn Db,
    step_id: i64,
    kind: &str,
    message: &str,
) -> Result<(), StoreError> {
    transaction_with(db, |tx| {
        pending_step(tx, step_id)?;
        execute(
            tx,
            "UPDATE transparency_steps SET status = ?, error_kind = ?, error_message = ?
             WHERE id = ?",
            &[
                Value::from(StepStatus::Failed.as_str()),
                Value::from(kind),
                Value::from(message),
                Value::from(step_id),
            ],
        )?;
        Ok(())
    })
}

/// Makes run `run_id`'s failed steps pending again and returns how many:
/// Continue calls it before running what is pending. Each keeps its error
/// until it is saved, so a Continue that stops or fails before reaching it
/// still shows why it failed.
pub fn reset_failed(db: &mut dyn Db, run_id: i64) -> Result<usize, StoreError> {
    let n = execute(
        db,
        "UPDATE transparency_steps SET status = ? WHERE run_id = ? AND status = ?",
        &[
            Value::from(StepStatus::Pending.as_str()),
            Value::from(run_id),
            Value::from(StepStatus::Failed.as_str()),
        ],
    )?;
    usize::try_from(n).map_err(|_| StoreError::Corrupt(format!("{n} steps reset")))
}

/// Stored run `run_id` with its steps and text, or `None` if there is no
/// such run. A row this code never writes (an unknown word, a done step
/// without a reply or with one bmlib cannot read, a failed step without its
/// error) is [`StoreError::Corrupt`], naming it; so are steps that do not
/// make a run (`check_shape`).
pub fn run(db: &mut dyn Db, run_id: i64) -> Result<Option<StoredTransparencyRun>, StoreError> {
    let Some(r) = fetch_one(
        db,
        "SELECT paper_id, canonical_id, model, prompt_version, created_at
         FROM transparency_runs WHERE id = ?",
        &[Value::from(run_id)],
    )?
    else {
        return Ok(None);
    };
    let paper = PaperId(r.get_str("paper_id")?.to_string());
    let canonical_id = r.get_i64("canonical_id")?;
    let text = canonical_by_id(db, &paper, canonical_id)?
        .ok_or_else(|| {
            StoreError::Corrupt(format!(
                "transparency run {run_id}: its canonical text is not stored"
            ))
        })?
        .text;
    let rows = fetch_all(
        db,
        "SELECT id, kind, statement, status, reply_json, error_kind, error_message
         FROM transparency_steps WHERE run_id = ? ORDER BY id",
        &[Value::from(run_id)],
    )?;
    let steps = rows.iter().map(step_from).collect::<Result<Vec<_>, _>>()?;
    check_shape(run_id, &steps)?;
    Ok(Some(StoredTransparencyRun {
        id: run_id,
        canonical_id,
        text,
        model: r.get_str("model")?.to_string(),
        prompt_version: r.get_i64("prompt_version")?,
        created_at: r.get_str("created_at")?.to_string(),
        steps,
    }))
}

/// Refuses steps this code never stores for one run, as
/// [`StoreError::Corrupt`] naming `run_id` (#195, #198): none at all (it
/// would read as complete), a first step that is not the question, the
/// question asked twice, a re-check beside a question not done, and a done
/// step whose reply lacks a statement it asked (all five for the question,
/// its own for a re-check; the view would else show the question's answer
/// for a re-check, and none for the question).
fn check_shape(run_id: i64, steps: &[StoredStep]) -> Result<(), StoreError> {
    let bad = |why: String| StoreError::Corrupt(format!("transparency run {run_id}: {why}"));
    let Some((question, rechecks)) = steps.split_first() else {
        return Err(bad("it has no steps".into()));
    };
    if question.kind() != StepKind::Assess {
        return Err(bad(format!(
            "its first step {} is not the question",
            question.id
        )));
    }
    if let Some(s) = rechecks.iter().find(|s| s.kind() == StepKind::Assess) {
        return Err(bad(format!("step {} asks the question again", s.id)));
    }
    if !rechecks.is_empty() && question.status != StepStatus::Done {
        return Err(bad("it has re-checks, but its question is not done".into()));
    }
    for step in steps {
        let Some(reply) = &step.reply else { continue };
        // shortcut: today's statements, whatever the run's prompt_version; judge a run
        // by its own version's list once a prompt version adds a statement.
        let asked = match &step.statement {
            Some(s) => std::slice::from_ref(s),
            None => &Statement::ALL[..],
        };
        let answered = |s: &Statement| reply.statements.iter().any(|a| a.statement == *s);
        if let Some(s) = asked.iter().find(|s| !answered(s)) {
            return Err(bad(format!(
                "step {} is done without an answer on {}",
                step.id,
                s.as_str()
            )));
        }
    }
    Ok(())
}

/// One step row read back.
fn step_from(r: &Row) -> Result<StoredStep, StoreError> {
    let id = r.get_i64("id")?;
    let bad = |why: &str| step_corrupt(id, why);
    let (_, statement) = kind_and_statement(r).map_err(|e| bad(&e))?;
    let status = r.get_str("status")?;
    let status =
        StepStatus::parse(status).ok_or_else(|| bad(&format!("unknown status {status:?}")))?;
    let reply = match r.get("reply_json")?.as_str() {
        Some(json) => Some(reply_from_json(json).map_err(|e| bad(&e))?),
        None => None,
    };
    let error = match (
        r.get("error_kind")?.as_str(),
        r.get("error_message")?.as_str(),
    ) {
        (Some(kind), Some(message)) => Some(StepError {
            kind: kind.to_string(),
            message: message.to_string(),
        }),
        (None, None) => None,
        _ => return Err(bad("its error is half stored")),
    };
    if (status == StepStatus::Done) != reply.is_some() {
        return Err(bad("a reply is stored exactly on a done step"));
    }
    if status == StepStatus::Failed && error.is_none() {
        return Err(bad("it failed without an error"));
    }
    Ok(StoredStep {
        id,
        statement,
        status,
        reply,
        error,
    })
}

/// A reply stored as [`TransparencyReply::to_json`], read back by bmlib.
fn reply_from_json(json: &str) -> Result<TransparencyReply, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("its reply is not JSON: {e}"))?;
    TransparencyReply::from_json(&value).map_err(|e| format!("its reply cannot be read: {e}"))
}

/// The newest run on canonical text `canonical_id` of `paper`, complete or not.
pub fn latest_run(
    db: &mut dyn Db,
    paper: &PaperId,
    canonical_id: i64,
) -> Result<Option<i64>, StoreError> {
    let row = fetch_one(
        db,
        "SELECT max(id) AS id FROM transparency_runs WHERE paper_id = ? AND canonical_id = ?",
        &[Value::from(paper.as_str()), Value::from(canonical_id)],
    )?;
    Ok(match row {
        Some(r) => r.get("id")?.as_i64(),
        None => None,
    })
}

/// Every run on `paper`, newest first, each with its derived status and
/// whether its prompt is not today's.
pub fn runs(db: &mut dyn Db, paper: &PaperId) -> Result<Vec<TransparencyRunSummary>, StoreError> {
    let rows = fetch_all(
        db,
        "SELECT r.id, r.canonical_id, r.model, r.created_at, r.prompt_version,
                NOT EXISTS (SELECT 1 FROM transparency_steps s
                            WHERE s.run_id = r.id AND s.status != ?) AS complete
         FROM transparency_runs r WHERE r.paper_id = ? ORDER BY r.id DESC",
        &[
            Value::from(StepStatus::Done.as_str()),
            Value::from(paper.as_str()),
        ],
    )?;
    rows.iter()
        .map(|r| {
            Ok(TransparencyRunSummary {
                id: r.get_i64("id")?,
                canonical_id: r.get_i64("canonical_id")?,
                model: r.get_str("model")?.to_string(),
                created_at: r.get_str("created_at")?.to_string(),
                status: if r.get_i64("complete")? != 0 {
                    RunStatus::Complete
                } else {
                    RunStatus::Incomplete
                },
                earlier_rules: r.get_i64("prompt_version")?
                    != i64::from(TRANSPARENCY_PROMPT_VERSION),
            })
        })
        .collect()
}

/// Whether a transparency run on canonical text `canonical_id` holds a
/// located quote in any stored reply: whether spans point into that text, so
/// it must not be re-derived or replaced. A reply that cannot be read counts
/// as one, so a damaged row never lets its text be replaced.
pub fn has_citations(db: &mut dyn Db, canonical_id: i64) -> Result<bool, StoreError> {
    let rows = fetch_all(
        db,
        "SELECT s.id, s.reply_json FROM transparency_steps s
         JOIN transparency_runs r ON r.id = s.run_id
         WHERE r.canonical_id = ? AND s.reply_json IS NOT NULL",
        &[Value::from(canonical_id)],
    )?;
    for r in &rows {
        match reply_from_json(r.get_str("reply_json")?) {
            Ok(reply) if !cites(&reply) => {}
            Ok(_) => return Ok(true),
            Err(e) => {
                log::warn!("transparency step {}: {e}", r.get_i64("id")?);
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether `reply` holds a located quote anywhere: a statement or a fact.
fn cites(reply: &TransparencyReply) -> bool {
    let quoted: Vec<&Quoted> = reply
        .statements
        .iter()
        .map(|s| &s.quoted)
        .chain(reply.funders.iter().map(|f| &f.quoted))
        .chain(reply.conflicts.iter().map(|c| &c.quoted))
        .chain(reply.registry_ids.iter().map(|r| &r.quoted))
        .collect();
    quoted.iter().any(|q| !q.citations.is_empty())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pico_store::tests::{cite, count, paper_with_text};
    use crate::store::open_memory_store;
    use bmlib::quality::transparency_models::{Conflict, Funder, RegistryId, StatementAssessment};
    use bmlib::quality::PicoCitation;
    use rusqlite::Connection;

    /// `statement` judged `judgement`, backed by `citations`.
    pub(crate) fn judged(
        statement: Statement,
        judgement: StatementJudgement,
        citations: Vec<PicoCitation>,
    ) -> StatementAssessment {
        StatementAssessment {
            statement,
            model_judgement: judgement,
            judgement,
            unbacked: false,
            explanation: format!("{} explained", statement.as_str()),
            data_level: None,
            quoted: Quoted {
                citations,
                ..Default::default()
            },
        }
    }

    /// A reply with each of `statements`, sent whole.
    pub(crate) fn reply(statements: Vec<StatementAssessment>) -> TransparencyReply {
        TransparencyReply {
            statements,
            ..Default::default()
        }
    }

    /// A reply judging all five statements `judgement`, sent whole.
    fn whole(judgement: StatementJudgement) -> TransparencyReply {
        reply(
            Statement::ALL
                .iter()
                .map(|s| judged(*s, judgement, vec![]))
                .collect(),
        )
    }

    /// A reply judging all five statements `not_reported`, condensed.
    fn condensed_nothing() -> TransparencyReply {
        let mut r = whole(StatementJudgement::NotReported);
        r.condensed_from_chars = Some(9000);
        r
    }

    /// A paper with a text and a run on it; returns the paper, the text's id
    /// and the run's id.
    fn new_run(c: &mut Connection) -> (PaperId, i64, i64) {
        let (p, cid) = paper_with_text(c);
        let id = create_run(c, &p, cid, "m:x").unwrap();
        (p, cid, id)
    }

    /// The one pending step of a new run.
    fn only_pending(c: &mut Connection, run_id: i64) -> PendingStep {
        let pending = pending_steps(c, run_id).unwrap();
        assert_eq!(pending.len(), 1);
        pending[0].clone()
    }

    /// A run starts with one pending assess step, at bmlib's prompt version.
    #[test]
    fn a_run_starts_with_its_question() {
        let mut c = open_memory_store().unwrap();
        let (_, cid, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        assert_eq!((step.kind(), step.statement), (StepKind::Assess, None));
        let run = run(&mut c, id).unwrap().unwrap();
        assert_eq!(run.canonical_id, cid);
        assert_eq!(run.prompt_version, i64::from(TRANSPARENCY_PROMPT_VERSION));
        assert_eq!(run.status(), RunStatus::Incomplete);
    }

    /// A text of another paper is refused, and nothing is written.
    #[test]
    fn a_text_not_the_papers_is_refused() {
        let mut c = open_memory_store().unwrap();
        let (p, cid) = paper_with_text(&mut c);
        let other = PaperId("other".into());
        assert!(matches!(
            create_run(&mut c, &other, cid, "m"),
            Err(StoreError::Corrupt(_))
        ));
        assert_eq!(count(&mut c, "transparency_runs"), 0);
        let _ = p;
    }

    /// A reply round-trips, and a run whose steps are all done is complete.
    #[test]
    fn a_saved_reply_reads_back_and_completes_the_run() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        let mut r = whole(StatementJudgement::Reported);
        r.statements[0].quoted.citations = vec![cite(&mut c, &p, cid, "Para two.")];
        r.funders = vec![Funder {
            name: "Pfizer".into(),
            industry: true,
            quoted: Quoted::default(),
        }];
        save_step(&mut c, step.id, &r).unwrap();
        let stored = run(&mut c, id).unwrap().unwrap();
        assert_eq!(stored.steps[0].reply.as_ref(), Some(&r));
        assert_eq!(stored.status(), RunStatus::Complete);
        assert_eq!(runs(&mut c, &p).unwrap()[0].status, RunStatus::Complete);
    }

    /// A reply judged over the whole paper adds no re-check.
    #[test]
    fn a_whole_reply_adds_no_rechecks() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        let mut r = condensed_nothing();
        r.condensed_from_chars = None;
        save_step(&mut c, step.id, &r).unwrap();
        assert!(pending_steps(&mut c, id).unwrap().is_empty());
    }

    /// A condensed reply adds one re-check per `not_reported` statement, in
    /// order, with the save; a re-check's own reply adds none.
    #[test]
    fn a_condensed_reply_adds_rechecks() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        let mut r = condensed_nothing();
        r.statements[1].judgement = StatementJudgement::Reported;
        save_step(&mut c, step.id, &r).unwrap();
        let pending = pending_steps(&mut c, id).unwrap();
        let asked: Vec<_> = pending.iter().map(|s| s.statement).collect();
        assert_eq!(
            asked,
            vec![
                Some(Statement::Funding),
                Some(Statement::DataAvailability),
                Some(Statement::AuthorContributions),
                Some(Statement::Registration),
            ]
        );
        assert!(pending.iter().all(|s| s.kind() == StepKind::Recheck));
        let mut again = condensed_nothing();
        again.statements.truncate(1);
        save_step(&mut c, pending[0].id, &again).unwrap();
        assert_eq!(pending_steps(&mut c, id).unwrap().len(), 3);
    }

    /// A done step cannot be saved or failed again; a missing one is not found.
    #[test]
    fn only_a_pending_step_is_written() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        save_step(&mut c, step.id, &reply(vec![])).unwrap();
        assert!(matches!(
            save_step(&mut c, step.id, &reply(vec![])),
            Err(StoreError::Corrupt(_))
        ));
        assert!(matches!(
            fail_step(&mut c, step.id, "k", "m"),
            Err(StoreError::Corrupt(_))
        ));
        assert!(matches!(
            save_step(&mut c, step.id + 100, &reply(vec![])),
            Err(StoreError::NotFound(_))
        ));
    }

    /// A failed step keeps its error after Continue makes it pending again,
    /// and loses it to nothing but its save.
    #[test]
    fn a_failed_step_is_reset_and_keeps_its_error() {
        let mut c = open_memory_store().unwrap();
        let (p, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        fail_step(&mut c, step.id, "request_failed", "down").unwrap();
        assert_eq!(runs(&mut c, &p).unwrap()[0].status, RunStatus::Incomplete);
        assert!(pending_steps(&mut c, id).unwrap().is_empty());
        assert_eq!(reset_failed(&mut c, id).unwrap(), 1);
        let stored = run(&mut c, id).unwrap().unwrap();
        assert_eq!(stored.steps[0].status, StepStatus::Pending);
        assert_eq!(
            stored.steps[0].error,
            Some(StepError {
                kind: "request_failed".into(),
                message: "down".into()
            })
        );
        save_step(&mut c, step.id, &whole(StatementJudgement::Reported)).unwrap();
        let stored = run(&mut c, id).unwrap().unwrap();
        assert_eq!(
            (stored.steps[0].status, &stored.steps[0].error),
            (StepStatus::Done, &None)
        );
    }

    /// Why run `id` cannot be read.
    fn corrupt(c: &mut Connection, id: i64) -> String {
        match run(c, id) {
            Err(StoreError::Corrupt(why)) => why,
            other => panic!("expected a corrupt run, got {other:?}"),
        }
    }

    /// Steps that do not make a run are Corrupt, never a run to show or to
    /// score (#195, #198): a done step without an answer it asked, the
    /// question asked twice, a re-check beside a question not done, a
    /// re-check first, and no steps at all (which would read as complete).
    #[test]
    fn steps_that_make_no_run_are_corrupt() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        let add = |c: &mut Connection, kind: &str, statement: Option<&str>| {
            execute(
                c,
                "INSERT INTO transparency_steps (run_id, kind, statement, status)
                 VALUES (?, ?, ?, 'pending')",
                &[
                    Value::from(id),
                    Value::from(kind),
                    statement.map_or(Value::Null, Value::from),
                ],
            )
            .unwrap();
        };
        add(&mut c, "recheck", Some("funding"));
        assert!(corrupt(&mut c, id).ends_with("it has re-checks, but its question is not done"));
        let mut partial = whole(StatementJudgement::Reported);
        partial.statements.pop();
        save_step(&mut c, step.id, &partial).unwrap();
        let last = Statement::ALL[Statement::ALL.len() - 1].as_str();
        assert!(corrupt(&mut c, id).ends_with(&format!("is done without an answer on {last}")));
        execute(
            &mut c,
            "DELETE FROM transparency_steps WHERE id > ?",
            &[Value::from(step.id)],
        )
        .unwrap();
        execute(
            &mut c,
            "UPDATE transparency_steps SET reply_json = ?",
            &[Value::from(
                whole(StatementJudgement::Reported).to_json().to_string(),
            )],
        )
        .unwrap();
        assert_eq!(
            run(&mut c, id).unwrap().unwrap().status(),
            RunStatus::Complete
        );
        add(&mut c, "assess", None);
        assert!(corrupt(&mut c, id).ends_with("asks the question again"));
        execute(
            &mut c,
            "DELETE FROM transparency_steps WHERE id = ?",
            &[Value::from(step.id)],
        )
        .unwrap();
        execute(
            &mut c,
            "UPDATE transparency_steps SET kind = 'recheck', statement = 'funding'",
            &[],
        )
        .unwrap();
        assert!(corrupt(&mut c, id).ends_with("is not the question"));
        execute(&mut c, "DELETE FROM transparency_steps", &[]).unwrap();
        assert_eq!(
            corrupt(&mut c, id),
            format!("transparency run {id}: it has no steps")
        );
    }

    /// A step row the schema allows but this code never stores is Corrupt,
    /// naming the step and what is wrong with it: an error half stored, a
    /// failure without its error, and a statement word it does not know,
    /// which stops the pending steps too, so no run goes on from it.
    #[test]
    fn a_step_row_never_stored_is_corrupt() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id).id;
        for (columns, why) in [
            ("error_kind = 'k'", "its error is half stored"),
            (
                "error_kind = NULL, error_message = 'm'",
                "its error is half stored",
            ),
            (
                "error_message = NULL, status = 'failed'",
                "it failed without an error",
            ),
            (
                "status = 'pending', kind = 'recheck', statement = 'odd'",
                "unknown statement \"odd\"",
            ),
        ] {
            let sql = format!("UPDATE transparency_steps SET {columns}");
            execute(&mut c, &sql, &[]).unwrap();
            assert_eq!(
                corrupt(&mut c, id),
                format!("transparency step {step}: {why}"),
                "{columns}"
            );
        }
        assert!(matches!(
            pending_steps(&mut c, id),
            Err(StoreError::Corrupt(why)) if why.ends_with("unknown statement \"odd\"")
        ));
    }

    /// Deleting a paper takes its transparency runs and their steps with it.
    #[test]
    fn deleting_a_paper_deletes_its_runs() {
        let mut c = open_memory_store().unwrap();
        let (p, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        save_step(&mut c, step.id, &condensed_nothing()).unwrap();
        assert_eq!(count(&mut c, "transparency_steps"), 6);
        execute(
            &mut c,
            "DELETE FROM papers WHERE id = ?",
            &[Value::from(p.as_str())],
        )
        .unwrap();
        for table in ["transparency_runs", "transparency_steps"] {
            assert_eq!(count(&mut c, table), 0, "{table}");
        }
    }

    /// A done re-check must answer the statement it asked: one that judges
    /// only another is Corrupt, or the view would show the question's
    /// condensed answer in its place (#198). Its own statement is enough.
    #[test]
    fn a_recheck_without_its_own_statement_is_corrupt() {
        let mut c = open_memory_store().unwrap();
        let (_, _, id) = new_run(&mut c);
        let step = only_pending(&mut c, id);
        save_step(&mut c, step.id, &condensed_nothing()).unwrap();
        let pending = pending_steps(&mut c, id).unwrap();
        let (first, second) = (&pending[0], &pending[1]);
        let own = judged(
            first.statement.unwrap(),
            StatementJudgement::Reported,
            vec![],
        );
        save_step(&mut c, first.id, &reply(vec![own.clone()])).unwrap();
        assert!(run(&mut c, id).is_ok(), "its own statement is all it asked");
        save_step(&mut c, second.id, &reply(vec![own])).unwrap();
        let asked = second.statement.unwrap().as_str();
        assert!(corrupt(&mut c, id).ends_with(&format!(
            "step {} is done without an answer on {asked}",
            second.id
        )));
    }

    /// A reply bmlib cannot read is Corrupt, never an empty step.
    #[test]
    fn an_unreadable_reply_is_corrupt() {
        let mut c = open_memory_store().unwrap();
        let (_, cid, id) = new_run(&mut c);
        execute(
            &mut c,
            "UPDATE transparency_steps SET status = 'done', reply_json = '{\"statements\": 1}'",
            &[],
        )
        .unwrap();
        assert!(matches!(run(&mut c, id), Err(StoreError::Corrupt(_))));
        assert!(has_citations(&mut c, cid).unwrap());
    }

    /// Only a stored located quote makes the text a dependent, a fact's included.
    #[test]
    fn has_citations_needs_a_located_quote() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, id) = new_run(&mut c);
        assert!(!has_citations(&mut c, cid).unwrap());
        let step = only_pending(&mut c, id);
        let mut r = reply(vec![judged(
            Statement::Funding,
            StatementJudgement::NotReported,
            vec![],
        )]);
        save_step(&mut c, step.id, &r).unwrap();
        assert!(!has_citations(&mut c, cid).unwrap());
        let second = create_run(&mut c, &p, cid, "m").unwrap();
        let step = only_pending(&mut c, second);
        r.funders = vec![Funder {
            name: "NIH".into(),
            industry: false,
            quoted: Quoted {
                citations: vec![cite(&mut c, &p, cid, "Para two.")],
                ..Default::default()
            },
        }];
        save_step(&mut c, step.id, &r).unwrap();
        assert!(has_citations(&mut c, cid).unwrap());
    }

    /// A quote counts wherever the reply holds it (a statement, a conflict,
    /// a registry ID), and only for the text its run is on: each of these
    /// keeps that text from being derived again.
    #[test]
    fn has_citations_wherever_the_quote_sits() {
        let quoted = |c: &mut Connection, p: &PaperId, cid: i64| Quoted {
            citations: vec![cite(c, p, cid, "Para two.")],
            ..Default::default()
        };
        let places: [fn(&mut TransparencyReply, Quoted); 3] = [
            |r, quoted| r.statements[0].quoted = quoted,
            |r, quoted| {
                r.conflicts = vec![Conflict {
                    author: None,
                    declared: "x".into(),
                    quoted,
                }]
            },
            |r, quoted| {
                r.registry_ids = vec![RegistryId {
                    id: "NCT01234567".into(),
                    quoted,
                }]
            },
        ];
        for place in places {
            let mut c = open_memory_store().unwrap();
            let (p, cid, id) = new_run(&mut c);
            let mut r = whole(StatementJudgement::Reported);
            let quoted = quoted(&mut c, &p, cid);
            place(&mut r, quoted);
            let step = only_pending(&mut c, id);
            save_step(&mut c, step.id, &r).unwrap();
            assert!(has_citations(&mut c, cid).unwrap());
            assert!(!has_citations(&mut c, cid + 1).unwrap(), "another text");
        }
    }

    /// Continue makes only its own run's failed steps pending again.
    #[test]
    fn reset_failed_touches_only_its_run() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, first) = new_run(&mut c);
        let second = create_run(&mut c, &p, cid, "m:y").unwrap();
        for id in [first, second] {
            let step = only_pending(&mut c, id);
            fail_step(&mut c, step.id, "request_failed", "down").unwrap();
        }
        assert_eq!(reset_failed(&mut c, first).unwrap(), 1);
        assert_eq!(pending_steps(&mut c, first).unwrap().len(), 1);
        assert!(pending_steps(&mut c, second).unwrap().is_empty());
        let other = run(&mut c, second).unwrap().unwrap();
        assert_eq!(other.steps[0].status, StepStatus::Failed);
    }

    /// The run list is newest first; the latest run is the newest on the text.
    #[test]
    fn runs_are_listed_newest_first() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, first) = new_run(&mut c);
        let second = create_run(&mut c, &p, cid, "m:y").unwrap();
        let ids: Vec<_> = runs(&mut c, &p).unwrap().iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![second, first]);
        assert_eq!(latest_run(&mut c, &p, cid).unwrap(), Some(second));
        assert_eq!(run(&mut c, first + 100).unwrap(), None);
    }

    /// A database at version 21 gains the transparency tables and keeps its
    /// data: a paper and text stored before the migration take a run after
    /// it. The schema refuses a step whose kind and statement disagree, and a
    /// done step without its reply.
    #[test]
    fn migration_22_on_a_v21_database() {
        use crate::schema::migrations;
        use bmlib::db::{open_memory, run_migrations};
        let mut c = open_memory().unwrap();
        run_migrations(&mut c, migrations().into_iter().take(21).collect()).unwrap();
        assert!(execute(&mut c, "SELECT 1 FROM transparency_runs", &[]).is_err());
        let (p, cid) = paper_with_text(&mut c);
        run_migrations(&mut c, migrations()).unwrap();
        let id = create_run(&mut c, &p, cid, "m:x").unwrap();
        let step = only_pending(&mut c, id);
        save_step(&mut c, step.id, &condensed_nothing()).unwrap();
        let got = run(&mut c, id).unwrap().unwrap();
        assert_eq!((got.canonical_id, got.steps.len()), (cid, 6));
        for refused in [
            "INSERT INTO transparency_steps (run_id, kind, statement, status)
             VALUES (?, 'assess', 'funding', 'pending')",
            "INSERT INTO transparency_steps (run_id, kind, statement, status)
             VALUES (?, 'recheck', NULL, 'pending')",
            "INSERT INTO transparency_steps (run_id, kind, statement, status)
             VALUES (?, 'assess', NULL, 'done')",
        ] {
            assert!(
                execute(&mut c, refused, &[Value::from(id)]).is_err(),
                "{refused}"
            );
        }
    }

    /// The vocabularies round-trip through their stored words.
    #[test]
    fn vocabularies_round_trip() {
        for k in StepKind::ALL {
            assert_eq!(StepKind::parse(k.as_str()), Some(*k));
        }
        for s in StepStatus::ALL {
            assert_eq!(StepStatus::parse(s.as_str()), Some(*s));
        }
        for s in RunStatus::ALL {
            assert_eq!(RunStatus::parse(s.as_str()), Some(*s));
        }
    }
}
