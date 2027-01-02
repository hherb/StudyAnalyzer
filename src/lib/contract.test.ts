// Reads the JSON contract Rust pins (`src-tauri/src/contract.rs`) through the TS types,
// and checks the argument keys `api.ts` sends against it.
import { describe, expect, test, vi } from "vitest";
import fixture from "./fixtures/ipc_contract.json";
import * as api from "./api";
import apiSource from "./api.ts?raw";
import { LEFT_OUT_LABELS } from "./agreement";
import { EXPERTISE_LEVELS, exportNotice } from "./reviewers";
import { opensTab, TRANSPARENCY_KEY } from "./overview";
import {
  type AgreementConformance,
  type AgreementGroup,
  type AgreementItem,
  type AgreementLeftOut,
  type AgreementPaper,
  type AgreementRater,
  type AgreementReading,
  type AgreementReport,
  type AgreementRow,
  type AgreementTally,
  type AgreementView,
  APPRAISAL_STATES,
  ERROR_KINDS,
  KEY_SOURCES,
  MODES,
  PICO_PART_STATES,
  PICO_PARTS,
  PRISMA_JUDGEMENTS,
  PRISMA_NOT_ASSESSED,
  RUN_KINDS,
  RUN_STATUSES,
  STEP_STATUSES,
  SOURCE_KINDS,
  TURN_STATUSES,
  type AnswerEvent,
  type AppraisalEvent,
  type AppraisalSummary,
  type DamagedAppraisal,
  type AppraisalView,
  type CompareOutcomeView,
  type CompareRowView,
  type CompareView,
  type ConfirmedOutcomeView,
  type ConfirmedView,
  type DepartureView,
  type MachineView,
  type ProposalsView,
  type ProposedOutcomeView,
  type QuestionView,
  type ReaderDomainView,
  type ReaderOutcomeView,
  type VersionSummary,
  type VersionView,
  type AnalysisView,
  type AnswerView,
  type DesignView,
  type DomainView,
  type EscalationView,
  type EvidenceEvent,
  type EvidenceRunSummary,
  type EvidenceRunView,
  type EvidenceView,
  type ExportOutcome,
  type ImportedFile,
  type ImportOutcome,
  type Reviewer,
  type ReviewersView,
  type FactView,
  type LadderStepView,
  type LadderView,
  type MeasurementView,
  type NamedErrorView,
  type OutcomeView,
  type QuotesView,
  type ResultView,
  type PicoEvent,
  type PrismaEvent,
  type PrismaItemView,
  type PrismaCitationView,
  type PrismaSectionView,
  type PrismaSuitabilityView,
  type PrismaRunSummary,
  type PrismaRunView,
  type PrismaView,
  type ConflictView,
  type FoundIdView,
  type FunderView,
  type RegistryIdView,
  type StatementView,
  type TransparencyEvent,
  type TransparencyRunSummary,
  type TransparencyRunView,
  type TransparencyView,
  TRANSPARENCY_STATEMENTS,
  type KeyGapsView,
  type FailedPartView,
  type BlockView,
  type CitationView,
  type CommandError,
  type ConversationSummary,
  type ConversationView,
  type Decoded,
  type DownloadProgress,
  type EmbedderStatus,
  type FullTextStatus,
  type GrantedFile,
  type HandoffSummary,
  type Identifiers,
  type Interrupted,
  type Changed,
  type LibraryListing,
  type LibrarySettled,
  type ListedFile,
  type ListedPaper,
  type LibraryStatus,
  type PaperProblem,
  type PlaceCounts,
  type WaitingSource,
  type InterrogatorView,
  type LlmSettings,
  type OpenOutcome,
  type PaperSummary,
  type PaperView,
  type AxisSpec,
  type OverviewNote,
  type OverviewRadar,
  type OverviewShape,
  type OverviewTransparency,
  type RadarOutcome,
  type OverviewView,
  type RetractionEvidence,
  type RetractionView,
  type RetractionWatchStatus,
  type PicoExtractionView,
  type PicoPartView,
  type PicoRunSummary,
  type PicoRunView,
  type PicoView,
  type ProviderInfo,
  type SectionView,
  type SuitabilityView,
  type TurnView,
  type UnlocatedView,
  type Utf16Span,
} from "./api";
import { bannerText, groupBlocks, sliceSpan, splitCells } from "./paper";

