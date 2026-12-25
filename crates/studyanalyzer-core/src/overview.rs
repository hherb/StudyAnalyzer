//! The Overview's pure core (design 2026-12-07, §4.2 and §4.3): the types
//! the radars are made of, outcome matching, and turning the views the other
//! tabs already make into axis values. No database here; the store side
//! assembles these.
//!
//! No new score is made: every value is a judgement a tab already makes,
//! on its own scale, and a gap is never a zero ([`AxisValue::NotAssessed`]).

use bmlib::quality::prisma2020_checklist::{ChecklistSection, CHECKLIST};
use bmlib::quality::{Domain, Judgement};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::appraisal::effective;
use crate::appraisal_rows::StoredVersion;
use crate::appraisal_view::stored_ladder;
use crate::config::{PARTLY_REPORTED_CREDIT, PRECISION_REASONS, PRECISION_WORST_LOSS};
use crate::evidence_store::domain_name;
use crate::evidence_view::{EvidenceRunView, LadderStepView, OutcomeView};
use crate::prisma_view::PrismaRunView;
use crate::transparency_store::RunStatus as TransparencyStatus;
use crate::transparency_view::TransparencyRunView;

/// A risk-of-bias judgement scale, worst to best (D1 to D5 and `overall`).
const RISK_CATEGORIES: [&str; 3] = ["high", "some_concerns", "low"];
/// The precision scale: levels lost, worst to best.
const PRECISION_CATEGORIES: [&str; 3] = ["-2", "-1", "0"];
// `precision` places a loss at `len - 1 - loss`: the scale must reach the worst loss.
const _: () = assert!(PRECISION_CATEGORIES.len() == PRECISION_WORST_LOSS as usize + 1);
/// The certainty scale, worst to best.
const CERTAINTY_CATEGORIES: [&str; 4] = ["very_low", "low", "moderate", "high"];
/// The paper-level retraction scale, worst to best (design 2026-12-08,
/// §5.5); *unchecked* is a gap, never a category.
pub const RETRACTION_CATEGORIES: [&str; 3] = ["retracted", "concern", "clear"];
/// The key of the retraction axis.
pub const RETRACTION_KEY: &str = "retraction";
/// The key of the transparency axis (design 2026-12-09, §6).
pub const TRANSPARENCY_KEY: &str = "transparency";
/// The judgements that leave a PRISMA section's denominator.
const PRISMA_LEFT_OUT: [&str; 2] = ["not_applicable", "reported_elsewhere"];
/// The judgement that leaves the transparency axis's denominator. bmlib
/// refuses `reported_elsewhere` in a transparency reply, so a stored one is
/// damage and reads as [`AxisValue::Unreadable`].
const TRANSPARENCY_LEFT_OUT: [&str; 1] = ["not_applicable"];
/// The key of the overall risk-of-bias axis.
const OVERALL_KEY: &str = "overall";
/// The key of the precision axis.
const PRECISION_KEY: &str = "precision";
/// The key of the certainty axis.
const CERTAINTY_KEY: &str = "certainty";

/// How an axis's values are placed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AxisScale {
    /// Fixed categories, worst first; category *i* of *n* sits at (*i*+1)/*n*.
    Categories {
        /// The category names, worst first.
        categories: Vec<String>,
    },
    /// A share from 0 to 1, drawn at its own value.
    Share,
}

/// One axis of a radar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AxisSpec {
    /// The axis's key (`D1`, `overall`, a PRISMA section's wire string, …).
    pub key: String,
    /// How its values are placed.
    pub scale: AxisScale,
}

/// One shape's value on one axis.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AxisValue {
    /// A category and where it is drawn (radius 0 to 1).
    Category {
        /// The category's name; precision's may lie beyond its scale (`-3`).
        value: String,
        /// The radius, (*i*+1)/*n* (a precision loss beyond the scale sits
        /// at the worst position).
        position: f64,
    },
    /// A share of items reported.
    Share {
        /// 0 to 1.
        share: f64,
    },
    /// Nothing assessed it: no point, and the polygon breaks here.
    NotAssessed,
    /// A stored value the axis's scale does not know (damaged data, or a
    /// bmlib value this version does not know): a gap like
    /// [`AxisValue::NotAssessed`], but the table names the value (#186).
    Unreadable {
        /// The value as it was stored.
        value: String,
    },
}

