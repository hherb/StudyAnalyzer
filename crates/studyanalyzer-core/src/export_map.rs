//! A stored appraisal and a stored evidence run as the records of bmlib's
//! appraisal file (design 2026-12-04, §6; the format is bmlib's
//! `docs/manual/appraisal_file.md`). Nothing here chooses what is exported or
//! writes a file: that is [`crate::appraisal_export`].
//!
//! The rows are read by the stores' own readers, so what they refuse is
//! refused here too. A name the file's closed lists do not have (a level, a
//! judgement, an answer, an expertise) is [`StoreError::Corrupt`], naming the
//! record. A mark's and a quote's wording is the slice of the record's
//! canonical text its span covers; the full text never goes into a record.

use std::collections::BTreeSet;

use bmlib::db::{fetch_all, fetch_one, Db, Row, Value};
use bmlib::fulltext::canonical::{CanonicalText, TextSpan};
use bmlib::library::sha256_hex;
use bmlib::quality::appraisal_file as file;
use bmlib::quality::rob2_agent::Rob2Step;
use bmlib::quality::{allowed_answers, questions, ROB2_ALGORITHM_VERSION};
use serde::de::DeserializeOwned;

use crate::appraisal_rows::{appraisal, ReaderOverall, StoredAppraisal, StoredVersion};
use crate::evidence_rows::{
    from_wire, stored_design, stored_domain, stored_outcome_result, stored_outcomes,
    StoredCitation, StoredContradicted, StoredD5, StoredDomain, StoredOutcomeResult, StoredQuotes,
    ESCALATION_ASKED, ESCALATION_FAILED, ESCALATION_NOT_NEEDED, ROLE_NAMED, ROLE_PLANNED,
    ROLE_QUOTE, ROLE_REPORTED, ROLE_RESULT, ROLE_SECOND_LOOK,
};
use crate::evidence_store::{
    domain_name, domain_of, run as stored_run, step_columns, EvidenceStep, RunKind, RunStatus,
    StepStatus, StoredStep,
};
use crate::evidence_view::LadderStepView;
use crate::pico_store::{optional, text_of};
use crate::retrieval::split_pmid;
use crate::store::{paper_identifiers, PaperId, StoreError};

/// A stored time (`YYYY-MM-DD HH:MM:SS`, UTC, as SQLite's `datetime('now')`
/// writes it) in the file's form, `YYYY-MM-DDTHH:MM:SSZ`. bmlib's writer
/// refuses a result that is not a real UTC time.
pub fn utc(stored: &str) -> String {
    format!("{}Z", stored.replacen(' ', "T", 1))
}

/// [`utc`] of a time that may not be set.
fn utc_opt(stored: &Option<String>) -> Option<String> {
    stored.as_deref().map(utc)
}

/// bmlib's value named `name` (a level, a judgement, an answer, a scale), or
/// `Corrupt` saying `what` holds a name the file does not have.
fn named<T: DeserializeOwned>(what: &str, name: &str) -> Result<T, StoreError> {
    from_wire(name).map_err(|e| StoreError::Corrupt(format!("{what}: {e}")))
}

/// [`named`] of a name that may not be set.
fn named_opt<T: DeserializeOwned>(
    what: &str,
    name: &Option<String>,
) -> Result<Option<T>, StoreError> {
    name.as_deref().map(|n| named(what, n)).transpose()
}

/// The file's expertise for slug `slug`, or `Corrupt` when it is none of the
/// four ([`crate::config::EXPERTISE_LEVELS`]).
pub(crate) fn expertise_of(what: &str, slug: &str) -> Result<file::Expertise, StoreError> {
    Ok(match slug {
        "student" => file::Expertise::Student,
        "trainee" => file::Expertise::Trainee,
        "specialist" => file::Expertise::Specialist,
        "methodologist" => file::Expertise::Methodologist,
        other => {
            return Err(StoreError::Corrupt(format!(
                "{what}: {other:?} is not an expertise the appraisal file has"
            )))
        }
    })
}

/// The UUID in column `column` of `row`, or `Corrupt` when `what` has none
/// (a row written by something other than this app's inserts).
fn uuid_of(row: &Row, column: &str, what: &str) -> Result<String, StoreError> {
    optional(row, column, text_of)
        .map_err(StoreError::Corrupt)?
        .ok_or_else(|| StoreError::Corrupt(format!("{what} has no UUID")))
}

/// What the file says of `paper` on canonical text `text`: its identifiers
/// (a preprint accession kept in `pmid` is the file's `ppr`), its title
/// unless empty, and the text's converter version and SHA-256 (of
/// `CanonicalText.text` as UTF-8). No such paper is [`StoreError::NotFound`].
fn paper_ref(
    db: &mut dyn Db,
    paper: &PaperId,
    text: &CanonicalText,
) -> Result<file::PaperRef, StoreError> {
    let ids = paper_identifiers(db, paper)?;
    let (pmid, ppr) = split_pmid(&ids);
    let title = fetch_one(
        db,
        "SELECT title FROM papers WHERE id = ?",
        &[Value::from(paper.as_str())],
    )?
    .ok_or_else(|| StoreError::NotFound(format!("no paper {}", paper.as_str())))?
    .get_str("title")?
    .to_string();
    Ok(file::PaperRef {
        pmid: pmid.map(str::to_string),
        ppr: ppr.map(str::to_string),
        doi: ids.doi.clone(),
        pmc_id: ids.pmc_id.clone(),
        title: Some(title).filter(|t| !t.is_empty()),
        text: file::TextRef {
            converter_version: text.converter_version.clone(),
            sha256: sha256_hex(text.text.as_bytes()),
        },
    })
}