/** `true` only when A and B have exactly the same keys. */
type SameKeys<A, B> = [keyof A] extends [keyof B] ? ([keyof B] extends [keyof A] ? true : false) : false;
/** T with its string literals widened to `string`, as a JSON import types them. */
type Widen<T> = T extends string ? string : T extends object ? { [K in keyof T]: Widen<T[K]> } : T;
/** One section of the fixture's paper view. */
type Section = (typeof fixture.paper_view.sections)[number];
/** One outcome of the fixture's assessed evidence run. */
type Outcome = (typeof fixture.evidence_run_assessed.outcomes)[number];
/** The fixture's saved appraisal, every optional part of it set. */
type Saved = typeof fixture.appraisal_saved;
/** The fixture's agreement report. */
type Agreed = typeof fixture.agreement_report.report;
/** One confirmed outcome of the saved appraisal's version. */
type ReaderOutcome = Saved["version"]["outcomes"][number];
/** One section of the fixture's bare paper view, whose optional fields are null (no title, heading or decoding). */
type BareSection = (typeof fixture.paper_view_bare.sections)[number];
// Checked by `check:web`, not by vitest (which strips types): a field added,
// renamed or dropped on one side fails to compile.
const keysMatch: [
  SameKeys<typeof fixture.open_ready, Extract<OpenOutcome, { status: "ready" }>>,
  SameKeys<typeof fixture.open_needs_full_text, Extract<OpenOutcome, { status: "needs_full_text" }>>,
  SameKeys<typeof fixture.paper_summary, PaperSummary>,
  SameKeys<typeof fixture.paper_summary.identifiers, Identifiers>,
  SameKeys<typeof fixture.paper_view, PaperView>,
  SameKeys<typeof fixture.paper_view.title_span, Utf16Span>,
  SameKeys<typeof fixture.paper_view.full_text, FullTextStatus>,
  SameKeys<typeof fixture.paper_view.decoded, Decoded>,
  SameKeys<Section, SectionView>,
  SameKeys<Section["blocks"][number], BlockView>,
  SameKeys<(typeof fixture.command_errors)[number], CommandError>,
  SameKeys<typeof fixture.paper_view_bare, PaperView>,
  SameKeys<BareSection, SectionView>,
  SameKeys<typeof fixture.turn_view, TurnView>,
  SameKeys<(typeof fixture.turn_view.citations)[number], CitationView>,
  SameKeys<(typeof fixture.turn_view.unlocated)[number], UnlocatedView>,
  SameKeys<typeof fixture.turn_view_stopped, TurnView>,
  SameKeys<typeof fixture.turn_view_failed, TurnView>,
  SameKeys<typeof fixture.conversation_view, ConversationView>,
  SameKeys<typeof fixture.interrogator_view, InterrogatorView>,
  SameKeys<(typeof fixture.interrogator_view.earlier)[number], ConversationSummary>,
  SameKeys<typeof fixture.llm_settings, LlmSettings>,
  SameKeys<(typeof fixture.llm_settings.providers)[number], ProviderInfo>,
  SameKeys<typeof fixture.embedder_status, EmbedderStatus>,
  SameKeys<typeof fixture.granted_file, GrantedFile>,
  SameKeys<typeof fixture.interrupted_answer, Interrupted>,
  SameKeys<typeof fixture.interrupted_pico, Interrupted>,
  SameKeys<typeof fixture.handoff_summary, HandoffSummary>,
  SameKeys<typeof fixture.handoff_summary.identifiers, Identifiers>,
  SameKeys<typeof fixture.handoff_summary_refused, HandoffSummary>,
  SameKeys<typeof fixture.download_progress, DownloadProgress>,
  SameKeys<typeof fixture.answer_indexing, Extract<AnswerEvent, { kind: "indexing" }>>,
  SameKeys<typeof fixture.answer_delta, Extract<AnswerEvent, { kind: "delta" }>>,
  SameKeys<typeof fixture.answer_checking_model, Extract<AnswerEvent, { kind: "checking_model" }>>,
  SameKeys<typeof fixture.answer_waiting, Extract<AnswerEvent, { kind: "waiting" }>>,
  SameKeys<typeof fixture.pico_condensing, Extract<PicoEvent, { kind: "condensing" }>>,
  SameKeys<typeof fixture.pico_condensed, Extract<PicoEvent, { kind: "condensed" }>>,
  SameKeys<typeof fixture.pico_other, Extract<PicoEvent, { kind: "other" }>>,
  SameKeys<typeof fixture.pico_view, PicoView>,
  SameKeys<NonNullable<typeof fixture.pico_view.current>, PicoRunView>,
  SameKeys<NonNullable<typeof fixture.pico_view.current.extraction>, PicoExtractionView>,
  SameKeys<(typeof fixture.pico_view.current.extraction.parts)[number], PicoPartView>,
  SameKeys<NonNullable<typeof fixture.pico_view.current.suitability>, SuitabilityView>,
  SameKeys<(typeof fixture.pico_view.earlier)[number], PicoRunSummary>,
  SameKeys<typeof fixture.pico_run_not_suitable, PicoRunView>,
  SameKeys<typeof fixture.pico_run_forced, PicoRunView>,
  SameKeys<typeof fixture.pico_view_empty, PicoView>,
  SameKeys<typeof fixture.prisma_view, PrismaView>,
  SameKeys<NonNullable<typeof fixture.prisma_view.current>, PrismaRunView>,
  SameKeys<(typeof fixture.prisma_view.current.items)[number], PrismaItemView>,
  SameKeys<(typeof fixture.prisma_view.current.items)[number]["citations"][number], PrismaCitationView>,
  SameKeys<(typeof fixture.prisma_view.current.sections)[number], PrismaSectionView>,
  SameKeys<typeof fixture.prisma_view.current.key_gaps, KeyGapsView>,
  SameKeys<(typeof fixture.prisma_view.current.failed_parts)[number], FailedPartView>,
  SameKeys<NonNullable<typeof fixture.prisma_view.current.suitability>, PrismaSuitabilityView>,
  SameKeys<(typeof fixture.prisma_view.earlier)[number], PrismaRunSummary>,
  SameKeys<typeof fixture.prisma_run_incomplete, PrismaRunView>,
  SameKeys<typeof fixture.prisma_run_not_suitable, PrismaRunView>,
  SameKeys<typeof fixture.prisma_part, Extract<PrismaEvent, { kind: "part" }>>,
  SameKeys<typeof fixture.prisma_condensing, Extract<PrismaEvent, { kind: "condensing" }>>,
  SameKeys<typeof fixture.prisma_condensed, Extract<PrismaEvent, { kind: "condensed" }>>,
  SameKeys<typeof fixture.prisma_rechecking, Extract<PrismaEvent, { kind: "rechecking" }>>,
  SameKeys<typeof fixture.prisma_other, Extract<PrismaEvent, { kind: "other" }>>,
  SameKeys<typeof fixture.transparency_view, TransparencyView>,
  SameKeys<typeof fixture.transparency_run_rechecked, TransparencyRunView>,
  SameKeys<(typeof fixture.transparency_run_rechecked.statements)[number], StatementView>,
  SameKeys<(typeof fixture.transparency_run_rechecked.funders)[number], FunderView>,
  SameKeys<(typeof fixture.transparency_run_rechecked.conflicts)[number], ConflictView>,
  SameKeys<(typeof fixture.transparency_run_rechecked.registry_ids)[number], RegistryIdView>,
  SameKeys<(typeof fixture.transparency_view.earlier)[number], TransparencyRunSummary>,
  SameKeys<typeof fixture.transparency_found_id, FoundIdView>,
  SameKeys<typeof fixture.transparency_step, Extract<TransparencyEvent, { kind: "step" }>>,
  SameKeys<typeof fixture.transparency_condensing, Extract<TransparencyEvent, { kind: "condensing" }>>,
  SameKeys<typeof fixture.transparency_condensed, Extract<TransparencyEvent, { kind: "condensed" }>>,
  SameKeys<typeof fixture.transparency_other, Extract<TransparencyEvent, { kind: "other" }>>,
  SameKeys<typeof fixture.evidence_view, EvidenceView>,
  SameKeys<typeof fixture.reviewers_view, ReviewersView>,
  SameKeys<(typeof fixture.reviewers_view.reviewers)[number], Reviewer>,
  SameKeys<typeof fixture.export_nothing_new, Extract<ExportOutcome, { status: "nothing_new" }>>,
  SameKeys<typeof fixture.export_cancelled, Extract<ExportOutcome, { status: "cancelled" }>>,
  SameKeys<typeof fixture.export_written, Extract<ExportOutcome, { status: "written" }>>,
  SameKeys<typeof fixture.imported_file, ImportedFile>,
  SameKeys<typeof fixture.import_imported, Extract<ImportOutcome, { status: "imported" }>>,
  SameKeys<typeof fixture.import_already, Extract<ImportOutcome, { status: "already_imported" }>>,
  SameKeys<typeof fixture.import_not_imported, Extract<ImportOutcome, { status: "not_imported" }>>,
  SameKeys<typeof fixture.agreement_withheld, Extract<AgreementView, { status: "withheld" }>>,
  SameKeys<typeof fixture.agreement_notice, Extract<AgreementView, { status: "notice" }>>,
  SameKeys<typeof fixture.agreement_report, Extract<AgreementView, { status: "report" }>>,
  SameKeys<Agreed, AgreementReport>,
  SameKeys<Agreed["raters"][number], AgreementRater>,
  SameKeys<Agreed["papers"][number], AgreementPaper>,
  SameKeys<Agreed["items"][number], AgreementItem>,
  SameKeys<Agreed["groups"][number], AgreementGroup>,
  SameKeys<Agreed["groups"][number]["rows"][number], AgreementRow>,
  SameKeys<Agreed["groups"][number]["rows"][number]["tally"], AgreementTally>,
  SameKeys<Agreed["groups"][number]["rows"][number]["reading"], AgreementReading>,
  SameKeys<Agreed["conformance"][number], AgreementConformance>,
  SameKeys<Agreed["left_out"][number], AgreementLeftOut>,
  SameKeys<Agreed["left_out"][number]["outcome"], NonNullable<AgreementLeftOut["outcome"]>>,
  SameKeys<NonNullable<typeof fixture.evidence_view.current>, EvidenceRunView>,
  SameKeys<(typeof fixture.evidence_view.earlier)[number], EvidenceRunSummary>,
  SameKeys<typeof fixture.evidence_run_assessed, EvidenceRunView>,
  SameKeys<typeof fixture.evidence_run_not_covered, EvidenceRunView>,
  SameKeys<typeof fixture.evidence_run_no_primary_outcome, EvidenceRunView>,
  SameKeys<typeof fixture.evidence_run_assessed.design, DesignView>,
  SameKeys<typeof fixture.evidence_run_assessed.design.quotes, QuotesView>,
  SameKeys<typeof fixture.evidence_run_assessed.study, DomainView>,
  SameKeys<(typeof fixture.evidence_run_assessed.study.answers)[number], AnswerView>,
  SameKeys<(typeof fixture.evidence_run_assessed.failed_steps)[number], NamedErrorView>,
  SameKeys<Outcome, OutcomeView>,
  SameKeys<NonNullable<Outcome["result"]>, ResultView>,
  SameKeys<NonNullable<Outcome["escalation"]>, EscalationView>,
  SameKeys<NonNullable<Outcome["ladder"]>, LadderView>,
  SameKeys<NonNullable<Outcome["ladder"]>["steps"][number], LadderStepView>,
  SameKeys<Outcome["second_look_failures"][number], NamedErrorView>,
  SameKeys<Outcome["domains"][number], DomainView>,
  SameKeys<NonNullable<Outcome["domains"][number]["facts"]>[number], FactView>,
  SameKeys<Outcome["domains"][number]["measurements"][number], MeasurementView>,
  SameKeys<NonNullable<Outcome["domains"][number]["analysis"]>, AnalysisView>,
  SameKeys<typeof fixture.evidence_step, Extract<EvidenceEvent, { kind: "step" }>>,
  SameKeys<typeof fixture.evidence_step_planned, Extract<EvidenceEvent, { kind: "step" }>>,
  SameKeys<typeof fixture.evidence_condensing, Extract<EvidenceEvent, { kind: "condensing" }>>,
  SameKeys<typeof fixture.evidence_condensed, Extract<EvidenceEvent, { kind: "condensed" }>>,
  SameKeys<typeof fixture.evidence_other, Extract<EvidenceEvent, { kind: "other" }>>,
  SameKeys<NonNullable<typeof fixture.evidence_view.appraisal>, AppraisalSummary>,
  SameKeys<typeof fixture.damaged_appraisal, DamagedAppraisal>,
  SameKeys<typeof fixture.appraisal_confirming, AppraisalView>,
  SameKeys<typeof fixture.appraisal_answering, AppraisalView>,
  SameKeys<Saved, AppraisalView>,
  SameKeys<NonNullable<Saved["proposals"]>, ProposalsView>,
  SameKeys<NonNullable<Saved["proposals"]>["outcomes"][number], ProposedOutcomeView>,
  SameKeys<NonNullable<Saved["confirmed"]>, ConfirmedView>,
  SameKeys<NonNullable<Saved["confirmed"]>["outcomes"][number], ConfirmedOutcomeView>,
  SameKeys<Saved["versions"][number], VersionSummary>,
  SameKeys<Saved["version"], VersionView>,
  SameKeys<Saved["version"]["study"], ReaderDomainView>,
  SameKeys<Saved["version"]["study"]["questions"][number], QuestionView>,
  SameKeys<NonNullable<Saved["version"]["study"]["questions"][number]["mark"]>, Utf16Span>,
  SameKeys<NonNullable<Saved["version"]["study"]["departure"]>, DepartureView>,
  SameKeys<ReaderOutcome, ReaderOutcomeView>,
  SameKeys<NonNullable<ReaderOutcome["ladder"]>, LadderView>,
  SameKeys<Saved["machine"], MachineView>,
  SameKeys<NonNullable<Saved["machine"]["revealed"]>, EvidenceRunView>,
  SameKeys<Saved["machine"]["failed"][number], NamedErrorView>,
  SameKeys<Saved["machine"]["departures"][number], DepartureView>,
  SameKeys<NonNullable<Saved["compare"]>, CompareView>,
  SameKeys<NonNullable<Saved["compare"]>["outcomes"][number], CompareOutcomeView>,
  SameKeys<NonNullable<Saved["compare"]>["outcomes"][number]["questions"][number], CompareRowView>,
  SameKeys<typeof fixture.appraisal_event_progress, Extract<AppraisalEvent, { kind: "progress" }>>,
  SameKeys<typeof fixture.appraisal_event_unread, Extract<AppraisalEvent, { kind: "unread" }>>,
  SameKeys<typeof fixture.overview_view, OverviewView>,
  SameKeys<(typeof fixture.overview_view.radars)[number], OverviewRadar>,
  SameKeys<(typeof fixture.overview_view.radars)[number]["axes"][number], AxisSpec>,
  SameKeys<(typeof fixture.overview_view.radars)[number]["shapes"][number], OverviewShape>,
  SameKeys<NonNullable<(typeof fixture.overview_view.radars)[number]["outcome"]>, RadarOutcome>,
  SameKeys<typeof fixture.overview_view.retraction, RetractionView>,
  SameKeys<(typeof fixture.overview_view.transparency)[number], OverviewTransparency>,
  SameKeys<(typeof fixture.overview_view.transparency)[number]["run"], TransparencyRunView>,
  SameKeys<typeof fixture.retraction_watch_status, RetractionWatchStatus>,
  SameKeys<NonNullable<typeof fixture.overview_view.retraction.state.deciding>, RetractionEvidence>,
  SameKeys<typeof fixture.library_status, LibraryStatus>,
  SameKeys<typeof fixture.library_status.counts, PlaceCounts>,
  SameKeys<(typeof fixture.library_status.waiting)[number], WaitingSource>,
  SameKeys<(typeof fixture.library_status.elsewhere)[number], WaitingSource>,
  SameKeys<typeof fixture.library_status_empty, LibraryStatus>,
  SameKeys<typeof fixture.changed, Changed>,
  SameKeys<(typeof fixture.changed.failed)[number], PaperProblem>,
  SameKeys<typeof fixture.library_settled, LibrarySettled>,
  SameKeys<typeof fixture.library_listing, LibraryListing>,
  SameKeys<(typeof fixture.library_listing.papers)[number], ListedPaper>,
  SameKeys<(typeof fixture.library_listing.papers)[number]["files"][number], ListedFile>,
  SameKeys<typeof fixture.library_listing_empty, LibraryListing>,
] = [
  true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
  true, true, true, true, true, true,
  true, true,
  true, true, true,
  true, true, true, true, true,
  true, true, true,
  true, true, true, true, true, true, true, true, true, true, true, true,
  true, true,
];
// Also `check:web` only: a field whose type changed fails to compile. The tag
// values the JSON widens to `string` are pinned at run time below.
const valuesMatch: [
  Widen<OpenOutcome>,
  Widen<OpenOutcome>,
  Widen<PaperSummary>,
  Widen<PaperView>,
  Widen<PaperView>,
  Widen<CommandError>[],
  Widen<TurnView>,
  Widen<TurnView>,
  Widen<TurnView>,
  Widen<ConversationView>,
  Widen<InterrogatorView>,
  Widen<LlmSettings>,
  Widen<EmbedderStatus>,
  Widen<GrantedFile>,
  Widen<Interrupted>,
  Widen<Interrupted>,
  Widen<HandoffSummary>,
  Widen<HandoffSummary>,
  Widen<DownloadProgress>,
  Widen<AnswerEvent>,
  Widen<AnswerEvent>,
  Widen<AnswerEvent>,
  Widen<AnswerEvent>,
  Widen<PicoEvent>,
  Widen<PicoEvent>,
  Widen<PicoEvent>,
  Widen<PicoView>,
  Widen<PicoRunView>,
  Widen<PicoRunView>,
  Widen<PicoView>,
  Widen<PrismaView>,
  Widen<PrismaRunView>,
  Widen<PrismaRunView>,
  Widen<PrismaEvent>,
  Widen<PrismaEvent>,
  Widen<PrismaEvent>,
  Widen<PrismaEvent>,
  Widen<PrismaEvent>,
  Widen<TransparencyView>,
  Widen<TransparencyRunView>,
  Widen<TransparencyEvent>,
  Widen<TransparencyEvent>,
  Widen<TransparencyEvent>,
  Widen<TransparencyEvent>,
  Widen<EvidenceView>,
  Widen<OverviewView>,
  Widen<EvidenceRunView>,
  Widen<EvidenceRunView>,
  Widen<EvidenceRunView>,
  Widen<EvidenceEvent>,
  Widen<EvidenceEvent>,
  Widen<EvidenceEvent>,
  Widen<EvidenceEvent>,
  Widen<EvidenceEvent>,
  Widen<AppraisalView>,
  Widen<AppraisalView>,
  Widen<AppraisalView>,
  Widen<AppraisalEvent>,
  Widen<AppraisalEvent>,
  Widen<LibraryStatus>,
  Widen<Changed>,
  Widen<LibrarySettled>,
  Widen<LibraryListing>,
  Widen<LibraryListing>,
] = [
  fixture.open_ready,
  fixture.open_needs_full_text,
  fixture.paper_summary,
  fixture.paper_view,
  fixture.paper_view_bare,
  fixture.command_errors,
  fixture.turn_view,
  fixture.turn_view_stopped,
  fixture.turn_view_failed,
  fixture.conversation_view,
  fixture.interrogator_view,
  fixture.llm_settings,
  fixture.embedder_status,
  fixture.granted_file,
  fixture.interrupted_answer,
  fixture.interrupted_pico,
  fixture.handoff_summary,
  fixture.handoff_summary_refused,
  fixture.download_progress,
  fixture.answer_indexing,
  fixture.answer_delta,
  fixture.answer_checking_model,
  fixture.answer_waiting,
  fixture.pico_condensing,
  fixture.pico_condensed,
  fixture.pico_other,
  fixture.pico_view,
  fixture.pico_run_not_suitable,
  fixture.pico_run_forced,
  fixture.pico_view_empty,
  fixture.prisma_view,
  fixture.prisma_run_incomplete,
  fixture.prisma_run_not_suitable,
  fixture.prisma_part,
  fixture.prisma_condensing,
  fixture.prisma_condensed,
  fixture.prisma_rechecking,
  fixture.prisma_other,
  fixture.transparency_view,
  fixture.transparency_run_rechecked,
  fixture.transparency_step,
  fixture.transparency_condensing,
  fixture.transparency_condensed,
  fixture.transparency_other,
  fixture.evidence_view,
  fixture.overview_view,
  fixture.evidence_run_assessed,
  fixture.evidence_run_not_covered,
  fixture.evidence_run_no_primary_outcome,
  fixture.evidence_step,
  fixture.evidence_step_planned,
  fixture.evidence_condensing,
  fixture.evidence_condensed,
  fixture.evidence_other,
  fixture.appraisal_confirming,
  fixture.appraisal_answering,
  fixture.appraisal_saved,
  fixture.appraisal_event_progress,
  fixture.appraisal_event_unread,
  fixture.library_status,
  fixture.changed,
  fixture.library_settled,
  fixture.library_listing,
  fixture.library_listing_empty,
];