/// Where a shape comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShapeSource {
    /// The reviewer's own appraisal.
    Reference,
    /// A model's run.
    Run {
        /// The run's id.
        run_id: i64,
        /// The `provider:model` that ran it.
        model: String,
        /// Whether it was made under earlier rules.
        earlier_rules: bool,
        /// Whether the run is complete.
        complete: bool,
    },
}

/// One polygon.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewShape {
    /// Where it comes from.
    pub source: ShapeSource,
    /// `values[i]` is the radar's `axes[i]`'s.
    pub values: Vec<AxisValue>,
}

/// The tab a radar's own axes belong to (all but the two paper-level ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RadarTab {
    /// Evidence weight (a trial).
    Evidence,
    /// PRISMA (a review).
    Prisma,
}

/// The outcome a trial radar is for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RadarOutcome {
    /// The outcome as named.
    pub name: String,
    /// When it was measured.
    pub timepoint: Option<String>,
}

/// One radar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewRadar {
    /// The tab owning its axes.
    pub tab: RadarTab,
    /// The outcome, for a trial radar.
    pub outcome: Option<RadarOutcome>,
    /// Its axes.
    pub axes: Vec<AxisSpec>,
    /// Its shapes.
    pub shapes: Vec<OverviewShape>,
}

/// An outcome's name and timepoint, normalised (§4.3); equal keys are the
/// same outcome. Fields are private so a key only comes from [`outcome_key`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutcomeKey {
    name: String,
    timepoint: Option<String>,
}

/// The symbols an outcome's name keeps, each as a word of its own: they tell
/// apart outcomes such as *HbA1c <7%* and *HbA1c ≥7%*, or *CD4+* and *CD4−*.
const OUTCOME_SYMBOLS: [char; 9] = ['<', '>', '≤', '≥', '=', '+', '−', '±', '%'];

/// NFKC, lower case, each of [`OUTCOME_SYMBOLS`] a word of its own, every
/// other non-alphanumeric character a space, whitespace runs collapsed,
/// trimmed.
fn normalise(text: &str) -> String {
    let mut spaced = String::new();
    for c in text.nfkc().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            spaced.push(c);
        } else if OUTCOME_SYMBOLS.contains(&c) {
            spaced.extend([' ', c, ' ']);
        } else {
            spaced.push(' ');
        }
    }
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The matching key of an outcome (§4.3). A blank timepoint is absent, so two
/// absent timepoints are equal.
pub fn outcome_key(name: &str, timepoint: Option<&str>) -> OutcomeKey {
    OutcomeKey {
        name: normalise(name),
        timepoint: timepoint.map(normalise).filter(|t| !t.is_empty()),
    }
}

/// The radius of category `index_from_worst` of `count`: (*i*+1)/*n*, so the
/// worst category is still off the centre (§4.2).
pub fn category_position(index_from_worst: usize, count: usize) -> f64 {
    (index_from_worst + 1) as f64 / count as f64
}

/// A category scale with the categories `names`, listed from worst to best
/// as the radar places them (§4.2).
fn categories(names: &[&str]) -> AxisScale {
    AxisScale::Categories {
        categories: names.iter().map(|s| s.to_string()).collect(),
    }
}

/// An axis named `key` (the wire key the frontend labels, such as `D1`)
/// on the scale `scale`.
fn axis(key: &str, scale: AxisScale) -> AxisSpec {
    AxisSpec {
        key: key.into(),
        scale,
    }
}

/// The axes of a trial radar: D1 to D5, overall, precision, certainty.
pub fn trial_axes() -> Vec<AxisSpec> {
    let mut axes: Vec<_> = Domain::ALL
        .into_iter()
        .map(|d| axis(domain_name(d), categories(&RISK_CATEGORIES)))
        .collect();
    axes.push(axis(OVERALL_KEY, categories(&RISK_CATEGORIES)));
    axes.push(axis(PRECISION_KEY, categories(&PRECISION_CATEGORIES)));
    axes.push(axis(CERTAINTY_KEY, categories(&CERTAINTY_CATEGORIES)));
    axes
}

/// The paper-level retraction axis, last on every radar of a paper (design
/// 2026-12-08, §5.5).
pub fn retraction_axis() -> AxisSpec {
    axis(RETRACTION_KEY, categories(&RETRACTION_CATEGORIES))
}

/// The paper-level transparency axis, beside the retraction axis on every
/// radar of a paper (design 2026-12-09, §6): disclosure completeness, a
/// share. Unlike retraction, each shape has its own value
/// ([`transparency_value`] of its model's run).
pub fn transparency_axis() -> AxisSpec {
    axis(TRANSPARENCY_KEY, AxisScale::Share)
}

