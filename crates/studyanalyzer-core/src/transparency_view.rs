//! The Transparency tab's views (design 2026-12-09, §5): stored runs as the
//! serialisable shapes the frontend shows, spans in UTF-16 units.
//!
//! Which answer is shown is decided here, from the stored steps: a
//! statement takes its newest done re-check's answer, else the question's,
//! and its facts come from the same reply (funders with `funding`,
//! conflicts with `conflicts_of_interest`, registry IDs with
//! `registration`). Every run view holds all five statements in
//! [`Statement::ALL`] order; one not yet answered has `judgement: None`.

use bmlib::db::{Db, DbError};
use bmlib::fulltext::canonical::{CanonicalText, TextSpan};
use bmlib::quality::registry_ids::registry_ids_found;
use bmlib::quality::transparency_agent::TRANSPARENCY_PROMPT_VERSION;
use bmlib::quality::transparency_models::{Quoted, Statement, TransparencyReply};
use serde::Serialize;

use crate::config::REFERENCE_HEADINGS;
use crate::evidence_view::QuotesView;
use crate::prisma_view::{FailedPartView, PrismaCitationView};
use crate::store::{latest_canonical_id, PaperId, StoreError};
use crate::transparency::step_label;
use crate::transparency_store::{
    latest_run, run as stored_run, runs, RunStatus, StepKind, StepStatus, StoredStep,
    StoredTransparencyRun, TransparencyRunSummary,
};
use crate::view::{span_to_utf16, utf16_offsets, ContradictedQuoteView, Utf16Span};

/// One statement as the tab shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatementView {
    /// bmlib's word for it (`funding`, `conflicts_of_interest`, …).
    pub statement: String,
    /// The judgement shown, or `None` while no step has answered it.
    pub judgement: Option<String>,
    /// What the model said, set whenever `judgement` is; it differs only for
    /// an `unbacked` claim.
    pub model_judgement: Option<String>,
    /// True when the model's claim was shown as `not_reported` for want of a
    /// located quote.
    pub unbacked: bool,
    /// The model's explanation.
    pub explanation: Option<String>,
    /// How open the data are (`open`, `on_request`, `restricted`,
    /// `not_available`), on `data_availability` only, when the model said.
    pub data_level: Option<String>,
    /// Whether the shown answer was judged from a condensed paper.
    pub condensed: bool,
    /// Whether a re-check replaced the question's answer.
    pub rechecked: bool,
    /// The question's judgement when a re-check replaced it.
    pub first_judgement: Option<String>,
    /// Whether a re-check of it was added and is not done (pending or
    /// failed): the answer shown is then the condensed question's, not final.
    pub recheck_owed: bool,
    /// The quotes backing it.
    pub quotes: QuotesView,
}

/// A funder the paper names.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FunderView {
    /// The funder, as the model named it.
    pub name: String,
    /// Whether bmlib's name rule marks it commercial.
    pub industry: bool,
    /// Whether no quote naming it was located; it then counts as no tie.
    pub unbacked: bool,
    /// The quotes backing it.
    pub quotes: QuotesView,
}

/// A conflict of interest the paper declares.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConflictView {
    /// The author it concerns, when the paper says.
    pub author: Option<String>,
    /// What is declared, as the model gave it.
    pub declared: String,
    /// Whether no quote declaring it was located; it then counts as no tie.
    pub unbacked: bool,
    /// The quotes backing it.
    pub quotes: QuotesView,
}

/// A registry ID the model named and bmlib's patterns accept.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegistryIdView {
    /// The ID as the model gave it.
    pub id: String,
    /// Whether no quote giving it was located.
    pub unbacked: bool,
    /// Whether a located quote prints this ID (bmlib's
    /// `RegistryId::id_in_quotes`): false with `unbacked`, and for an ID the
    /// model got wrong beside a real quote. Derived when the run is read.
    pub id_in_quotes: bool,
    /// The quotes backing it.
    pub quotes: QuotesView,
}

/// A registry ID bmlib's patterns found in the text that the model did not
/// name, outside the reference list. Shown apart; never judged on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FoundIdView {
    /// The ID as written in the paper.
    pub id: String,
    /// Where it sits (UTF-16 units).
    pub span: Utf16Span,
}