/// The wording `text` has at code points `start..end`, or `Corrupt` when the
/// span is not inside it.
fn wording(
    text: &CanonicalText,
    start: usize,
    end: usize,
    what: &str,
) -> Result<String, StoreError> {
    text.span_text(TextSpan { start, end })
        .map(str::to_string)
        .ok_or_else(|| {
            StoreError::Corrupt(format!(
                "{what}: the span {start}..{end} is not in its text"
            ))
        })
}

/// A ladder's steps as the file carries them, from the names stored.
fn ladder_steps<'a>(
    what: &str,
    steps: impl Iterator<Item = (&'a str, &'a Option<String>, Option<u32>, Option<u32>, u8)>,
) -> Result<Vec<file::LadderStepRecord>, StoreError> {
    steps
        .map(|(reason, judgement, n, threshold, levels)| {
            Ok(file::LadderStepRecord {
                reason: reason.to_string(),
                judgement: named_opt(what, judgement)?,
                n: n.map(u64::from),
                threshold: threshold.map(u64::from),
                levels: u64::from(levels),
            })
        })
        .collect()
}

// --- The reader's appraisal ---

/// A reader's overall row's ladder, or `None` when none was derived: the
/// levels and number, or why there is none, with the steps stored as JSON.
fn reader_ladder(what: &str, o: &ReaderOverall) -> Result<Option<file::LadderRecord>, StoreError> {
    if o.ladder_start.is_none()
        && o.ladder_level.is_none()
        && o.ladder_weight.is_none()
        && o.ladder_error.is_none()
        && o.ladder_steps_json.is_none()
    {
        return Ok(None);
    }
    let steps: Vec<LadderStepView> = match &o.ladder_steps_json {
        Some(json) => serde_json::from_str(json)
            .map_err(|e| StoreError::Corrupt(format!("{what}: its ladder steps: {e}")))?,
        None => Vec::new(),
    };
    Ok(Some(file::LadderRecord {
        start: named_opt(what, &o.ladder_start)?,
        level: named_opt(what, &o.ladder_level)?,
        weight: o.ladder_weight,
        error: o.ladder_error.clone(),
        steps: ladder_steps(
            what,
            steps
                .iter()
                .map(|s| (s.reason.as_str(), &s.judgement, s.n, s.threshold, s.levels)),
        )?,
    }))
}