/// The checklist's sections, in checklist order, each once.
fn sections() -> Vec<ChecklistSection> {
    let mut out: Vec<ChecklistSection> = Vec::new();
    for item in CHECKLIST.iter() {
        if !out.contains(&item.section) {
            out.push(item.section);
        }
    }
    out
}

/// The axes of a review radar: one share per checklist section.
pub fn prisma_axes() -> Vec<AxisSpec> {
    sections()
        .into_iter()
        .map(|s| axis(s.as_str(), AxisScale::Share))
        .collect()
}

/// `name` as a place on `scale_names`; a gap when there is none, and
/// [`AxisValue::Unreadable`] (logged) when it is not on the scale.
fn category(scale_names: &[&str], name: Option<&str>) -> AxisValue {
    let Some(name) = name else {
        return AxisValue::NotAssessed;
    };
    match scale_names.iter().position(|c| *c == name) {
        Some(i) => AxisValue::Category {
            value: name.into(),
            position: category_position(i, scale_names.len()),
        },
        None => {
            log::warn!(
                "overview: {name:?} is not on the scale {scale_names:?}; shown as unreadable"
            );
            AxisValue::Unreadable { value: name.into() }
        }
    }
}

/// The precision axis: the levels the ladder lost to imprecision (§4.2).
fn precision(steps: &[LadderStepView]) -> AxisValue {
    let loss: u32 = steps
        .iter()
        .filter(|s| PRECISION_REASONS.contains(&s.reason.as_str()))
        .map(|s| u32::from(s.levels))
        .sum();
    let worst = u32::from(PRECISION_WORST_LOSS);
    if loss > worst {
        log::debug!("overview: {loss} levels lost to imprecision, drawn at the worst position");
    }
    let count = PRECISION_CATEGORIES.len();
    AxisValue::Category {
        value: if loss == 0 {
            "0".into()
        } else {
            format!("-{loss}")
        },
        position: category_position(count - 1 - loss.min(worst) as usize, count),
    }
}

/// A trial radar's values from the pieces: D1 to D5, overall, the ladder.
fn trial_values(
    domains: [Option<&str>; 5],
    overall: Option<&str>,
    ladder_level: Option<&str>,
    steps: Option<&[LadderStepView]>,
) -> Vec<AxisValue> {
    let mut v: Vec<_> = domains
        .iter()
        .map(|j| category(&RISK_CATEGORIES, *j))
        .collect();
    v.push(category(&RISK_CATEGORIES, overall));
    v.push(steps.map_or(AxisValue::NotAssessed, precision));
    v.push(category(&CERTAINTY_CATEGORIES, ladder_level));
    v
}

/// The values of a model's run for one of its outcomes, in [`trial_axes`]
/// order. A pending or failed step has no judgement and so is a gap.
pub fn run_values(run: &EvidenceRunView, outcome: &OutcomeView) -> Vec<AxisValue> {
    let judged = |d: Domain| -> Option<&str> {
        let name = domain_name(d);
        let view = if d == Domain::D1 {
            run.study.as_ref()
        } else {
            outcome.domains.iter().find(|v| v.domain == name)
        };
        view.and_then(|v| v.judgement.as_deref())
    };
    let ds = Domain::ALL.map(judged);
    trial_values(
        ds,
        outcome.overall.as_deref(),
        outcome.ladder.as_ref().map(|l| l.level.as_str()),
        outcome.ladder.as_ref().map(|l| l.steps.as_slice()),
    )
}

/// A RoB 2 judgement as the wire names it, which is also its category on a
/// risk axis (`low`, `some_concerns`, `high`).
fn judgement_wire(j: Judgement) -> &'static str {
    match j {
        Judgement::Low => "low",
        Judgement::SomeConcerns => "some_concerns",
        Judgement::High => "high",
    }
}

/// The values of the reviewer's appraisal, in version `version`, for the
/// confirmed outcome `outcome`: a reader's override wins over the derived
/// verdict.
///
/// # Errors
///
/// Why the outcome's stored ladder cannot be read (half stored, or steps
/// that do not parse), as the Evidence tab says it (`stored_ladder`).
pub fn appraisal_values(version: &StoredVersion, outcome: usize) -> Result<Vec<AxisValue>, String> {
    let judged = |d: Domain| -> Option<&'static str> {
        let want = (d != Domain::D1).then_some(outcome);
        version
            .domains
            .iter()
            .find(|r| r.domain == d && r.outcome == want)
            .and_then(|r| effective(r.derived, r.override_))
            .map(judgement_wire)
    };
    let ds = Domain::ALL.map(judged);
    let row = version.overalls.iter().find(|o| o.outcome == outcome);
    let overall = row
        .and_then(|o| effective(o.derived, o.override_))
        .map(judgement_wire);
    let ladder = row
        .map(|o| stored_ladder(version.id, o))
        .transpose()
        .map_err(|e| e.to_string())?
        .flatten();
    Ok(trial_values(
        ds,
        overall,
        ladder.as_ref().map(|l| l.level.as_str()),
        ladder.as_ref().map(|l| l.steps.as_slice()),
    ))
}