/// One transparency run as the tab shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TransparencyRunView {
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
    /// Whether it was made with an earlier prompt: shown as made, never
    /// continued.
    pub earlier_rules: bool,
    /// The paper's length when the question's reply was judged from a digest.
    pub condensed_from_chars: Option<usize>,
    /// All five statements, in [`Statement::ALL`] order.
    pub statements: Vec<StatementView>,
    /// The funders, from the reply `funding` is shown from.
    pub funders: Vec<FunderView>,
    /// The conflicts, from the reply `conflicts_of_interest` is shown from.
    pub conflicts: Vec<ConflictView>,
    /// The registry IDs, from the reply `registration` is shown from.
    pub registry_ids: Vec<RegistryIdView>,
    /// IDs the model named that no registry pattern accepts, as given.
    pub refused_ids: Vec<String>,
    /// IDs found in the text the model did not name; empty until
    /// `registration` is answered.
    pub found_ids: Vec<FoundIdView>,
    /// The industry ties the run found: each backed commercial funder's name
    /// and each backed declared conflict. Empty while funding and conflicts
    /// are unanswered, and when every tie the model named is unbacked; it
    /// means none declared only once neither statement has `recheck_owed`.
    pub industry_ties: Vec<String>,
    /// Steps that failed (and have not succeeded since), for the tab to name.
    pub failed_steps: Vec<FailedPartView>,
}

/// What the Transparency tab opens with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TransparencyView {
    /// The paper's latest canonical text, the one a run goes to.
    pub canonical_id: i64,
    /// The newest run on that text, if there is one that can be read.
    pub current: Option<TransparencyRunView>,
    /// Why the newest run on that text cannot be read (a damaged row,
    /// steps that make no run, or a reply this bmlib cannot read), when it
    /// cannot: the tab says so and still offers a new run.
    pub current_error: Option<String>,
    /// Every other run, newest first.
    pub earlier: Vec<TransparencyRunSummary>,
}

/// The reply `statement` is shown from, and whether a re-check gave it: the
/// newest done re-check of it that answered it, else the done question's.
fn source(steps: &[StoredStep], statement: Statement) -> Option<(&TransparencyReply, bool)> {
    let answers = |s: &&StoredStep| {
        s.reply
            .as_ref()
            .is_some_and(|r| r.statements.iter().any(|a| a.statement == statement))
    };
    let recheck = steps
        .iter()
        .rev()
        .filter(|s| s.kind() == StepKind::Recheck && s.statement == Some(statement))
        .find(answers);
    match recheck {
        Some(s) => s.reply.as_ref().map(|r| (r, true)),
        None => steps
            .iter()
            .filter(|s| s.kind() == StepKind::Assess)
            .find(answers)
            .and_then(|s| s.reply.as_ref())
            .map(|r| (r, false)),
    }
}

/// The question's reply, if it is stored.
fn question(steps: &[StoredStep]) -> Option<&TransparencyReply> {
    steps
        .iter()
        .find(|s| s.kind() == StepKind::Assess)
        .and_then(|s| s.reply.as_ref())
}

/// The run's text and its UTF-16 offsets, to show stored spans.
struct RunText<'t> {
    /// The canonical text the spans point into.
    text: &'t CanonicalText,
    /// [`utf16_offsets`] of it.
    offsets: Vec<usize>,
    /// The run, to name in an error.
    run_id: i64,
}

impl RunText<'_> {
    /// A code-point span as shown, or [`StoreError::Corrupt`] when it lies
    /// outside the text.
    fn span(&self, start: usize, end: usize) -> Result<(Utf16Span, &str), StoreError> {
        let span = TextSpan { start, end };
        let wording = self.text.span_text(span).ok_or_else(|| {
            StoreError::Corrupt(format!(
                "transparency run {}: span {span} is outside the text",
                self.run_id
            ))
        })?;
        Ok((span_to_utf16(&self.offsets, span), wording))
    }

    /// `q` as shown; each citation's wording is the paper's at its span.
    fn quotes(&self, q: &Quoted) -> Result<QuotesView, StoreError> {
        let citations = q
            .citations
            .iter()
            .map(|c| {
                let (span, wording) = self.span(c.start, c.end)?;
                Ok(PrismaCitationView {
                    span,
                    text: wording.to_string(),
                    similarity: c.similarity,
                    exact: c.exact,
                })
            })
            .collect::<Result<_, StoreError>>()?;
        Ok(QuotesView {
            citations,
            quotes_not_found: q.quotes_not_found.clone(),
            quotes_contradicted: q
                .quotes_contradicted
                .iter()
                .map(|c| ContradictedQuoteView {
                    quote: c.quote.clone(),
                    contradiction: c.contradiction.as_str().to_string(),
                })
                .collect(),
            quotes_dropped: q.quotes_dropped,
        })
    }
}