const view = fixture.paper_view as PaperView;

/** What `invoke` was called with: each command's argument keys and their JSON types (`"channel"` for a `Channel`). */
const sent: Record<string, Record<string, string>> = {};
/** The channels each command was given, to check they reach the caller's handler. */
const channels: Record<string, { onmessage: unknown }> = {};
/** Stands in for Tauri's `Channel`, which needs the Tauri runtime. */
const { MockChannel } = vi.hoisted(() => ({
  MockChannel: class {
    constructor(public onmessage?: (message: unknown) => void) {}
  },
}));
vi.mock("@tauri-apps/api/core", () => ({
  Channel: MockChannel,
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    sent[cmd] = Object.fromEntries(
      Object.entries(args).map(([k, v]) => {
        if (!(v instanceof MockChannel)) return [k, typeof v];
        channels[cmd] = v as { onmessage: unknown };
        return [k, "channel"];
      }),
    );
  },
}));

/** Does nothing; a handler whose identity the channel test checks. */
const onEvent = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onProgress = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onPicoEvent = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onPrismaEvent = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onTransparencyEvent = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onEvidenceEvent = () => {};
/** Does nothing; a handler whose identity the channel test checks. */
const onAppraisalEvent = () => {};

describe("the Rust↔TS contract", () => {
  test("the open outcomes carry the tags the frontend branches on", () => {
    const tags: OpenOutcome["status"][] = ["ready", "needs_full_text"];
    expect([fixture.open_ready.status, fixture.open_needs_full_text.status]).toEqual(tags);
  });

  test("the export outcomes carry the tags the frontend branches on", () => {
    const tags: ExportOutcome["status"][] = ["nothing_new", "cancelled", "written"];
    const outcomes = [fixture.export_nothing_new, fixture.export_cancelled, fixture.export_written];
    expect(outcomes.map((o) => o.status)).toEqual(tags);
    expect(exportNotice(fixture.export_written as ExportOutcome)).toEqual(expect.any(String));
  });

  test("the import outcomes carry the tags the frontend branches on", () => {
    const tags: ImportOutcome["status"][] = ["imported", "already_imported", "not_imported"];
    const outcomes = [fixture.import_imported, fixture.import_already, fixture.import_not_imported];
    expect(outcomes.map((o) => o.status)).toEqual(tags);
  });

  test("the agreement view carries the tags the frontend branches on, and every left-out reason has words", () => {
    const tags: AgreementView["status"][] = ["withheld", "notice", "report"];
    const views = [fixture.agreement_withheld, fixture.agreement_notice, fixture.agreement_report];
    expect(views.map((v) => v.status)).toEqual(tags);
    expect(fixture.agreement_report.report.groups.map((g) => g.kind)).toEqual(["mixed", "humans", "machines"]);
    expect(Object.keys(LEFT_OUT_LABELS).sort()).toEqual([...fixture.left_out_reasons].sort());
  });

  test("the source kinds are Rust's names", () => {
    const kinds: string[] = [fixture.paper_view.source_kind, fixture.paper_view_bare.source_kind];
    expect(kinds).toEqual(["plain_text", "pdf"]);
    expect(kinds.every((k) => (SOURCE_KINDS as readonly string[]).includes(k))).toBe(true);
  });

  test("an absent title, heading or decoding is null, not missing", () => {
    const bare = fixture.paper_view_bare as PaperView;
    expect(bare.title_span).toBeNull();
    expect(bare.sections[0].heading).toBeNull();
    expect(bare.decoded).toBeNull();
  });

  test("turns, modes, pieces and answer events carry Rust's tags", () => {
    const turns = fixture.conversation_view.turns;
    const distinct = (values: string[]) => [...new Set(values)].sort();
    // The fixture holds every status and mode, so the hand-written lists must equal its values.
    expect(distinct(turns.map((t) => t.status))).toEqual([...TURN_STATUSES].sort());
    expect(distinct(turns.map((t) => t.mode))).toEqual([...MODES].sort());
    expect(fixture.turn_view_failed.error).toBe("the stream broke off");
    expect(fixture.turn_view.pieces.map((p) => p.kind)).toEqual(["text", "cite", "text"]);
    expect([
      fixture.answer_indexing.kind,
      fixture.answer_delta.kind,
      fixture.answer_checking_model.kind,
      fixture.answer_waiting.kind,
    ]).toEqual(["indexing", "delta", "checking_model", "waiting"]);
    expect([fixture.pico_condensing.kind, fixture.pico_condensed.kind, fixture.pico_other.kind]).toEqual([
      "condensing",
      "condensed",
      "other",
    ]);
  });

  test("a citation's span slices the paper's text to the citation's text, astral characters included", () => {
    const [c] = (fixture.turn_view as TurnView).citations;
    expect(sliceSpan(view.text, c.span)).toBe(c.text);
    expect(c.text).toBe("Body 😀 text.");
    expect((fixture.turn_view as TurnView).unlocated).toEqual([
      { quote: "not in it", similarity: 0.2, contradiction: "number" },
    ]);
  });

  test("a stopped turn shows its open quote as text; no current conversation is null", () => {
    const stopped = fixture.turn_view_stopped as TurnView;
    expect(stopped.pieces).toEqual([{ kind: "text", text: "So far \u201cAft\u201d" }]);
    expect(stopped.citations).toEqual([]);
    expect(fixture.interrogator_view.current).toBeNull();
    expect(fixture.llm_settings.providers[0].key_env).toBe("ANTHROPIC_API_KEY");
  });

  test("PICO parts and states carry Rust's tags, all of them, and a citation slices to the paper's wording", () => {
    const run = fixture.pico_view.current as PicoRunView;
    const parts = run.extraction!.parts;
    expect(parts.map((p) => p.part)).toEqual([...PICO_PARTS]);
    // The fixture holds every state, so the hand-written list must equal its values.
    expect([...new Set(parts.map((p) => p.state))].sort()).toEqual([...PICO_PART_STATES].sort());
    const [c] = parts[0].citations;
    expect(sliceSpan(view.text, c.span)).toBe(c.text);
    expect(c.text).toBe("Body 😀 text.");
    expect(fixture.pico_run_not_suitable.extraction).toBeNull();
    // A forced run has no check: `suitability` is present and null, not omitted.
    expect(fixture.pico_run_forced).toHaveProperty("suitability", null);
    expect(fixture.pico_run_forced.extraction).not.toBeNull();
    expect(fixture.pico_view_empty.current).toBeNull();
  });

  test("PRISMA events and judgements carry Rust's tags, and a citation slices to the paper's wording", () => {
    expect(
      [
        fixture.prisma_part,
        fixture.prisma_condensing,
        fixture.prisma_condensed,
        fixture.prisma_rechecking,
        fixture.prisma_other,
      ].map((e) => e.kind),
    ).toEqual(["part", "condensing", "condensed", "rechecking", "other"]);
    const run = fixture.prisma_view.current as PrismaRunView;
    const want = [...PRISMA_JUDGEMENTS, PRISMA_NOT_ASSESSED].sort();
    for (const section of run.sections) expect(Object.keys(section.counts).sort()).toEqual(want);
    const [c] = run.items[0].citations;
    expect(sliceSpan(view.text, c.span)).toBe(c.text);
    expect(c.text).toBe("Body 😀 text.");
    // The fixture holds both run statuses, so the hand-written list must equal its values.
    const statuses = [fixture.prisma_run_incomplete.status, fixture.prisma_run_not_suitable.status];
    expect(statuses.sort()).toEqual([...RUN_STATUSES].sort());
    const none = fixture.prisma_run_not_suitable as PrismaRunView;
    expect(none.items).toHaveLength(42);
    expect(none.items.every((i) => i.judgement === null)).toBe(true);
  });

  test("transparency events carry Rust's tags, statements come in order, and a citation slices to the paper's wording", () => {
    expect(
      [
        fixture.transparency_step,
        fixture.transparency_condensing,
        fixture.transparency_condensed,
        fixture.transparency_other,
      ].map((e) => e.kind),
    ).toEqual(["step", "condensing", "condensed", "other"]);
    const run = fixture.transparency_run_rechecked as TransparencyRunView;
    expect(run.statements.map((s) => s.statement)).toEqual([...TRANSPARENCY_STATEMENTS]);
    const [c] = run.statements[0].quotes.citations;
    expect(sliceSpan(view.text, c.span)).toBe(c.text);
    expect(c.text).toBe("Body 😀 text.");
    // `PAPER` holds no registry ID, so the found ID's shape is pinned on its own.
    expect(run.found_ids).toEqual([]);
    const found: FoundIdView = fixture.transparency_found_id;
    expect(sliceSpan("😀ISRCTN12345678", found.span)).toBe(found.id);
  });

  test("evidence events, step statuses and run kinds carry Rust's tags, and a citation slices to the paper's wording", () => {
    expect(
      [
        fixture.evidence_step,
        fixture.evidence_step_planned,
        fixture.evidence_condensing,
        fixture.evidence_condensed,
        fixture.evidence_other,
      ].map((e) => e.kind),
    ).toEqual(["step", "step", "condensing", "condensed", "other"]);
    // The total is null until RoB 2 is planned, a number after.
    expect([fixture.evidence_step.total, fixture.evidence_step_planned.total]).toEqual([null, 17]);
    const run = fixture.evidence_run_assessed as EvidenceRunView;
    // The fixture holds every step status and run kind, so each list is exactly Rust's.
    const statuses = new Set([run.study?.status, ...run.outcomes.flatMap((o) => o.domains.map((d) => d.status))]);
    expect([...statuses].sort()).toEqual([...STEP_STATUSES].sort());
    const kinds = [run, fixture.evidence_run_not_covered, fixture.evidence_run_no_primary_outcome].map((r) => r.kind);
    expect(kinds.sort()).toEqual([...RUN_KINDS].sort());
    const [c] = run.design?.quotes.citations ?? [];
    expect(sliceSpan(view.text, c.span)).toBe(c.text);
    expect(c.text).toBe("Body 😀 text.");
  });

  test("the overview carries every tag of every enum the frontend branches on", () => {
    const view = fixture.overview_view;
    const kinds = (xs: { kind: string }[]) => [...new Set(xs.map((x) => x.kind))].sort();
    expect(kinds(view.notes)).toEqual(
      [
        "no_primary_outcome",
        "not_covered",
        "not_suitable",
        "nothing_assessed",
        "other_outcomes",
        "reference_unreadable",
        "transparency_unreadable",
        "unreadable",
      ],
    );
    expect(kinds(view.radars.map((r) => r.tab))).toEqual(["evidence", "prisma"]);
    expect(kinds(view.radars.flatMap((r) => r.axes.map((a) => a.scale)))).toEqual(["categories", "share"]);
    expect(kinds(view.radars.flatMap((r) => r.shapes.map((s) => s.source)))).toEqual(["reference", "run"]);
    expect(kinds(view.radars.flatMap((r) => r.shapes.flatMap((s) => s.values)))).toEqual(
      ["category", "not_assessed", "share", "unreadable"],
    );
  });

  test("the paper-level axes are Rust's: transparency (a share), then retraction", () => {
    // The fixture's radars leave these two out, and the frontend's wording and clicks hang on their keys.
    const [transparency, retraction] = fixture.overview_paper_axes;
    expect(transparency).toEqual({ key: TRANSPARENCY_KEY, scale: { kind: "share" } });
    // The frontend's retraction key is private: it is the one axis that opens no tab.
    expect(retraction.scale.kind).toBe("categories");
    expect(opensTab(retraction.key)).toBe(false);
    expect(fixture.overview_paper_axes).toHaveLength(2);
  });

  test("the retraction view carries every state and every unanswered lookup", () => {
    const states = [fixture.overview_view.retraction, ...fixture.retraction_states].map((r) => r.state.kind);
    expect(states).toEqual(["judged", "waiting", "no_email"]);
    const judged = fixture.overview_view.retraction.state;
    expect(judged.unanswered.map((u) => u.kind)).toEqual([
      "no_copy",
      "no_identifier",
      "unread_notice",
      "no_doi",
      "not_asked",
      "no_email",
      "crossref_unreachable",
      "crossref_not_known",
      "label_not_looked_up",
    ]);
    expect(judged.deciding?.source).toBe("retraction_watch_export");
  });

  test("appraisal states, events and spans carry Rust's tags, and the machine is hidden until the reveal", () => {
    const states = [fixture.appraisal_confirming, fixture.appraisal_answering, fixture.appraisal_saved].map(
      (a) => a.state,
    );
    expect(states).toEqual(["confirming", "answering", "saved"]);
    expect(states.every((s) => (APPRAISAL_STATES as readonly string[]).includes(s))).toBe(true);
    expect(fixture.appraisal_event_progress).toEqual({ kind: "progress", done: 6, failed: 1, total: 11 });
    expect(fixture.appraisal_event_unread).toEqual({ kind: "unread" });
    for (const hidden of [fixture.appraisal_confirming, fixture.appraisal_answering]) {
      expect(hidden.machine.revealed).toBeNull();
      expect(hidden.machine.departures).toEqual([]);
      expect(hidden.compare).toBeNull();
    }
    const saved = fixture.appraisal_saved as AppraisalView;
    expect(saved.machine.revealed).not.toBeNull();
    // The reader's mark is in UTF-16 units of the paper's text, astral characters included.
    const mark = saved.version.study.questions[0].mark!;
    expect(sliceSpan(view.text, mark)).toBe("Body 😀 text.");
    // The `override` key is Rust's `override_`, renamed.
    expect(saved.version.study.override).toBe("high");
  });

  test("key sources are Rust's, all of them, and no key is null", () => {
    // The fixture has one provider per source, so the hand-written list must equal its values.
    const sources = fixture.llm_settings.providers.map((p) => p.key_source);
    expect(sources.filter((s) => s !== null).sort()).toEqual([...KEY_SOURCES].sort());
    expect(sources).toContain(null);
  });

  test("the expertise levels are Rust's, in its order", () => {
    // Rust refuses any other expertise, and the menu offers no other.
    expect(EXPERTISE_LEVELS).toEqual(fixture.expertise_levels);
  });

  test("the dropped-files and hand-off events are Rust's", () => {
    expect(api.FILES_DROPPED_EVENT).toBe(fixture.files_dropped_event);
    expect(api.HANDOFF_EVENT).toBe(fixture.handoff_event);
    expect(api.LIBRARY_SETTLED_EVENT).toBe(fixture.library_settled_event);
    expect(api.RETRACTION_WATCH_EVENT).toBe(fixture.retraction_watch_event);
  });

  test("a waiting source's kind is one the frontend knows; an empty status is nulls, not missing", () => {
    expect(SOURCE_KINDS).toContain(fixture.library_status.waiting[0].kind);
    expect(SOURCE_KINDS).toContain(fixture.library_status.elsewhere[0].kind);
    expect([fixture.library_status_empty.path, fixture.library_status_empty.unreachable]).toEqual([null, null]);
  });

  test("a refused hand-off holds only its refusal; absent fields are null, not missing", () => {
    const refused = fixture.handoff_summary_refused as HandoffSummary;
    expect(refused.refusal).not.toBeNull();
    expect([refused.sender, refused.title, refused.identifiers.pmid]).toEqual([null, null, null]);
    expect(refused.has_full_text).toBe(false);
    expect(fixture.handoff_summary.refusal).toBeNull();
  });

  test("the error kinds are Rust's, all of them", () => {
    expect(fixture.command_errors.map((e) => e.kind)).toEqual([...ERROR_KINDS]);
  });

  test("every span slices to the text Rust cut by code point", () => {
    const spans = [view.title_span!, ...view.sections.flatMap((s) => [s.heading!, ...s.blocks.map((b) => b.span)])];
    expect(spans.map((s) => sliceSpan(view.text, s))).toEqual(fixture.span_texts);
  });

  test("table rows group into one table", () => {
    const groups = groupBlocks(view.sections[0].blocks);
    expect(groups.map((g) => g.kind)).toEqual(["paragraph", "table", "paragraph"]);
    const table = groups[1];
    if (table.kind !== "table") throw new Error("not a table");
    expect(table.rows.map((r) => splitCells(sliceSpan(view.text, r)))).toEqual([
      ["a", "b😀"],
      ["1", "2"],
    ]);
  });

  test("the banner names what Rust found missing", () => {
    const text = bannerText(view.full_text);
    expect(text).toContain("no Methods heading");
    expect(text).toContain("no Results or Discussion heading");
    expect(text).toContain("fewer than 1,000 words (8)");
  });

  test("every command is invoked with the argument keys and types Rust decodes", async () => {
    await Promise.all([
      api.pickFile(),
      api.openFile(1),
      api.openPaste("t"),
      api.openIdentifier("i"),
      api.cancelLookup(),
      api.attachFile("p1", 1),
      api.attachPaste("p1", "t"),
      api.reopenPaper("p1"),
      api.checkRetraction("p1"),
      api.retractionWatchStatus(),
      api.recentPapers(),
      api.paperView("p1"),
      api.originalPdf("p1"),
      api.confirmFullText("p1", 1),
      api.libraryStatus(),
      api.librarySettleListening(),
      api.chooseLibrary(true),
      api.clearLibrary(false),
      api.moveIntoLibrary(),
      api.libraryPapers(),
      api.removeLibraryPaper("f"),
      api.removeLibraryFile("f", "n"),
      api.getContactEmail(),
      api.setContactEmail("e"),
      api.getKeepMismatched(),
      api.setKeepMismatched(true),
      api.ask("p1", "q", onEvent),
      api.stopAnswer(),
      api.newConversation("p1"),
      api.interrogator("p1"),
      api.conversation(1),
      api.paperViewAt("p1", 1),
      api.pico("p1"),
      api.picoRun(1),
      api.runPico("p1", false, onPicoEvent),
      api.stopPico(),
      api.prisma("p1"),
      api.prismaRun(1),
      api.runPrisma("p1", false, 1, onPrismaEvent),
      api.stopPrisma(),
      api.transparency("p1"),
      api.transparencyRun(1),
      api.runTransparency("p1", 1, onTransparencyEvent),
      api.stopTransparency(),
      api.evidence("p1"),
      api.evidenceRun(1),
      api.runEvidence("p1", 1, onEvidenceEvent),
      api.stopEvidence(),
      api.overview("p1", true),
      api.reviewers(),
      api.addReviewer("Ada", "trainee", true),
      api.chooseReviewer(1),
      api.updateReviewer(1, "Ada", "trainee"),
      api.setReviewerBlinding(1, false),
      api.giveConsent(true),
      api.withdrawConsent(),
      api.exportAppraisals(false),
      api.importedAppraisals(),
      api.importAppraisals(),
      api.removeImportedAppraisals(1),
      api.agreement(false),
      api.appraisal(1, 0),
      api.startAppraisal("p1"),
      api.confirmAppraisal(1, { design: "rct", rct_layout: "parallel", outcomes: [] }),
      api.editAppraisal(1, { kind: "note", domain: "D1", outcome: null, note: "n" }),
      api.saveAppraisal(1),
      api.revealAppraisal(1),
      api.closeRevision(1),
      api.setAsideAppraisal(1),
      api.runAppraisal(1, false, onAppraisalEvent),
      api.llmSettings(),
      api.setModel("m"),
      api.setContextTokens(8192),
      api.clearContextTokens(),
      api.setApiKey("anthropic", "k"),
      api.deleteApiKey("anthropic"),
      api.modelWindow("m"),
      api.listModels("ollama"),
      api.embedderStatus(),
      api.downloadEmbedder(onProgress, false),
      api.cancelDownload(),
      api.pendingHandoffs(),
      api.takeInterrupted(),
      api.takePageReloaded(),
      api.openHandoff(1),
      api.discardHandoff(1),
    ]);
    expect(sent).toEqual(fixture.commands);
    expect(channels.ask.onmessage).toBe(onEvent);
    expect(channels.download_embedder.onmessage).toBe(onProgress);
    expect(channels.run_pico.onmessage).toBe(onPicoEvent);
    expect(channels.run_prisma.onmessage).toBe(onPrismaEvent);
    expect(channels.run_transparency.onmessage).toBe(onTransparencyEvent);
    expect(channels.run_evidence.onmessage).toBe(onEvidenceEvent);
    expect(channels.run_appraisal.onmessage).toBe(onAppraisalEvent);
  });

  test("the fixture lists every command api.ts invokes, so the call list above misses none", () => {
    const names = [...apiSource.matchAll(/invoke(?:<[^>]*>)?\("(\w+)"/g)].map((m) => m[1]);
    expect(names.sort()).toEqual(Object.keys(fixture.commands).sort());
  });

  test("every invoke names the type its Rust handler returns", () => {
    const declared = Object.fromEntries(
      [...apiSource.matchAll(/invoke<([^>]+)>\("(\w+)"/g)].map((m) => [m[2], m[1]]),
    );
    expect(declared).toEqual(fixture.returns);
  });
});