/// The share of `judgements` reported (§4.2): `reported` 1,
/// `partly_reported` [`PARTLY_REPORTED_CREDIT`], `not_reported` 0, over the
/// applicable ones; a judgement in `left_out` leaves the denominator. One
/// not made (`None`), or no applicable one, is a gap. A word the share does
/// not know is [`AxisValue::Unreadable`], naming the first (logged as
/// `what`'s), even when another judgement is not made.
fn share<'a>(
    judgements: impl Iterator<Item = Option<&'a str>>,
    left_out: &[&str],
    what: &str,
) -> AxisValue {
    let mut credit = 0.0;
    let mut applicable = 0usize;
    let mut unassessed = false;
    let mut unknown: Option<&str> = None;
    for judgement in judgements {
        match judgement {
            Some("reported") => credit += 1.0,
            Some("partly_reported") => credit += PARTLY_REPORTED_CREDIT,
            Some("not_reported") => {}
            Some(j) if left_out.contains(&j) => continue,
            Some(other) => {
                log::warn!("overview: unknown {what} judgement {other:?}; shown as unreadable");
                unknown.get_or_insert(other);
            }
            None => unassessed = true,
        }
        applicable += 1;
    }
    // Scan every judgement first, so one not made never hides an unknown one.
    if let Some(other) = unknown {
        AxisValue::Unreadable {
            value: other.into(),
        }
    } else if unassessed || applicable == 0 {
        AxisValue::NotAssessed
    } else {
        AxisValue::Share {
            share: credit / applicable as f64,
        }
    }
}

/// The values of a PRISMA run, in [`prisma_axes`] order: per section the
/// share of applicable items reported (§4.2). A section with no applicable
/// item, or with an item not assessed, is a gap; one with a judgement the
/// share does not know is [`AxisValue::Unreadable`], naming the first, even
/// when another item is not assessed.
pub fn prisma_values(run: &PrismaRunView) -> Vec<AxisValue> {
    sections()
        .into_iter()
        .map(|section| {
            let items = run.items.iter().filter(|i| i.section == section.as_str());
            share(
                items.map(|i| i.judgement.as_deref()),
                &PRISMA_LEFT_OUT,
                "PRISMA",
            )
        })
        .collect()
}