/// `statement` as shown from `steps`.
fn statement_view(
    t: &RunText,
    steps: &[StoredStep],
    statement: Statement,
) -> Result<StatementView, StoreError> {
    let empty = StatementView {
        statement: statement.as_str().to_string(),
        judgement: None,
        model_judgement: None,
        unbacked: false,
        explanation: None,
        data_level: None,
        condensed: false,
        rechecked: false,
        first_judgement: None,
        recheck_owed: steps.iter().any(|s| {
            s.kind() == StepKind::Recheck
                && s.statement == Some(statement)
                && s.status != StepStatus::Done
        }),
        quotes: t.quotes(&Quoted::default())?,
    };
    let Some((reply, rechecked)) = source(steps, statement) else {
        return Ok(empty);
    };
    let Some(a) = reply.statements.iter().find(|a| a.statement == statement) else {
        return Ok(empty);
    };
    let first = rechecked
        .then(|| question(steps))
        .flatten()
        .and_then(|q| q.statements.iter().find(|a| a.statement == statement))
        .map(|a| a.judgement.as_str().to_string());
    Ok(StatementView {
        judgement: Some(a.judgement.as_str().to_string()),
        model_judgement: Some(a.model_judgement.as_str().to_string()),
        unbacked: a.unbacked,
        explanation: Some(a.explanation.clone()),
        data_level: a.data_level.map(|d| d.as_str().to_string()),
        condensed: reply.condensed_from_chars.is_some(),
        rechecked,
        first_judgement: first,
        quotes: t.quotes(&a.quoted)?,
        ..empty
    })
}

/// The code-point spans of the paper's reference lists: each section whose
/// heading, trimmed, lower-cased and stripped of a leading number, is one of
/// [`REFERENCE_HEADINGS`], from its heading to the next section of the same
/// or a higher level (or the text's end).
pub fn reference_spans(text: &CanonicalText) -> Vec<(usize, usize)> {
    let start_of = |i: usize| {
        let s = &text.sections[i];
        s.heading_span
            .map(|h| h.start)
            .or_else(|| s.blocks.first().map(|b| b.span.start))
    };
    let mut spans = Vec::new();
    for (i, section) in text.sections.iter().enumerate() {
        let Some(heading) = section.heading_span.and_then(|h| text.span_text(h)) else {
            continue;
        };
        let name = heading
            .trim()
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c.is_whitespace())
            .to_lowercase();
        if !REFERENCE_HEADINGS.contains(&name.as_str()) {
            continue;
        }
        let Some(start) = start_of(i) else { continue };
        let end = text.sections[i + 1..]
            .iter()
            .enumerate()
            .filter(|(_, s)| s.level <= section.level)
            .find_map(|(k, _)| start_of(i + 1 + k))
            .unwrap_or_else(|| text.text.chars().count());
        spans.push((start, end));
    }
    spans
}