/// Version `v` of appraisal `a` as the file's, and how many of its answers
/// were left out. Its domains are every (domain, outcome) an answer or a
/// domain row names, by domain (D1–D5) and within a domain by outcome.
///
/// On a version under the pinned bmlib's rules, an answer to a question
/// those rules do not have, or one they do not allow, is left out and
/// counted: bmlib's writer refuses it, and a re-pin can leave one on an
/// editable version (`appraisal_store::refresh_editable`). It stays stored.
fn version_record(
    a: &StoredAppraisal,
    v: &StoredVersion,
) -> Result<(file::AppraisalVersion, usize), StoreError> {
    let what = format!("appraisal {} version {}", a.id, v.number);
    let checked = v.algorithm_version == ROB2_ALGORITHM_VERSION;
    if !checked {
        log::info!(
            "{what}: under rules {}, not the pinned {ROB2_ALGORITHM_VERSION}: its answers are \
             exported as stored, not checked against the rules",
            v.algorithm_version
        );
    }
    let keys: BTreeSet<(&str, Option<usize>)> = v
        .answers
        .iter()
        .map(|x| (domain_name(x.domain), x.outcome))
        .chain(v.domains.iter().map(|d| (domain_name(d.domain), d.outcome)))
        .collect();
    let mut left_out = 0;
    let mut domains = Vec::new();
    for (name, outcome) in keys {
        let domain = domain_of(name)
            .ok_or_else(|| StoreError::Corrupt(format!("{what}: {name} is not a domain")))?;
        let mut answers = Vec::new();
        for x in v
            .answers
            .iter()
            .filter(|x| x.domain == domain && x.outcome == outcome)
        {
            let question = x.question_id.as_str();
            let fits = !checked
                || (questions(domain).contains(&question)
                    && x.answer
                        .is_none_or(|answer| allowed_answers(question).contains(&answer)));
            if !fits {
                log::warn!(
                    "{what}: the answer to {question} is not in the exported file: the rules no \
                     longer allow it"
                );
                left_out += 1;
                continue;
            }
            let mark = x
                .mark
                .map(|m| {
                    Ok::<_, StoreError>(file::Mark {
                        start: m.start as u64,
                        end: m.end as u64,
                        text: wording(&a.text, m.start, m.end, &what)?,
                    })
                })
                .transpose()?;
            answers.push(file::ReaderAnswer {
                question: x.question_id.clone(),
                answer: x.answer,
                mark,
                used: file::SourcesUsed {
                    protocol: x.protocol,
                    registry: x.registry,
                    supplement: x.supplement,
                },
            });
        }
        let row = v
            .domains
            .iter()
            .find(|d| d.domain == domain && d.outcome == outcome);
        domains.push(file::ReaderDomain {
            domain,
            outcome: outcome.map(|o| o as u64),
            answers,
            derived: row.and_then(|d| d.derived),
            r#override: row.and_then(|d| d.override_),
            note: row.and_then(|d| d.note.clone()),
        });
    }
    let overalls = v
        .overalls
        .iter()
        .map(|o| {
            Ok(file::ReaderOverall {
                outcome: o.outcome as u64,
                escalate: o.escalate,
                derived: o.derived,
                r#override: o.override_,
                ladder: reader_ladder(&what, o)?,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    let version = file::AppraisalVersion {
        number: u64::from(v.number),
        kind: if v.number == 0 {
            file::VersionKind::FirstRecord
        } else {
            file::VersionKind::AfterReveal
        },
        algorithm_version: v.algorithm_version.clone(),
        ladder_version: v.ladder_version.clone(),
        created_at: utc(&v.created_at),
        frozen_at: utc_opt(&v.frozen_at),
        closed_at: utc_opt(&v.closed_at),
        domains,
        overalls,
    };
    Ok((version, left_out))
}

/// Stored appraisal `appraisal_id` as the file's record, with how many of
/// its answers were left out (`version_record`). `paired_runs` names every
/// run paired with it, oldest first, whether or not the file carries it;
/// `compared_run` is the latest of them once the appraisal is revealed (the
/// one compare shows), and `None` before. No such appraisal is
/// [`StoreError::NotFound`].
pub fn appraisal_record(
    db: &mut dyn Db,
    appraisal_id: i64,
) -> Result<(file::Appraisal, usize), StoreError> {
    let a = appraisal(db, appraisal_id)?
        .ok_or_else(|| StoreError::NotFound(format!("appraisal {appraisal_id}")))?;
    let what = format!("appraisal {appraisal_id}");
    let row = fetch_one(
        db,
        "SELECT uuid, expertise_at_start FROM evidence_appraisals WHERE id = ?",
        &[Value::from(appraisal_id)],
    )?
    .ok_or_else(|| StoreError::NotFound(what.clone()))?;
    let expertise_at_start = optional(&row, "expertise_at_start", text_of)
        .map_err(StoreError::Corrupt)?
        .map(|slug| expertise_of(&what, &slug))
        .transpose()?;
    let paired_runs = fetch_all(
        db,
        "SELECT id, uuid FROM evidence_runs WHERE appraisal_id = ? ORDER BY id",
        &[Value::from(appraisal_id)],
    )?
    .iter()
    .map(|r| uuid_of(r, "uuid", &format!("evidence run {}", r.get_i64("id")?)))
    .collect::<Result<Vec<_>, _>>()?;
    let outcomes = a
        .outcomes
        .iter()
        .map(|o| {
            let r = o.result.as_ref();
            file::AppraisalOutcome {
                name: o.name.clone(),
                timepoint: o.timepoint.clone(),
                measure: r.map(|r| r.measure.clone()),
                scale: r.map(|r| r.scale),
                estimate: r.map(|r| r.estimate),
                ci_low: r.and_then(|r| r.ci_low),
                ci_high: r.and_then(|r| r.ci_high),
                ci_level: r.and_then(|r| r.ci_level),
                n_analysed: r.and_then(|r| r.n_analysed).map(u64::from),
                from_proposed: o.from_proposed.map(|f| f as u64),
            }
        })
        .collect();
    let mut left_out = 0;
    let mut versions = Vec::new();
    for v in &a.versions {
        let (version, n) = version_record(&a, v)?;
        left_out += n;
        versions.push(version);
    }
    let record = file::Appraisal {
        uuid: uuid_of(&row, "uuid", &what)?,
        paper: paper_ref(db, &a.paper, &a.text)?,
        blind: a.blind,
        expertise_at_start,
        started_at: utc(&a.started_at),
        confirmed_at: utc_opt(&a.confirmed_at),
        revealed_at: utc_opt(&a.revealed_at),
        saved_at: utc_opt(&a.saved_at),
        set_aside_at: utc_opt(&a.set_aside_at),
        design: a.design.clone(),
        rct_layout: a.rct_layout.clone(),
        outcomes,
        compared_run: a
            .revealed_at
            .as_ref()
            .and_then(|_| paired_runs.last().cloned()),
        paired_runs,
        versions,
    };
    Ok((record, left_out))
}

// --- The machine's run ---

/// One passage as the file's quote, in role `role`.
fn quote(
    text: &CanonicalText,
    what: &str,
    role: &str,
    c: &StoredCitation,
) -> Result<file::QuoteRecord, StoreError> {
    Ok(file::QuoteRecord {
        role: role.to_string(),
        text: wording(text, c.start, c.end, what)?,
        start: c.start as u64,
        end: c.end as u64,
        similarity: c.similarity,
        exact: c.exact,
    })
}

/// What a claim's quotes came to, as the file's `Lost` members: the passages
/// found, each list in `passages` in its role, then the quotes not found,
/// those the paper contradicts, and how many were not usable.
fn lost(
    text: &CanonicalText,
    what: &str,
    passages: &[(&str, &[StoredCitation])],
    not_found: &[String],
    contradicted: &[StoredContradicted],
    dropped: usize,
) -> Result<file::Lost, StoreError> {
    let mut quotes = Vec::new();
    for (role, citations) in passages {
        for c in *citations {
            quotes.push(quote(text, what, role, c)?);
        }
    }
    Ok(file::Lost {
        quotes,
        quotes_not_found: not_found.to_vec(),
        quotes_contradicted: contradicted
            .iter()
            .map(|c| file::ContradictedRecord {
                quote: c.quote.clone(),
                contradiction: c.contradiction.clone(),
            })
            .collect(),
        quotes_dropped: dropped as u64,
    })
}

/// [`lost`] of a claim backed by plain quotes.
fn lost_quotes(
    text: &CanonicalText,
    what: &str,
    q: &StoredQuotes,
) -> Result<file::Lost, StoreError> {
    lost(
        text,
        what,
        &[(ROLE_QUOTE, &q.citations)],
        &q.not_found,
        &q.contradicted,
        q.dropped,
    )
}

/// D5's facts, other measurements and analysis check as the file's.
fn d5_record(
    text: &CanonicalText,
    what: &str,
    d5: &StoredD5,
) -> Result<file::D5Record, StoreError> {
    let facts = d5
        .facts
        .iter()
        .map(|f| {
            Ok(file::FactRecord {
                fact: f.fact.clone(),
                claimed: f.claimed,
                verdict: f.verdict.clone(),
                lost: lost_quotes(text, what, &f.quotes)?,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    let measurements = d5
        .measurements
        .iter()
        .map(|m| {
            let looked = m.second_look.as_deref().unwrap_or(&[]);
            Ok(file::MeasurementRecord {
                label: m.label.clone(),
                second_look: file::SecondLook {
                    // A failed look keeps no passages, so the row says none was made; it was asked.
                    asked: m.second_look.is_some() || m.second_look_error.is_some(),
                    retryable: m.second_look_retryable,
                    error: m.second_look_error.clone(),
                    status: m.second_look_status.map(u64::from),
                },
                lost: lost(
                    text,
                    what,
                    &[
                        (ROLE_NAMED, &m.named),
                        (ROLE_RESULT, &m.result),
                        (ROLE_SECOND_LOOK, looked),
                    ],
                    &m.not_found,
                    &m.contradicted,
                    m.dropped,
                )?,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    let a = &d5.analysis;
    Ok(file::D5Record {
        facts,
        measurements,
        analysis: Some(file::AnalysisRecord {
            differs: a.differs,
            lost: lost(
                text,
                what,
                &[(ROLE_PLANNED, &a.planned), (ROLE_REPORTED, &a.reported)],
                &a.not_found,
                &a.contradicted,
                a.dropped,
            )?,
        }),
    })
}

/// A stored, assessed domain as the file's.
fn domain_record(
    text: &CanonicalText,
    what: &str,
    d: &StoredDomain,
) -> Result<file::DomainRecord, StoreError> {
    Ok(file::DomainRecord {
        judgement: named(what, &d.judgement)?,
        ignored: d.ignored.clone(),
        facts_outcome: d.d5.as_ref().map(|d5| d5.outcome.clone()),
        answers: d
            .answers
            .iter()
            .map(|x| {
                Ok(file::MachineAnswerRecord {
                    question: x.question_id.clone(),
                    answer: named(what, &x.answer)?,
                    reasoning: x.reasoning.clone(),
                    lost: lost_quotes(text, what, &x.quotes)?,
                })
            })
            .collect::<Result<_, StoreError>>()?,
        d5: d
            .d5
            .as_ref()
            .map(|d5| d5_record(text, what, d5))
            .transpose()?,
    })
}

/// An outcome's stored escalation, overall judgement and ladder as the
/// file's. An escalation name this app does not write is `Corrupt`.
fn escalation_record(
    what: &str,
    r: &StoredOutcomeResult,
) -> Result<file::EscalationResult, StoreError> {
    let escalation = match r.escalation.as_str() {
        ESCALATION_NOT_NEEDED => file::EscalationState::NotNeeded,
        ESCALATION_ASKED => file::EscalationState::Asked,
        ESCALATION_FAILED => file::EscalationState::Failed,
        other => {
            return Err(StoreError::Corrupt(format!(
                "{what}: unknown escalation {other:?}"
            )))
        }
    };
    let ladder = match (&r.ladder, &r.ladder_error) {
        (None, None) => None,
        (ladder, error) => Some(file::LadderRecord {
            start: ladder.as_ref().map(|l| named(what, &l.start)).transpose()?,
            level: ladder.as_ref().map(|l| named(what, &l.level)).transpose()?,
            weight: ladder.as_ref().map(|l| l.weight),
            error: error.clone(),
            steps: ladder_steps(
                what,
                ladder
                    .iter()
                    .flat_map(|l| &l.steps)
                    .map(|s| (s.reason.as_str(), &s.judgement, s.n, s.threshold, s.levels)),
            )?,
        }),
    };
    Ok(file::EscalationResult {
        escalation,
        escalate: r.escalate,
        reasoning: r.escalation_reasoning.clone(),
        overall: named_opt(what, &r.overall)?,
        ladder,
    })
}

/// Done step `step` of run `run_id`'s result as the file's, read by its
/// kind. A done step whose result is not stored is `Corrupt`.
fn step_result(
    db: &mut dyn Db,
    run_id: i64,
    text: &CanonicalText,
    step: &StoredStep,
) -> Result<file::StepResult, StoreError> {
    let what = format!("evidence step {}", step.id);
    let missing =
        || StoreError::Corrupt(format!("{what}: it is done, but its result is not stored"));
    Ok(match step.step {
        EvidenceStep::Design => {
            let d = stored_design(db, run_id)?.ok_or_else(missing)?;
            file::StepResult::Design(file::DesignResult {
                design: d.design,
                rct_layout: d.rct_layout,
                reasoning: d.reasoning,
                lost: lost_quotes(text, &what, &d.quotes)?,
            })
        }
        EvidenceStep::Outcomes => {
            let outcomes = stored_outcomes(db, run_id)?
                .iter()
                .map(|o| {
                    let r = o.result.as_ref();
                    Ok(file::OutcomeRecord {
                        name: o.name.clone(),
                        timepoint: o.timepoint.clone(),
                        measure: r.map(|r| r.measure.clone()),
                        scale: r.map(|r| named(&what, &r.scale)).transpose()?,
                        estimate: r.map(|r| r.estimate),
                        ci_low: r.and_then(|r| r.ci_low),
                        ci_high: r.and_then(|r| r.ci_high),
                        ci_level: r.and_then(|r| r.ci_level),
                        n_analysed: r.and_then(|r| r.n_analysed).map(u64::from),
                        result_error: o.result_error.clone(),
                        lost: lost_quotes(text, &what, &o.quotes)?,
                    })
                })
                .collect::<Result<_, StoreError>>()?;
            file::StepResult::Outcomes(file::OutcomesResult { outcomes })
        }
        EvidenceStep::Rob2(Rob2Step::Domain { .. }) => {
            let d = stored_domain(db, step.id)?.ok_or_else(missing)?;
            file::StepResult::Domain(domain_record(text, &what, &d)?)
        }
        EvidenceStep::Rob2(Rob2Step::Escalation { .. }) => {
            let r = stored_outcome_result(db, step.id)?.ok_or_else(missing)?;
            file::StepResult::Escalation(escalation_record(&what, &r)?)
        }
    })
}

/// Stored run `run_id` as the file's record: its rules, its steps in plan
/// order, and each done step's result from its own rows. A step not done
/// carries no result (the format's rule), so a failed escalation's kept row
/// is not sent; its `failure` says what is missing. A paired run names its
/// appraisal's UUID. No such run is [`StoreError::NotFound`].
pub fn run_record(db: &mut dyn Db, run_id: i64) -> Result<file::MachineRun, StoreError> {
    let what = format!("evidence run {run_id}");
    let run = stored_run(db, run_id)?.ok_or_else(|| StoreError::NotFound(what.clone()))?;
    let row = fetch_one(
        db,
        "SELECT r.paper_id, r.uuid, a.uuid AS appraisal_uuid
         FROM evidence_runs r LEFT JOIN evidence_appraisals a ON a.id = r.appraisal_id
         WHERE r.id = ?",
        &[Value::from(run_id)],
    )?
    .ok_or_else(|| StoreError::NotFound(what.clone()))?;
    let paper = PaperId(row.get_str("paper_id")?.to_string());
    let appraisal = match run.appraisal {
        Some(id) => Some(uuid_of(&row, "appraisal_uuid", &format!("appraisal {id}"))?),
        None => None,
    };
    let ladder_settings = serde_json::from_str(&run.versions.ladder_settings_json)
        .map_err(|e| StoreError::Corrupt(format!("{what}: its ladder settings: {e}")))?;
    let mut steps = Vec::new();
    for step in &run.steps {
        let (_, domain, outcome) = step_columns(step.step);
        let result = match step.status {
            StepStatus::Done => Some(step_result(db, run_id, &run.text, step)?),
            StepStatus::Pending | StepStatus::Failed => None,
        };
        steps.push(file::RunStep {
            kind: match step.step {
                EvidenceStep::Design => file::StepKind::Design,
                EvidenceStep::Outcomes => file::StepKind::Outcomes,
                EvidenceStep::Rob2(Rob2Step::Domain { .. }) => file::StepKind::Domain,
                EvidenceStep::Rob2(Rob2Step::Escalation { .. }) => file::StepKind::Escalation,
            },
            domain: domain.and_then(domain_of),
            outcome: outcome.map(|o| o as u64),
            status: match step.status {
                StepStatus::Pending => file::StepStatus::Pending,
                StepStatus::Done => file::StepStatus::Done,
                StepStatus::Failed => file::StepStatus::Failed,
            },
            condensed: step.condensed,
            failure: step.failure.as_ref().map(|f| file::StepFailure {
                message: f.message.clone(),
                retryable: f.retryable,
                status: f.status.map(u64::from),
            }),
            result,
        });
    }
    Ok(file::MachineRun {
        uuid: uuid_of(&row, "uuid", &what)?,
        paper: paper_ref(db, &paper, &run.text)?,
        model: run.model,
        created_at: utc(&run.created_at),
        status: match run.status {
            RunStatus::Incomplete => file::RunStatus::Incomplete,
            RunStatus::Complete => file::RunStatus::Complete,
        },
        kind: run.kind.map(|k| match k {
            RunKind::NotCovered => file::RunKind::NotCovered,
            RunKind::NoPrimaryOutcome => file::RunKind::NoPrimaryOutcome,
            RunKind::Assessed => file::RunKind::Assessed,
        }),
        too_long: run.too_long,
        versions: file::RunVersions {
            design_prompt: u64::from(run.versions.design_prompt),
            outcome_prompt: u64::from(run.versions.outcome_prompt),
            rob2_prompt: u64::from(run.versions.rob2_prompt),
            algorithm: run.versions.algorithm,
            ladder: run.versions.ladder,
            ladder_settings,
        },
        appraisal,
        steps,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::appraisal_store::tests::{answer_low, confirmed, mark};
    use crate::appraisal_store::{edit, save, AppraisalEdit};
    use crate::evidence_store::tests::{
        assessed_run, d5, domain_step, escalation_step, outcome, outcome_name, save_pending,
        step_id, weighed,
    };
    use crate::evidence_store::{
        create_run, fail_step, pending_steps, save_domain, save_escalation, StepFailure,
    };
    use crate::identifiers::Identifiers;
    use crate::pico_store::tests::{cite, paper_with_pmid};
    use crate::store::{create_paper, open_memory_store};
    use bmlib::db::execute;
    use bmlib::quality::{Domain, Judgement, Rob2Escalation};
    use rusqlite::Connection;
    use uuid::Uuid;

    /// A file holding `appraisals` and `runs` and nothing else of note,
    /// written by bmlib and read back: the mapping is whole only if bmlib's
    /// writer, which runs the reader's checks, takes the records, and the
    /// reader gives back the same ones.
    fn read_back(
        appraisals: Vec<file::Appraisal>,
        runs: Vec<file::MachineRun>,
    ) -> file::AppraisalFileRead {
        let at = "2026-12-06T00:00:00Z".to_string();
        let f = file::AppraisalFile {
            format: file::FORMAT.into(),
            format_version: file::FORMAT_VERSION,
            export: file::ExportInfo {
                uuid: Uuid::new_v4().to_string(),
                kind: file::ExportKind::Full,
                exported_at: at.clone(),
                producer: file::Producer {
                    app: "test".into(),
                    app_version: "0".into(),
                    bmlib_version: "0".into(),
                },
            },
            reviewer: file::Reviewer {
                uuid: Uuid::new_v4().to_string(),
                name: None,
                expertise: file::Expertise::Trainee,
                consent: file::Consent {
                    version: 1,
                    given_at: at,
                    name_included: false,
                },
            },
            appraisals,
            machine_runs: runs,
        };
        let bytes = file::write_appraisal_file(&f).unwrap();
        let read = file::read_appraisal_file(&bytes).unwrap();
        assert_eq!(read.file, f);
        read
    }

    /// [`read_back`]'s file, every record of it under rules bmlib knows.
    pub(crate) fn written(
        appraisals: Vec<file::Appraisal>,
        runs: Vec<file::MachineRun>,
    ) -> file::AppraisalFile {
        let read = read_back(appraisals, runs);
        assert_eq!(read.rules_not_checked, Vec::<String>::new());
        read.file
    }

    /// Every expertise a reviewer can declare is one the file has.
    #[test]
    fn every_expertise_level_maps() {
        for slug in crate::config::EXPERTISE_LEVELS {
            expertise_of("a reviewer", slug).unwrap();
        }
        assert!(matches!(
            expertise_of("a reviewer", "professor"),
            Err(StoreError::Corrupt(_))
        ));
    }

    /// A span counts code points, not bytes: the wording after non-ASCII
    /// text is the span's own.
    #[test]
    fn wording_is_by_code_points() {
        let text =
            bmlib::fulltext::canonical::canonical_from_plain_text("β ≥ 5 µg. Para one.", "T");
        let bytes = text.text.find("Para one.").unwrap();
        let start = text.text[..bytes].chars().count();
        assert_ne!(start, bytes);
        assert_eq!(wording(&text, start, start + 9, "x").unwrap(), "Para one.");
        assert!(matches!(
            wording(&text, start, start + 99, "x"),
            Err(StoreError::Corrupt(_))
        ));
    }

    /// A confirmed appraisal answered low, with a mark, a tick, an override
    /// and a note, saved, then revised once: every stored field is in the
    /// record, both versions, and bmlib writes it.
    #[test]
    fn an_appraisal_maps_whole() {
        let mut c = open_memory_store().unwrap();
        let (_, aid, run) = confirmed(&mut c);
        answer_low(&mut c, aid, 2);
        let text = appraisal(&mut c, aid).unwrap().unwrap().text;
        let start = text.text.find("Para one.").unwrap();
        let span = TextSpan {
            start,
            end: start + 9,
        };
        for e in [
            mark("1.1", Some(span)),
            AppraisalEdit::Sources {
                domain: Domain::D1,
                outcome: None,
                question_id: "1.2".into(),
                protocol: true,
                registry: false,
                supplement: true,
            },
            AppraisalEdit::Override {
                domain: Domain::D2,
                outcome: Some(0),
                judgement: Some(Judgement::High),
            },
            AppraisalEdit::Note {
                domain: Domain::D2,
                outcome: Some(0),
                note: Some("Unblinded carers.".into()),
            },
        ] {
            edit(&mut c, aid, &e).unwrap();
        }
        save(&mut c, aid).unwrap();
        edit(
            &mut c,
            aid,
            &AppraisalEdit::Note {
                domain: Domain::D1,
                outcome: None,
                note: Some("On reflection.".into()),
            },
        )
        .unwrap();
        let (a, left_out) = appraisal_record(&mut c, aid).unwrap();
        assert_eq!(left_out, 0);
        assert!(a.blind && a.saved_at.is_some() && a.revealed_at.is_some());
        assert!(a.started_at.ends_with('Z') && a.started_at.contains('T'));
        assert_eq!(a.expertise_at_start, Some(file::Expertise::Trainee));
        assert_eq!(a.paper.pmid.as_deref(), Some("1"));
        assert_eq!(a.paper.text.sha256, sha256_hex(text.text.as_bytes()));
        assert_eq!(
            (a.design.as_deref(), a.rct_layout.as_deref()),
            (Some("rct"), Some("parallel"))
        );
        assert_eq!(a.outcomes.len(), 2);
        assert_eq!(
            (
                a.outcomes[1].from_proposed,
                a.outcomes[1].n_analysed,
                a.outcomes[1].estimate
            ),
            (Some(1), Some(312), Some(-0.4))
        );
        let run_uuid = run_record(&mut c, run).unwrap().uuid;
        assert_eq!(a.paired_runs, vec![run_uuid.clone()]);
        assert_eq!(a.compared_run, Some(run_uuid));
        assert_eq!(
            a.versions
                .iter()
                .map(|v| (v.number, v.kind, v.frozen_at.is_some()))
                .collect::<Vec<_>>(),
            vec![
                (0, file::VersionKind::FirstRecord, true),
                (1, file::VersionKind::AfterReveal, false)
            ]
        );
        let first = &a.versions[0];
        // D1, then each of D2–D5 for both outcomes.
        assert_eq!(first.domains.len(), 9);
        let d1 = &first.domains[0];
        assert_eq!(
            (d1.domain, d1.outcome, d1.derived),
            (Domain::D1, None, Some(Judgement::Low))
        );
        let m = d1.answers[0].mark.as_ref().unwrap();
        assert_eq!(
            (m.text.as_str(), m.start, m.end),
            ("Para one.", start as u64, start as u64 + 9)
        );
        assert_eq!(
            d1.answers[1].used,
            file::SourcesUsed {
                protocol: true,
                registry: false,
                supplement: true
            }
        );
        let d2 = first
            .domains
            .iter()
            .find(|d| d.domain == Domain::D2 && d.outcome == Some(0))
            .unwrap();
        assert_eq!(d2.r#override, Some(Judgement::High));
        assert_eq!(d2.note.as_deref(), Some("Unblinded carers."));
        assert_eq!(first.overalls.len(), 2);
        assert!(first.overalls[0].ladder.as_ref().unwrap().level.is_some());
        assert_eq!(
            a.versions[1].domains[0].note.as_deref(),
            Some("On reflection.")
        );
        written(vec![a], vec![]);
    }

    /// An answer whose question the pinned rules do not have, and one they
    /// do not allow (3.2 has no NI; one for each outcome), on a version
    /// stamped with those rules, are left out and counted; the rest still
    /// writes. Before its reveal the appraisal names no compared run.
    #[test]
    fn a_dropped_question_is_left_out_and_counted() {
        let mut c = open_memory_store().unwrap();
        let (_, aid, _) = confirmed(&mut c);
        answer_low(&mut c, aid, 2);
        for sql in [
            "UPDATE evidence_appraisal_answers SET question_id = '1.9' WHERE question_id = '1.3'",
            "UPDATE evidence_appraisal_answers SET question_id = '3.2', answer = 'NI'
             WHERE question_id = '3.1'",
        ] {
            execute(&mut c, sql, &[]).unwrap();
        }
        let (a, left_out) = appraisal_record(&mut c, aid).unwrap();
        assert_eq!(left_out, 3);
        let d1 = &a.versions[0].domains[0];
        assert_eq!(
            d1.answers
                .iter()
                .map(|x| x.question.as_str())
                .collect::<Vec<_>>(),
            vec!["1.1", "1.2"]
        );
        assert_eq!((a.paired_runs.len(), &a.compared_run), (1, &None));
        written(vec![a], vec![]);
    }

    /// A version under rules other than the pinned ones keeps every answer,
    /// one to a question the pinned rules do not have too: nothing is left
    /// out, bmlib writes it, and its reader says the rules were not checked.
    #[test]
    fn a_version_under_other_rules_keeps_its_answers() {
        let mut c = open_memory_store().unwrap();
        let (_, aid, _) = confirmed(&mut c);
        answer_low(&mut c, aid, 2);
        for sql in [
            "UPDATE evidence_appraisal_versions SET algorithm_version = 'older'",
            "UPDATE evidence_appraisal_answers SET question_id = '1.9' WHERE question_id = '1.3'",
        ] {
            execute(&mut c, sql, &[]).unwrap();
        }
        let (a, left_out) = appraisal_record(&mut c, aid).unwrap();
        assert_eq!(left_out, 0);
        assert!(a.versions[0].domains[0]
            .answers
            .iter()
            .any(|x| x.question == "1.9"));
        let uuid = a.uuid.clone();
        assert_eq!(read_back(vec![a], vec![]).rules_not_checked, vec![uuid]);
    }

    /// Saves every pending step of `run`, D5 of the first outcome with a
    /// claimed fact and a failed second look, so every quote role is stored.
    fn finish(c: &mut Connection, p: &PaperId, cid: i64, run: i64) {
        let d5_step = domain_step(Domain::D5, Some(0));
        let id = step_id(c, run, d5_step);
        let quote = cite(c, p, cid, "Para one.");
        save_domain(
            c,
            id,
            &d5(&outcome_name(0), Some(quote.clone()), Some(quote)),
        )
        .unwrap();
        save_pending(c, p, cid, run, &[]);
    }

    /// An assessed run maps whole: its design, outcomes, each domain with
    /// its answers and quotes, D5's facts and measurements in their roles,
    /// and each outcome's escalation and ladder; bmlib writes it.
    #[test]
    fn a_run_maps_whole() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, run) = assessed_run(&mut c);
        finish(&mut c, &p, cid, run);
        let r = run_record(&mut c, run).unwrap();
        // The failed second look keeps the run incomplete, every step done.
        assert_eq!(
            (r.status, r.kind),
            (file::RunStatus::Incomplete, Some(file::RunKind::Assessed))
        );
        assert_eq!(
            (r.model.as_str(), &r.appraisal, r.too_long),
            ("m", &None, false)
        );
        assert_eq!(r.versions.algorithm, ROB2_ALGORITHM_VERSION);
        assert!(!r.versions.ladder_settings.is_empty());
        // Design, outcomes, D1, then D2–D5 and the escalation of two outcomes.
        assert_eq!(r.steps.len(), 13);
        assert!(r
            .steps
            .iter()
            .all(|s| s.status == file::StepStatus::Done && s.result.is_some()));
        let Some(file::StepResult::Design(d)) = &r.steps[0].result else {
            panic!("{:?}", r.steps[0]);
        };
        assert_eq!(
            (d.design.as_str(), d.lost.quotes[0].text.as_str()),
            ("rct", "Para one.")
        );
        let Some(file::StepResult::Outcomes(o)) = &r.steps[1].result else {
            panic!("{:?}", r.steps[1]);
        };
        assert_eq!(o.outcomes.len(), 2);
        let d5_of_first = r
            .steps
            .iter()
            .find(|s| s.domain == Some(Domain::D5) && s.outcome == Some(0))
            .unwrap();
        let Some(file::StepResult::Domain(dom)) = &d5_of_first.result else {
            panic!("{d5_of_first:?}");
        };
        let d5 = dom.d5.as_ref().unwrap();
        assert_eq!(dom.facts_outcome.as_deref(), Some(outcome_name(0).as_str()));
        assert!(d5
            .facts
            .iter()
            .any(|f| f.claimed && !f.lost.quotes.is_empty()));
        let roles: BTreeSet<&str> = d5
            .measurements
            .iter()
            .flat_map(|m| &m.lost.quotes)
            .map(|q| q.role.as_str())
            .collect();
        assert!(roles.contains(ROLE_NAMED), "{roles:?}");
        assert!(d5
            .measurements
            .iter()
            .any(|m| m.second_look.error.is_some() && m.second_look.asked));
        let last = r.steps.last().unwrap();
        let Some(file::StepResult::Escalation(e)) = &last.result else {
            panic!("{last:?}");
        };
        assert_eq!(
            (e.escalation, e.escalate),
            (file::EscalationState::Asked, Some(false))
        );
        assert!(!e.ladder.as_ref().unwrap().steps.is_empty());
        written(vec![], vec![r]);
    }

    /// A failed domain step and a failed escalation carry their failure and
    /// no result (the escalation's kept row stays in the database); a pending
    /// step carries neither. The run is incomplete, and bmlib writes it.
    #[test]
    fn a_failed_step_has_its_failure_and_no_result() {
        let mut c = open_memory_store().unwrap();
        let (p, cid, run) = assessed_run(&mut c);
        let failed_domain = domain_step(Domain::D3, Some(0));
        let failed_escalation = escalation_step(1);
        let pending = domain_step(Domain::D4, Some(1));
        save_pending(
            &mut c,
            &p,
            cid,
            run,
            &[failed_domain, failed_escalation, pending],
        );
        let failure = StepFailure {
            message: "The model did not answer.".into(),
            retryable: true,
            status: Some(503),
        };
        let id = step_id(&mut c, run, failed_domain);
        fail_step(&mut c, id, &failure).unwrap();
        let escalation = Rob2Escalation::Failed {
            reason: "timed out".into(),
            retryable: true,
            status: None,
        };
        let o = outcome(&mut c, &p, cid, 1);
        let id = step_id(&mut c, run, failed_escalation);
        save_escalation(&mut c, id, &escalation, &weighed(&o, &escalation)).unwrap();
        assert_eq!(pending_steps(&mut c, run).unwrap().len(), 1);
        let r = run_record(&mut c, run).unwrap();
        assert_eq!(r.status, file::RunStatus::Incomplete);
        let step = |domain, outcome, kind| {
            r.steps
                .iter()
                .find(|s| s.domain == domain && s.outcome == outcome && s.kind == kind)
                .unwrap()
        };
        let d3 = step(Some(Domain::D3), Some(0), file::StepKind::Domain);
        assert_eq!(d3.status, file::StepStatus::Failed);
        assert_eq!(
            d3.failure,
            Some(file::StepFailure {
                message: "The model did not answer.".into(),
                retryable: true,
                status: Some(503)
            })
        );
        assert!(d3.result.is_none());
        let esc = step(None, Some(1), file::StepKind::Escalation);
        assert_eq!(esc.status, file::StepStatus::Failed);
        assert!(esc.failure.is_some() && esc.result.is_none());
        let d4 = step(Some(Domain::D4), Some(1), file::StepKind::Domain);
        assert_eq!(
            (d4.status, &d4.failure, &d4.result),
            (file::StepStatus::Pending, &None, &None)
        );
        written(vec![], vec![r]);
    }

    /// A paper with no identifier has only its text's reference and title; a
    /// preprint accession kept as the PMID is the file's `ppr`; an empty
    /// title is none.
    #[test]
    fn a_paper_is_named_by_what_it_has() {
        let mut c = open_memory_store().unwrap();
        let (with_ppr, cid) = paper_with_pmid(&mut c, "PPR123");
        let text = crate::store::canonical_by_id(&mut c, &with_ppr, cid)
            .unwrap()
            .unwrap()
            .text;
        let r = paper_ref(&mut c, &with_ppr, &text).unwrap();
        assert_eq!(
            (r.pmid, r.ppr.as_deref(), r.title.as_deref()),
            (None, Some("PPR123"), Some("T"))
        );
        assert_eq!(r.text.converter_version, text.converter_version);
        let bare = create_paper(&mut c, &Identifiers::default(), Some("")).unwrap();
        let r = paper_ref(&mut c, &bare, &text).unwrap();
        assert_eq!(
            (r.pmid, r.ppr, r.doi, r.pmc_id, r.title),
            (None, None, None, None, None)
        );
        // A run on it still writes: the text's SHA-256 lines it up.
        let run = create_run(&mut c, &with_ppr, cid, "m", None).unwrap();
        written(vec![], vec![run_record(&mut c, run).unwrap()]);
    }

    /// A name the file's lists do not have is refused, naming the record;
    /// no such record is `NotFound`.
    #[test]
    fn what_the_file_cannot_hold_is_refused() {
        let mut c = open_memory_store().unwrap();
        let (_, aid, _) = confirmed(&mut c);
        execute(
            &mut c,
            "UPDATE evidence_appraisals SET expertise_at_start = 'guru'",
            &[],
        )
        .unwrap();
        match appraisal_record(&mut c, aid) {
            Err(StoreError::Corrupt(m)) => {
                assert!(m.contains("appraisal") && m.contains("guru"), "{m}")
            }
            other => panic!("{other:?}"),
        }
        execute(
            &mut c,
            "UPDATE evidence_appraisals SET expertise_at_start = NULL, uuid = NULL",
            &[],
        )
        .unwrap();
        match appraisal_record(&mut c, aid) {
            Err(StoreError::Corrupt(m)) => assert!(m.contains("has no UUID"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            appraisal_record(&mut c, 99),
            Err(StoreError::NotFound(_))
        ));
        assert!(matches!(
            run_record(&mut c, 99),
            Err(StoreError::NotFound(_))
        ));
        assert_eq!(utc("2026-12-06 09:30:00"), "2026-12-06T09:30:00Z");
    }
}