/// A transparency run's value on the transparency axis (design 2026-12-09,
/// §6): disclosure completeness, the share of its applicable statements
/// shown as reported. A run not complete (failed, stopped, going) is a gap,
/// never a share of the statements answered so far; a judgement the share
/// does not know is [`AxisValue::Unreadable`].
pub fn transparency_value(run: &TransparencyRunView) -> AxisValue {
    if run.status != TransparencyStatus::Complete {
        return AxisValue::NotAssessed;
    }
    share(
        run.statements.iter().map(|s| s.judgement.as_deref()),
        &TRANSPARENCY_LEFT_OUT,
        "transparency",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appraisal_rows::{ReaderDomain, ReaderOverall, StoredVersion};
    use crate::evidence_store::{RunStatus, StepStatus};
    use crate::evidence_view::{
        DomainView, EvidenceRunView, LadderStepView, LadderView, OutcomeView, QuotesView,
    };
    use crate::prisma_view::{KeyGapsView, PrismaItemView, PrismaRunView};
    use crate::transparency_store::RunStatus as TransparencyStatus;
    use crate::transparency_view::{StatementView, TransparencyRunView};
    use bmlib::quality::transparency_models::Statement;
    use bmlib::quality::Domain;

    /// No quotes.
    fn quotes() -> QuotesView {
        QuotesView {
            citations: vec![],
            quotes_not_found: vec![],
            quotes_contradicted: vec![],
            quotes_dropped: 0,
        }
    }

    /// Domain step `name`, done with `judgement`, or pending without one.
    fn domain(name: &str, judgement: Option<&str>) -> DomainView {
        DomainView {
            domain: name.into(),
            name: name.into(),
            status: if judgement.is_some() {
                StepStatus::Done
            } else {
                StepStatus::Pending
            },
            error: None,
            judgement: judgement.map(String::from),
            condensed: false,
            answers: vec![],
            ignored: vec![],
            facts: None,
            measurements: vec![],
            analysis: None,
        }
    }

    /// A ladder step for `reason` costing `levels`.
    fn step(reason: &str, levels: u8) -> LadderStepView {
        LadderStepView {
            reason: reason.into(),
            judgement: None,
            n: None,
            threshold: None,
            levels,
        }
    }

    /// A ladder ending at `level` through `steps`.
    fn ladder(level: &str, steps: Vec<LadderStepView>) -> LadderView {
        LadderView {
            start: "high".into(),
            level: level.into(),
            weight: 0.5,
            steps,
        }
    }

    /// Outcome 0 with D2 to D5 `domains`, `overall` and `ladder`.
    fn outcome(
        domains: Vec<DomainView>,
        overall: Option<&str>,
        ladder: Option<LadderView>,
    ) -> OutcomeView {
        OutcomeView {
            index: 0,
            name: "o".into(),
            timepoint: None,
            result: None,
            result_error: None,
            quotes: quotes(),
            domains,
            escalation: None,
            escalation_error: None,
            overall: overall.map(String::from),
            ladder,
            ladder_error: None,
            second_look_failures: vec![],
        }
    }

    /// A complete run of model `m` with D1 `study` and `outcomes`.
    fn run(study: Option<DomainView>, outcomes: Vec<OutcomeView>) -> EvidenceRunView {
        EvidenceRunView {
            id: 1,
            canonical_id: 1,
            model: "m".into(),
            created_at: String::new(),
            first_shown_at: None,
            status: RunStatus::Complete,
            kind: None,
            earlier_rules: false,
            too_long: false,
            condensed: false,
            design: None,
            outcomes,
            study,
            assessed_outcomes: 0,
            paper_weight: None,
            failed_steps: vec![],
            has_rob2_result: true,
        }
    }

    /// Category `value` at radius `position`.
    fn cat(value: &str, position: f64) -> AxisValue {
        AxisValue::Category {
            value: value.into(),
            position,
        }
    }

    /// Case, NFKC, punctuation and spacing do not matter; symbols that change
    /// the meaning, and the timepoint, do.
    #[test]
    fn outcome_keys() {
        assert_eq!(
            outcome_key("HbA1c, change", Some("12 Weeks")),
            outcome_key("hba1c change", Some("12 weeks"))
        );
        assert_eq!(outcome_key("ﬁbrosis", None), outcome_key("fibrosis", None));
        // A paper read from JATS prints the subscript (bmlib #952); a model may not.
        assert_eq!(outcome_key("HbA₁c", None), outcome_key("HbA1c", None));
        assert_ne!(outcome_key("IL-6", None), outcome_key("IL-β", None));
        assert_eq!(outcome_key("x", None), outcome_key("x", Some("  ")));
        assert_ne!(outcome_key("x", None), outcome_key("x", Some("6 months")));
        assert_ne!(
            outcome_key("HbA1c <7%", None),
            outcome_key("HbA1c ≥7%", None)
        );
        assert_ne!(
            outcome_key("CD4+ count", None),
            outcome_key("CD4− count", None)
        );
        assert_eq!(
            outcome_key("HbA1c<7 %", None),
            outcome_key("hba1c < 7%", None)
        );
    }

    /// Category *i* of *n* sits at (*i*+1)/*n*.
    #[test]
    fn positions() {
        assert_eq!(category_position(0, 3), 1.0 / 3.0);
        assert_eq!(category_position(2, 3), 1.0);
        assert_eq!(category_position(0, 4), 0.25);
    }

    /// The trial axes are D1..D5, overall, precision, certainty; the review
    /// axes are the checklist's seven sections in order; the paper-level
    /// axes are transparency (a share), then retraction.
    #[test]
    fn axes_are_in_order() {
        let keys: Vec<_> = trial_axes().into_iter().map(|a| a.key).collect();
        assert_eq!(
            keys,
            [
                "D1",
                "D2",
                "D3",
                "D4",
                "D5",
                "overall",
                "precision",
                "certainty"
            ]
        );
        let keys: Vec<_> = prisma_axes().into_iter().map(|a| a.key).collect();
        assert_eq!(keys.first().map(String::as_str), Some("title"));
        assert_eq!(keys.last().map(String::as_str), Some("other_information"));
        assert_eq!(keys.len(), 7);
        let paper_level = [transparency_axis(), retraction_axis()];
        assert_eq!(paper_level[0].key, "transparency");
        assert_eq!(paper_level[0].scale, AxisScale::Share);
        assert_eq!(paper_level[1].key, "retraction");
    }

    /// A pending domain, and a missing overall or ladder, is a gap.
    #[test]
    fn pending_domains_are_gaps() {
        let r = run(
            Some(domain("D1", Some("some_concerns"))),
            vec![outcome(
                vec![
                    domain("D2", Some("low")),
                    domain("D3", None),
                    domain("D4", None),
                    domain("D5", None),
                ],
                None,
                None,
            )],
        );
        let v = run_values(&r, &r.outcomes[0]);
        assert_eq!(v.len(), 8);
        assert_eq!(v[0], cat("some_concerns", 2.0 / 3.0));
        assert_eq!(v[1], cat("low", 1.0));
        assert_eq!(v[2], AxisValue::NotAssessed);
        assert_eq!(v[5], AxisValue::NotAssessed);
        assert_eq!(v[6], AxisValue::NotAssessed);
        assert_eq!(v[7], AxisValue::NotAssessed);
    }

    /// Precision counts only the imprecision reasons' levels; a loss past the
    /// scale keeps its value at the worst position.
    #[test]
    fn precision_counts_only_imprecision() {
        let mk = |steps| {
            let r = run(
                None,
                vec![outcome(
                    vec![],
                    Some("low"),
                    Some(ladder("moderate", steps)),
                )],
            );
            run_values(&r, &r.outcomes[0])
        };
        let v = mk(vec![
            step("risk_of_bias", 1),
            step("crosses_no_effect", 1),
            step("sample_size_unknown", 0),
        ]);
        assert_eq!(v[6], cat("-1", 2.0 / 3.0));
        assert_eq!(v[7], cat("moderate", 0.75));
        assert_eq!(v[5], cat("low", 1.0));
        let v = mk(vec![step("small_trial", 2), step("no_interval", 1)]);
        assert_eq!(v[6], cat("-3", 1.0 / 3.0));
        let v = mk(vec![step("risk_of_bias", 1)]);
        assert_eq!(v[6], cat("0", 1.0));
    }

    /// A judgement by name: `low`, `high`, anything else some concerns.
    fn j(name: &str) -> bmlib::quality::Judgement {
        use bmlib::quality::Judgement as J;
        match name {
            "low" => J::Low,
            "high" => J::High,
            _ => J::SomeConcerns,
        }
    }

    /// A reader's domain row: `domain` for `outcome` (`None`: D1), derived
    /// `derived`, overridden `over`.
    fn row(
        domain: Domain,
        outcome: Option<usize>,
        derived: &str,
        over: Option<&str>,
    ) -> ReaderDomain {
        ReaderDomain {
            domain,
            outcome,
            derived: Some(j(derived)),
            override_: over.map(j),
            note: None,
        }
    }

    /// Outcome `outcome`'s overall row, derived `derived`, its ladder stored
    /// whole: level `low`, one `no_interval` step of one level.
    fn overall(outcome: usize, derived: &str) -> ReaderOverall {
        ReaderOverall {
            outcome,
            escalate: None,
            derived: Some(j(derived)),
            override_: None,
            ladder_start: Some("high".into()),
            ladder_level: Some("low".into()),
            ladder_weight: Some(0.5),
            ladder_error: None,
            ladder_steps_json: Some(r#"[{"reason":"no_interval","judgement":null,"n":null,"threshold":null,"levels":1}]"#.into()),
        }
    }

    /// Version `number` holding `domains` and `overalls`.
    fn version(
        number: u32,
        domains: Vec<ReaderDomain>,
        overalls: Vec<ReaderOverall>,
    ) -> StoredVersion {
        StoredVersion {
            id: number as i64,
            number,
            algorithm_version: String::new(),
            ladder_version: String::new(),
            earlier_rules: false,
            created_at: String::new(),
            frozen_at: None,
            closed_at: None,
            answers: vec![],
            domains,
            overalls,
        }
    }

    /// An override wins over the derived verdict, in the version given; D1
    /// with no row is a gap; the stored ladder gives precision and certainty.
    #[test]
    fn appraisal_uses_overrides_and_the_given_version() {
        let mk = |over| {
            version(
                0,
                vec![row(Domain::D2, Some(0), "high", over)],
                vec![overall(0, "high")],
            )
        };
        assert_eq!(
            appraisal_values(&mk(Some("low")), 0).unwrap()[1],
            cat("low", 1.0)
        );
        let v = appraisal_values(&mk(None), 0).unwrap();
        assert_eq!(v[1], cat("high", 1.0 / 3.0));
        assert_eq!(v[0], AxisValue::NotAssessed);
        assert_eq!(v[5], cat("high", 1.0 / 3.0));
        assert_eq!(v[6], cat("-1", 2.0 / 3.0));
        assert_eq!(v[7], cat("low", 0.5));
    }

    /// D1 is shared by every outcome; D2 to D5 and the overall are the
    /// outcome's own.
    #[test]
    fn appraisal_reads_each_outcomes_own_rows() {
        let v = version(
            0,
            vec![
                row(Domain::D1, None, "low", None),
                row(Domain::D2, Some(0), "low", None),
                row(Domain::D2, Some(1), "high", None),
            ],
            vec![overall(0, "low"), overall(1, "some_concerns")],
        );
        let second = appraisal_values(&v, 1).unwrap();
        assert_eq!(second[0], cat("low", 1.0));
        assert_eq!(second[1], cat("high", 1.0 / 3.0));
        assert_eq!(second[5], cat("some_concerns", 2.0 / 3.0));
        assert_eq!(appraisal_values(&v, 0).unwrap()[1], cat("low", 1.0));
    }

    /// A stored ladder whose steps do not parse, or that is half stored, is
    /// damage reported as the Evidence tab reports it, never a quiet gap.
    #[test]
    fn a_damaged_stored_ladder_is_an_error() {
        let mut bad = overall(0, "low");
        bad.ladder_steps_json = Some("not json".into());
        let e = appraisal_values(&version(3, vec![], vec![bad]), 0).unwrap_err();
        assert!(
            e.contains("appraisal version 3") && e.contains("not readable"),
            "{e}"
        );
        let mut half = overall(0, "low");
        half.ladder_weight = None;
        let e = appraisal_values(&version(3, vec![], vec![half]), 0).unwrap_err();
        assert!(e.contains("half stored"), "{e}");
    }

    /// A value the scale does not know is never a point, and never reads as
    /// *Not assessed* (#186): an unknown domain or overall judgement, an
    /// unknown certainty level, and a section holding an unknown PRISMA
    /// judgement (wherever its items not assessed stand) are each
    /// [`AxisValue::Unreadable`], naming the value.
    #[test]
    fn values_off_the_scale_are_unreadable() {
        let unreadable = |v: &str| AxisValue::Unreadable { value: v.into() };
        let r = run(
            Some(domain("D1", Some("unclear"))),
            vec![outcome(vec![], None, None)],
        );
        let v = run_values(&r, &r.outcomes[0]);
        assert_eq!(v[0], unreadable("unclear"));
        assert_eq!(v[1], AxisValue::NotAssessed);
        assert_eq!(
            trial_values([None; 5], None, Some("certain"), None)[7],
            unreadable("certain")
        );
        assert_eq!(
            trial_values([None; 5], Some("unclear"), None, None)[5],
            unreadable("unclear")
        );
        let p = prisma_run(vec![
            item("title", Some("reported")),
            item("title", Some("maybe")),
        ]);
        assert_eq!(prisma_values(&p)[0], unreadable("maybe"));
        // An item not assessed does not hide it, in either order.
        let p = prisma_run(vec![item("title", None), item("title", Some("maybe"))]);
        assert_eq!(prisma_values(&p)[0], unreadable("maybe"));
        let p = prisma_run(vec![item("title", Some("maybe")), item("title", None)]);
        assert_eq!(prisma_values(&p)[0], unreadable("maybe"));
    }

    /// An off-scale certainty level stored in the reviewer's own appraisal is
    /// unreadable on the reference shape, not an error that withholds it.
    #[test]
    fn an_off_scale_stored_level_is_unreadable() {
        let mut odd = overall(0, "low");
        odd.ladder_level = Some("certain".into());
        let v = appraisal_values(&version(3, vec![], vec![odd]), 0).unwrap();
        assert_eq!(
            v[7],
            AxisValue::Unreadable {
                value: "certain".into()
            }
        );
    }

    /// A complete PRISMA run of model `m` holding `items`.
    fn prisma_run(items: Vec<PrismaItemView>) -> PrismaRunView {
        PrismaRunView {
            id: 1,
            canonical_id: 1,
            model: "m".into(),
            created_at: String::new(),
            forced: false,
            status: RunStatus::Complete,
            suitability: None,
            items,
            sections: vec![],
            key_gaps: KeyGapsView {
                items: vec![],
                gaps: 0,
                elsewhere: 0,
                total: 0,
                complete: true,
            },
            failed_parts: vec![],
            left_out: vec![],
            halved: vec![],
            unasked: vec![],
            notes: vec![],
        }
    }

    /// An item of `section` judged `j`, or not assessed.
    fn item(section: &str, j: Option<&str>) -> PrismaItemView {
        PrismaItemView {
            id: String::new(),
            section: section.into(),
            name: String::new(),
            key: false,
            judgement: j.map(String::from),
            model_judgement: None,
            unbacked: false,
            condensed: false,
            rechecked: false,
            recheck_condensed: false,
            first_judgement: None,
            explanation: None,
            citations: vec![],
            quotes_not_found: vec![],
            quotes_contradicted: vec![],
            quotes_dropped: 0,
        }
    }

    /// A section's share counts reported 1 and partly ½ over the applicable
    /// items; an unanswered item, or no applicable one, makes it a gap.
    #[test]
    fn prisma_shares() {
        let mut items: Vec<_> = [
            "reported",
            "partly_reported",
            "not_reported",
            "not_applicable",
        ]
        .iter()
        .map(|j| item("title", Some(j)))
        .collect();
        items.push(item("abstract", None));
        items.push(item("methods", Some("not_applicable")));
        items.push(item("results", Some("reported_elsewhere")));
        items.push(item("discussion", Some("reported")));
        let r = prisma_run(items);
        let v = prisma_values(&r);
        assert_eq!(v.len(), 7);
        assert_eq!(v[0], AxisValue::Share { share: 0.5 });
        assert_eq!(v[1], AxisValue::NotAssessed);
        assert_eq!(v[2], AxisValue::NotAssessed); // no items
        assert_eq!(v[3], AxisValue::NotAssessed);
        assert_eq!(v[4], AxisValue::NotAssessed);
        assert_eq!(v[5], AxisValue::Share { share: 1.0 });
    }

    /// A transparency run of model `m` at `status`, its five statements
    /// judged `judgements` in [`Statement::ALL`] order.
    fn transparency_run(
        status: TransparencyStatus,
        judgements: [Option<&str>; 5],
    ) -> TransparencyRunView {
        let statements = Statement::ALL
            .iter()
            .zip(judgements)
            .map(|(s, j)| StatementView {
                statement: s.as_str().into(),
                judgement: j.map(String::from),
                model_judgement: j.map(String::from),
                unbacked: false,
                explanation: None,
                data_level: None,
                condensed: false,
                rechecked: false,
                first_judgement: None,
                recheck_owed: false,
                quotes: quotes(),
            })
            .collect();
        TransparencyRunView {
            id: 1,
            canonical_id: 1,
            model: "m".into(),
            created_at: String::new(),
            status,
            earlier_rules: false,
            condensed_from_chars: None,
            statements,
            funders: vec![],
            conflicts: vec![],
            registry_ids: vec![],
            refused_ids: vec![],
            found_ids: vec![],
            industry_ties: vec![],
            failed_steps: vec![],
        }
    }

    /// Disclosure completeness (design 2026-12-09, §6): reported 1 and partly
    /// ½ over the applicable statements. A run not complete, or a statement
    /// with no judgement, is a gap; a word the scale does not know is
    /// unreadable, and so is `reported_elsewhere`, which no transparency
    /// reply may hold.
    #[test]
    fn transparency_shares() {
        use TransparencyStatus::{Complete, Incomplete};
        let all = [
            Some("reported"),
            Some("partly_reported"),
            Some("not_reported"),
            Some("reported"),
            Some("not_applicable"),
        ];
        assert_eq!(
            transparency_value(&transparency_run(Complete, all)),
            AxisValue::Share { share: 0.625 }
        );
        assert_eq!(
            transparency_value(&transparency_run(Incomplete, all)),
            AxisValue::NotAssessed
        );
        let mut one = all;
        one[2] = None;
        assert_eq!(
            transparency_value(&transparency_run(Complete, one)),
            AxisValue::NotAssessed
        );
        for odd in ["reported_elsewhere", "maybe"] {
            one[2] = Some(odd);
            assert_eq!(
                transparency_value(&transparency_run(Complete, one)),
                AxisValue::Unreadable { value: odd.into() }
            );
        }
    }
}