/// Run `run` as shown.
fn run_view(run: &StoredTransparencyRun) -> Result<TransparencyRunView, StoreError> {
    let t = RunText {
        text: &run.text,
        offsets: utf16_offsets(&run.text.text),
        run_id: run.id,
    };
    let statements = Statement::ALL
        .iter()
        .map(|s| statement_view(&t, &run.steps, *s))
        .collect::<Result<Vec<_>, _>>()?;
    let from = |s: Statement| source(&run.steps, s).map(|(r, _)| r);
    let funders = from(Statement::Funding)
        .map(|r| {
            r.funders
                .iter()
                .map(|f| {
                    Ok(FunderView {
                        name: f.name.clone(),
                        industry: f.industry,
                        unbacked: f.quoted.unbacked(),
                        quotes: t.quotes(&f.quoted)?,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .transpose()?
        .unwrap_or_default();
    let conflicts = from(Statement::ConflictsOfInterest)
        .map(|r| {
            r.conflicts
                .iter()
                .map(|c| {
                    Ok(ConflictView {
                        author: c.author.clone(),
                        declared: c.declared.clone(),
                        unbacked: c.quoted.unbacked(),
                        quotes: t.quotes(&c.quoted)?,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .transpose()?
        .unwrap_or_default();
    let registration = from(Statement::Registration);
    let registry_ids = registration
        .map(|r| {
            r.registry_ids
                .iter()
                .map(|id| {
                    Ok(RegistryIdView {
                        id: id.id.clone(),
                        unbacked: id.quoted.unbacked(),
                        id_in_quotes: id.id_in_quotes(),
                        quotes: t.quotes(&id.quoted)?,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .transpose()?
        .unwrap_or_default();
    let found_ids = match registration {
        Some(r) => {
            let named: Vec<String> = r.registry_ids.iter().map(|i| i.id.clone()).collect();
            registry_ids_found(&run.text.text, &named, &reference_spans(&run.text))
                .into_iter()
                .map(|m| {
                    Ok(FoundIdView {
                        id: m.id,
                        span: t.span(m.start, m.end)?.0,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()?
        }
        None => vec![],
    };
    let industry_ties = industry_ties(&funders, &conflicts);
    let failed_steps = run
        .steps
        .iter()
        .filter(|s| matches!(s.status, StepStatus::Failed | StepStatus::Pending))
        .filter_map(|s| {
            s.error.as_ref().map(|e| FailedPartView {
                label: step_label(s.statement),
                error_kind: e.kind.clone(),
                error_message: e.message.clone(),
            })
        })
        .collect();
    Ok(TransparencyRunView {
        id: run.id,
        canonical_id: run.canonical_id,
        model: run.model.clone(),
        created_at: run.created_at.clone(),
        status: run.status(),
        earlier_rules: run.prompt_version != i64::from(TRANSPARENCY_PROMPT_VERSION),
        condensed_from_chars: question(&run.steps).and_then(|q| q.condensed_from_chars),
        refused_ids: registration
            .map(|r| r.refused_ids.clone())
            .unwrap_or_default(),
        statements,
        funders,
        conflicts,
        registry_ids,
        found_ids,
        industry_ties,
        failed_steps,
    })
}

/// The industry ties: each backed commercial funder's name, then each
/// backed conflict as `author: declared` (or the declaration alone). An
/// unbacked fact is never a tie (design §4.3).
pub fn industry_ties(funders: &[FunderView], conflicts: &[ConflictView]) -> Vec<String> {
    let funders = funders
        .iter()
        .filter(|f| f.industry && !f.unbacked)
        .map(|f| f.name.clone());
    let conflicts = conflicts
        .iter()
        .filter(|c| !c.unbacked)
        .map(|c| match &c.author {
            Some(a) => format!("{a}: {}", c.declared),
            None => c.declared.clone(),
        });
    funders.chain(conflicts).collect()
}

/// Stored run `run_id` as shown; no such run is [`StoreError::NotFound`].
pub fn transparency_run_view(
    db: &mut dyn Db,
    run_id: i64,
) -> Result<TransparencyRunView, StoreError> {
    let run = stored_run(db, run_id)?
        .ok_or_else(|| StoreError::NotFound(format!("transparency run {run_id}")))?;
    run_view(&run)
}

/// What the tab opens with: the newest run on the paper's latest text and the
/// others. A paper with no text is [`StoreError::NotFound`]. A newest run
/// that cannot be read ([`StoreError::Corrupt`], or a column of the wrong
/// type) is logged and held apart in `current_error`, as the evidence tab
/// does, so one damaged row never leaves the tab without a way to run again.
pub fn transparency_view(db: &mut dyn Db, paper: &PaperId) -> Result<TransparencyView, StoreError> {
    let canonical_id = latest_canonical_id(db, paper)?
        .ok_or_else(|| StoreError::NotFound(format!("full text of paper {}", paper.as_str())))?;
    let current_id = latest_run(db, paper, canonical_id)?;
    let held_apart = |why: String| {
        log::error!(
            "paper {}: its newest transparency run cannot be read: {why}",
            paper.as_str()
        );
        (None, Some(why))
    };
    let (current, current_error) = match current_id
        .map(|id| transparency_run_view(db, id))
        .transpose()
    {
        Ok(current) => (current, None),
        Err(StoreError::Corrupt(why)) => held_apart(why),
        // SQLite does not enforce column types, so this is damage too. A
        // failing database still fails the view.
        Err(StoreError::Db(e @ DbError::Column(_))) => held_apart(e.to_string()),
        Err(e) => return Err(e),
    };
    let earlier = runs(db, paper)?
        .into_iter()
        .filter(|r| Some(r.id) != current_id)
        .collect();
    Ok(TransparencyView {
        canonical_id,
        current,
        current_error,
        earlier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transparency::tests::{add_text, store_with};
    use crate::transparency_store::tests::{judged, reply};
    use crate::transparency_store::{create_run, fail_step, pending_steps, save_step};
    use bmlib::fulltext::canonical::canonical_from_markdown;
    use bmlib::quality::transparency_models::StatementJudgement;
    use bmlib::quality::transparency_models::{Conflict, Funder, RegistryId};
    use bmlib::quality::PicoCitation;
    use rusqlite::Connection;

    /// A trial with an astral character, its funding, its registration and a
    /// reference list citing another trial.
    const PAPER: &str = "# Trial 😀\n\n## Methods\n\nRegistered as NCT01234567. See also ISRCTN12345678.\n\n## Funding\n\nFunded by Pfizer.\n\n## 7. References\n\n1. Smith. NCT07654321.\n";

    /// A citation of `quote` in the latest text of `c`'s paper, in code points.
    fn cite(c: &mut Connection, p: &PaperId, quote: &str) -> PicoCitation {
        let cid = latest_canonical_id(c, p).unwrap().unwrap();
        let text = crate::store::canonical_by_id(c, p, cid)
            .unwrap()
            .unwrap()
            .text;
        let byte = text.text.find(quote).unwrap();
        let start = text.text[..byte].chars().count();
        PicoCitation {
            start,
            end: start + quote.chars().count(),
            text: quote.into(),
            similarity: 1.0,
            exact: true,
        }
    }

    /// `citations` as a located quote.
    fn quoted(citations: Vec<PicoCitation>) -> Quoted {
        Quoted {
            citations,
            ..Default::default()
        }
    }

    /// A run on `PAPER` whose question judged `funding` from a condensed
    /// paper as not reported and the rest reported, with an unbacked
    /// industry funder and a backed conflict; returns the store, paper and run.
    fn condensed_run() -> (Connection, PaperId, i64) {
        let (mut c, p, cid) = store_with(PAPER);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let reg = cite(&mut c, &p, "Registered as NCT01234567.");
        let mut r = reply(
            Statement::ALL
                .iter()
                .map(|s| match s {
                    Statement::Funding => judged(*s, StatementJudgement::NotReported, vec![]),
                    _ => judged(*s, StatementJudgement::Reported, vec![reg.clone()]),
                })
                .collect(),
        );
        r.condensed_from_chars = Some(9000);
        r.funders = vec![Funder {
            name: "Acme Pharma".into(),
            industry: true,
            quoted: Quoted::default(),
        }];
        r.conflicts = vec![Conflict {
            author: Some("A. Smith".into()),
            declared: "fees from Acme".into(),
            quoted: quoted(vec![reg.clone()]),
        }];
        r.registry_ids = vec![RegistryId {
            id: "NCT01234567".into(),
            quoted: quoted(vec![reg]),
        }];
        save_step(&mut c, step, &r).unwrap();
        (c, p, id)
    }

    /// Before its re-check, funding is shown from the question, unbacked
    /// funder and all; the run is incomplete.
    #[test]
    fn an_unbacked_industry_funder_is_no_tie() {
        let (mut c, _, id) = condensed_run();
        let v = transparency_run_view(&mut c, id).unwrap();
        assert_eq!(v.status, RunStatus::Incomplete);
        assert_eq!(v.condensed_from_chars, Some(9000));
        assert_eq!(v.statements[0].judgement.as_deref(), Some("not_reported"));
        assert!(v.statements[0].condensed);
        // Only funding was not reported, so only its re-check is owed.
        let owed: Vec<_> = v.statements.iter().map(|s| s.recheck_owed).collect();
        assert_eq!(owed, vec![true, false, false, false, false]);
        assert!(v.funders[0].unbacked && v.funders[0].industry);
        assert_eq!(
            v.industry_ties,
            vec!["A. Smith: fees from Acme".to_string()]
        );
    }

    /// A re-check that finds the statement is the shown answer, its first
    /// judgement kept; the funders follow the re-check's reply.
    #[test]
    fn a_recheck_replaces_the_shown_answer_and_its_facts() {
        let (mut c, p, id) = condensed_run();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let funded = cite(&mut c, &p, "Funded by Pfizer.");
        let mut r = reply(vec![judged(
            Statement::Funding,
            StatementJudgement::Reported,
            vec![funded.clone()],
        )]);
        r.condensed_from_chars = Some(9000);
        r.funders = vec![Funder {
            name: "Pfizer".into(),
            industry: true,
            quoted: quoted(vec![funded]),
        }];
        save_step(&mut c, step, &r).unwrap();
        let v = transparency_run_view(&mut c, id).unwrap();
        assert_eq!(v.status, RunStatus::Complete);
        let funding = &v.statements[0];
        assert_eq!(funding.judgement.as_deref(), Some("reported"));
        assert!(funding.rechecked && !funding.recheck_owed);
        assert_eq!(funding.first_judgement.as_deref(), Some("not_reported"));
        assert_eq!(funding.quotes.citations[0].text, "Funded by Pfizer.");
        assert_eq!(v.funders.len(), 1);
        assert_eq!(v.funders[0].name, "Pfizer");
        assert_eq!(v.industry_ties[0], "Pfizer");
        assert!(!v.statements[1].rechecked);
    }

    /// A re-check that again finds nothing is still the shown answer: the
    /// statement reads as re-checked, with its first judgement, nothing is
    /// owed, and the facts follow the re-check, so the question's unbacked
    /// funder is gone.
    #[test]
    fn a_recheck_that_finds_nothing_is_still_shown() {
        let (mut c, _, id) = condensed_run();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let mut r = reply(vec![judged(
            Statement::Funding,
            StatementJudgement::NotReported,
            vec![],
        )]);
        r.condensed_from_chars = Some(9000);
        save_step(&mut c, step, &r).unwrap();
        let v = transparency_run_view(&mut c, id).unwrap();
        assert_eq!(v.status, RunStatus::Complete);
        let funding = &v.statements[0];
        assert_eq!(funding.judgement.as_deref(), Some("not_reported"));
        assert_eq!(funding.first_judgement.as_deref(), Some("not_reported"));
        assert!(funding.rechecked && !funding.recheck_owed);
        assert!(v.funders.is_empty());
    }

    /// Once registration was re-checked, the IDs found in the text leave out
    /// those the re-check named, not the question's.
    #[test]
    fn found_ids_follow_the_recheck_of_registration() {
        let (mut c, p, cid) = store_with(PAPER);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let mut nothing = reply(
            Statement::ALL
                .iter()
                .map(|s| judged(*s, StatementJudgement::NotReported, vec![]))
                .collect(),
        );
        nothing.condensed_from_chars = Some(9000);
        save_step(&mut c, step, &nothing).unwrap();
        let found = |c: &mut Connection| -> Vec<String> {
            let v = transparency_run_view(c, id).unwrap();
            v.found_ids.into_iter().map(|f| f.id).collect()
        };
        assert_eq!(found(&mut c), vec!["NCT01234567", "ISRCTN12345678"]);
        let recheck = pending_steps(&mut c, id)
            .unwrap()
            .into_iter()
            .find(|s| s.statement == Some(Statement::Registration))
            .unwrap();
        let also = cite(&mut c, &p, "See also ISRCTN12345678.");
        let mut r = reply(vec![judged(
            Statement::Registration,
            StatementJudgement::Reported,
            vec![also.clone()],
        )]);
        r.registry_ids = vec![RegistryId {
            id: "ISRCTN12345678".into(),
            quoted: quoted(vec![also]),
        }];
        save_step(&mut c, recheck.id, &r).unwrap();
        assert_eq!(found(&mut c), vec!["NCT01234567"]);
        let v = transparency_run_view(&mut c, id).unwrap();
        assert_eq!(v.registry_ids[0].id, "ISRCTN12345678");
    }

    /// A stored span that lies outside the run's text is Corrupt, naming the
    /// run and the span; as the newest run it is held apart, not shown.
    #[test]
    fn a_span_outside_the_text_is_corrupt() {
        let (mut c, p, cid) = store_with(PAPER);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let mut beyond = cite(&mut c, &p, "Funded by Pfizer.");
        beyond.start += 10_000;
        beyond.end += 10_000;
        let r = reply(
            Statement::ALL
                .iter()
                .map(|s| judged(*s, StatementJudgement::Reported, vec![beyond.clone()]))
                .collect(),
        );
        save_step(&mut c, step, &r).unwrap();
        let why = match transparency_run_view(&mut c, id) {
            Err(StoreError::Corrupt(why)) => why,
            other => panic!("expected a corrupt run, got {other:?}"),
        };
        assert!(
            why.starts_with(&format!("transparency run {id}: span "))
                && why.ends_with(" is outside the text"),
            "{why}"
        );
        let v = transparency_view(&mut c, &p).unwrap();
        assert_eq!((v.current, v.current_error), (None, Some(why)));
    }

    /// IDs found in the text leave out the model's and the reference list's;
    /// spans are UTF-16, past the astral title.
    #[test]
    fn found_ids_skip_named_and_references() {
        let (mut c, _, id) = condensed_run();
        let v = transparency_run_view(&mut c, id).unwrap();
        let found: Vec<_> = v.found_ids.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(found, vec!["ISRCTN12345678"]);
        let cited = &v.registry_ids[0].quotes.citations[0];
        assert_eq!(cited.text, "Registered as NCT01234567.");
        // The title's 😀 is two UTF-16 units: the span sits one past its code points.
        let text = canonical_from_markdown(PAPER).text;
        let byte = text.find("Registered").unwrap();
        assert_eq!(cited.span.start, text[..byte].encode_utf16().count());
        let byte = text.find("ISRCTN12345678").unwrap();
        let start = text[..byte].encode_utf16().count();
        assert_eq!(
            (v.found_ids[0].span.start, v.found_ids[0].span.end),
            (start, start + "ISRCTN12345678".len())
        );
    }

    /// An ID is `id_in_quotes` only when a located quote prints it: not one
    /// the model got wrong beside a real quote, nor one whose quote was lost
    /// (bmlib #876).
    #[test]
    fn an_id_its_quote_does_not_print_is_told_apart() {
        let (mut c, p, cid) = store_with(PAPER);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        let reg = cite(&mut c, &p, "Registered as NCT01234567.");
        let mut r = reply(
            Statement::ALL
                .iter()
                .map(|s| judged(*s, StatementJudgement::Reported, vec![reg.clone()]))
                .collect(),
        );
        let named = |id: &str, quoted| RegistryId {
            id: id.into(),
            quoted,
        };
        let lost = Quoted {
            quotes_not_found: vec!["q".into()],
            ..Default::default()
        };
        r.registry_ids = vec![
            named("NCT01234567", quoted(vec![reg.clone()])),
            named("NCT01234999", quoted(vec![reg])),
            named("ISRCTN12345678", lost),
        ];
        save_step(&mut c, step, &r).unwrap();
        let v = transparency_run_view(&mut c, id).unwrap();
        let flags: Vec<_> = v
            .registry_ids
            .iter()
            .map(|r| (r.unbacked, r.id_in_quotes))
            .collect();
        assert_eq!(flags, vec![(false, true), (false, false), (true, false)]);
    }

    /// A re-check that fails is named, its statement still shown from the
    /// question and still owed its re-check.
    #[test]
    fn a_failed_recheck_is_named_and_owed() {
        let (mut c, _, id) = condensed_run();
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        fail_step(&mut c, step, "request_failed", "down").unwrap();
        let v = transparency_run_view(&mut c, id).unwrap();
        let funding = &v.statements[0];
        assert_eq!(funding.judgement.as_deref(), Some("not_reported"));
        assert!(funding.recheck_owed && !funding.rechecked);
        assert_eq!(v.failed_steps.len(), 1);
        assert_eq!(v.failed_steps[0].label, "Re-check: Funding");
    }

    /// Only a backed commercial funder and a backed conflict are ties; a
    /// conflict without an author is its declaration alone.
    #[test]
    fn industry_ties_need_backing() {
        let quotes = |backed: bool| QuotesView {
            citations: vec![],
            quotes_not_found: if backed { vec![] } else { vec!["q".into()] },
            quotes_contradicted: vec![],
            quotes_dropped: 0,
        };
        let funder = |name: &str, industry: bool, backed: bool| FunderView {
            name: name.into(),
            industry,
            unbacked: !backed,
            quotes: quotes(backed),
        };
        let conflict = |author: Option<&str>, backed: bool| ConflictView {
            author: author.map(str::to_string),
            declared: "fees".into(),
            unbacked: !backed,
            quotes: quotes(backed),
        };
        let ties = industry_ties(
            &[
                funder("Pfizer", true, true),
                funder("Acme Pharma", true, false),
                funder("NIH", false, true),
                funder("A charity", false, false),
            ],
            &[
                conflict(Some("A. Smith"), true),
                conflict(None, true),
                conflict(Some("B. Jones"), false),
            ],
        );
        assert_eq!(ties, vec!["Pfizer", "A. Smith: fees", "fees"]);
    }

    /// A newest run whose stored reply cannot be read is held apart with its
    /// reason: the view still loads, lists the other runs, and a new run
    /// becomes current.
    #[test]
    fn an_unreadable_current_run_is_held_apart() {
        let (mut c, p, cid) = store_with(PAPER);
        let first = create_run(&mut c, &p, cid, "m").unwrap();
        let damaged = create_run(&mut c, &p, cid, "m").unwrap();
        bmlib::db::execute(
            &mut c,
            "UPDATE transparency_steps SET status = 'done', reply_json = '{\"statements\": 1}'
             WHERE run_id = ?",
            &[bmlib::db::Value::from(damaged)],
        )
        .unwrap();
        let v = transparency_view(&mut c, &p).unwrap();
        assert!(v.current.is_none());
        let why = v.current_error.unwrap();
        assert!(why.contains("its reply cannot be read"), "{why}");
        assert_eq!(v.earlier.len(), 1);
        assert_eq!(v.earlier[0].id, first);
        let third = create_run(&mut c, &p, cid, "m").unwrap();
        let v = transparency_view(&mut c, &p).unwrap();
        assert_eq!((v.current.unwrap().id, v.current_error), (third, None));
        assert_eq!(v.earlier.len(), 2);
    }

    /// A numbered `References` heading is found; the next section of its own
    /// level ends it, one nested inside does not.
    #[test]
    fn reference_spans_cover_the_list() {
        let text = canonical_from_markdown(
            "# T\n\n## Methods\n\nM.\n\n## 7. References\n\nR1.\n\n### Web\n\nR2.\n\n## Appendix\n\nA.\n",
        );
        let spans = reference_spans(&text);
        assert_eq!(spans.len(), 1);
        let (start, end) = spans[0];
        let covered: String = text.text.chars().skip(start).take(end - start).collect();
        assert!(
            covered.contains("R1.") && covered.contains("R2."),
            "{covered:?}"
        );
        assert!(!covered.contains("Appendix"), "{covered:?}");
        assert!(reference_spans(&canonical_from_markdown("# T\n\n## Methods\n\nM.\n")).is_empty());
    }

    /// An upper-case heading is found, and a list no section follows runs to
    /// the text's end, nested sections included.
    #[test]
    fn reference_spans_run_to_the_end_of_the_text() {
        let text = canonical_from_markdown(
            "# T\n\n## Methods\n\nM.\n\n## REFERENCES\n\nR1.\n\n### Web\n\nR2.\n",
        );
        let spans = reference_spans(&text);
        assert_eq!(spans.len(), 1);
        let (start, end) = spans[0];
        assert_eq!(end, text.text.chars().count());
        let covered: String = text.text.chars().skip(start).take(end - start).collect();
        assert!(covered.starts_with("REFERENCES"), "{covered:?}");
        assert!(
            covered.contains("R1.") && covered.contains("R2."),
            "{covered:?}"
        );
    }

    /// A new run shows five unanswered statements; a failed step is named;
    /// a run on an earlier prompt says so.
    #[test]
    fn unanswered_failed_and_earlier_rules() {
        let (mut c, p, cid) = store_with(PAPER);
        let id = create_run(&mut c, &p, cid, "m").unwrap();
        let v = transparency_view(&mut c, &p).unwrap();
        let current = v.current.unwrap();
        assert_eq!(current.statements.len(), 5);
        assert!(current.statements.iter().all(|s| s.judgement.is_none()));
        assert!(current.found_ids.is_empty() && current.industry_ties.is_empty());
        assert!(!current.earlier_rules);
        let step = pending_steps(&mut c, id).unwrap()[0].id;
        fail_step(&mut c, step, "request_failed", "down").unwrap();
        bmlib::db::execute(
            &mut c,
            "UPDATE transparency_runs SET prompt_version = 0",
            &[],
        )
        .unwrap();
        let v = transparency_run_view(&mut c, id).unwrap();
        assert_eq!(v.failed_steps[0].label, "All five statements");
        assert_eq!(v.failed_steps[0].error_message, "down");
        assert!(v.earlier_rules);
        assert!(runs(&mut c, &p).unwrap()[0].earlier_rules);
    }

    /// The tab's view: the newest run on the latest text is current, the rest
    /// earlier; a run on an older text is never current.
    #[test]
    fn the_view_lists_runs() {
        let (mut c, p, cid) = store_with(PAPER);
        let first = create_run(&mut c, &p, cid, "m").unwrap();
        let second = create_run(&mut c, &p, cid, "m").unwrap();
        let v = transparency_view(&mut c, &p).unwrap();
        assert_eq!(v.current.unwrap().id, second);
        assert_eq!(v.earlier[0].id, first);
        let newer = add_text(&mut c, &p, "# New\n\nA newer text of the paper.\n");
        let v = transparency_view(&mut c, &p).unwrap();
        assert_eq!(v.canonical_id, newer);
        assert!(v.current.is_none());
        assert_eq!(v.earlier.len(), 2);
        assert!(matches!(
            transparency_run_view(&mut c, second + 100),
            Err(StoreError::NotFound(_))
        ));
    }
}
