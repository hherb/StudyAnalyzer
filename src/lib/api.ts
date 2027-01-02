// Typed wrappers over the Tauri commands. The types mirror the Rust `Serialize` shapes.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A half-open range of UTF-16 code units into `PaperView.text`. */
export interface Utf16Span {
  /** The first unit covered. */
  start: number;
  /** One past the last unit covered. */
  end: number;
}
/** The canonical identifiers of a paper; absent ones are null. */
export interface Identifiers {
  /** The PubMed ID (digits, no leading zeros) or a preprint accession (`PPR` + digits). */
  pmid: string | null;
  /** The DOI in lower case, without any `doi:` or URL prefix. */
  doi: string | null;
  /** The PubMed Central ID, always with its `PMC` prefix. */
  pmc_id: string | null;
}
/** One line of the recent-papers list. */
export interface PaperSummary {
  /** The paper's id. */
  id: string;
  /** The paper's title. */
  title: string;
  /** The identifiers known for the paper. */
  identifiers: Identifiers;
  /** When the paper was last opened (stored text, UTC). */
  opened_at: string;
}
/** How a request ended. */
export type OpenOutcome =
  /** The paper has a canonical text and can be read. */
  | {
      status: "ready";
      /** The paper's id. */
      paper_id: string;
      /** What the user should know about this open, one sentence each; usually empty. */
      notices: string[];
    }
  /** The paper is stored but has no full text yet; the user can add a file or paste. */
  | {
      status: "needs_full_text";
      /** The paper's id. */
      paper_id: string;
      /** Why there is no full text, for the user. */
      reason: string;
      /** True only when the sources could not be reached (try again later). */
      unreachable: boolean;
    };
/** Every kind of source a paper's text can come from, mirroring Rust's `SourceKind`. */
export const SOURCE_KINDS = ["pdf", "jats", "html", "markdown", "plain_text"] as const;
/** The kind of source a paper's text came from. */
export type SourceKind = (typeof SOURCE_KINDS)[number];
/** How a text file's bytes were decoded. */
export interface Decoded {
  /** The WHATWG encoding name, e.g. `"windows-1252"`. */
  encoding: string;
  /** True only when the encoding was guessed; false for a BOM, valid UTF-8, or a declaration that decoded cleanly. */
  guessed: boolean;
}
/** The full-text check's outcome. */
export interface FullTextStatus {
  /** Whether the check judged the text to be a whole paper. */
  passed: boolean;
  /** Whether the user confirmed "this is the whole paper". */
  confirmed: boolean;
  /** The words in the body. */
  body_words: number;
  /** The fewest body words the check accepts (bmlib's constant), so the banner can name it. */
  min_body_words: number;
  /** The headings the check requires and did not find, named for the banner; empty when it found them. */
  missing_headings: string[];
}
/** One block of a section. */
export interface BlockView {
  /** Whether the block is prose or a table row. */
  kind: "paragraph" | "table_row";
  /** Where the block sits in the text. */
  span: Utf16Span;
}
/** One section of the paper. */
export interface SectionView {
  /** The section's heading level (1 is top level). */
  level: number;
  /** Where the heading sits in the text, if the section has one. */
  heading: Utf16Span | null;
  /** The section's blocks, in order. */
  blocks: BlockView[];
}
/** The whole paper as rendered. */
export interface PaperView {
  /** The paper's id. */
  paper_id: string;
  /** The paper's title. */
  title: string;
  /** The stored canonical text shown, so a confirmation names the text the user saw, not one a re-derive stored since. */
  canonical_id: number;
  /** The full canonical text, never truncated. */
  text: string;
  /** Where the title sits in `text`, if the paper has one. */
  title_span: Utf16Span | null;
  /** The sections, in document order. */
  sections: SectionView[];
  /** The converter version that produced `text`. */
  converter_version: string;
  /** Whether the text passed the full-text check, and whether the user confirmed it. */
  full_text: FullTextStatus;
  /** What kind of source the text was derived from. */
  source_kind: SourceKind;
  /** How the source's bytes were decoded; null for a PDF. */
  decoded: Decoded | null;
  /** Whether the Original tab has a PDF to show: the source is one, or one was kept beside its JATS. */
  has_original_pdf: boolean;
}
/** One part of an answer as shown: text, or the `[n]` marker of a located quote. */
export type AnswerPiece = { kind: "text"; text: string } | { kind: "cite"; number: number };
/** A located quote of an answer. */
export interface CitationView {
  /** The number the answer shows as `[n]`. */
  number: number;
  /** Where the quote sits in the paper's text (UTF-16 units). */
  span: Utf16Span;
  /** The paper's wording at `span`, never the model's copy. */
  text: string;
}
/** A quote the model wrote that could not be cited from the paper. */
export interface UnlocatedView {
  /** The quote as the model wrote it. */
  quote: string;
  /**
   * The similarity of its closest match in the paper (0 to 1; 0 for an unclosed or
   * empty quote, which was never looked up).
   */
  similarity: number;
  /**
   * Why bmlib's guard refused a match that reached the threshold, as bmlib names it
   * (`number`, `negation`, `direction`, `word`); null when it refused nothing (no match
   * reached the threshold, or the match changed nothing it checks).
   */
  contradiction: string | null;
}
/** Every state a stored PRISMA run can be in, mirroring Rust's `RunStatus`. */
export const RUN_STATUSES = ["incomplete", "complete"] as const;
/** Every way a turn can end, mirroring Rust's `TurnStatus`. */
export const TURN_STATUSES = ["complete", "stopped", "failed"] as const;
/** What the model was given of the paper: all of it, or the passages found for the question. */
export const MODES = ["whole_paper", "retrieval"] as const;
/** One question and its answer. */
export interface TurnView {
  /** The turn's id. */
  id: number;
  /** The user's question. */
  question: string;
  /** The answer: text and numbered citation markers. */
  pieces: AnswerPiece[];
  /** The located quotes, in the order the answer cites them. */
  citations: CitationView[];
  /** The quotes that could not be cited from the paper, in order. */
  unlocated: UnlocatedView[];
  /** How the turn ended; a stopped or failed answer's quotes were not checked. */
  status: (typeof TURN_STATUSES)[number];
  /**
   * Why it failed for a failed turn, or the cut-off notice for a complete
   * one. Read `status`, not this, to tell them apart.
   */
  error: string | null;
  /** The `provider:model` that answered. */
  model: string;
  /** What the model was given of the paper. */
  mode: (typeof MODES)[number];
}
/** A conversation with all its turns. */
export interface ConversationView {
  /** The conversation's id. */
  id: number;
  /** The paper text its spans point into (show it with `paperViewAt`). */
  canonical_id: number;
  /**
   * True unless this is the paper's current conversation (the newest on its latest text):
   * new questions always go there, so an earlier conversation (on this text or an older one)
   * is shown without a question box.
   */
  read_only: boolean;
  /** The turns, oldest first. */
  turns: TurnView[];
}
/** One line of a paper's list of conversations. */
export interface ConversationSummary {
  /** The conversation's id. */
  id: number;
  /** The paper text it is on. */
  canonical_id: number;
  /** How many turns it holds. */
  turns: number;
  /** When it was started (stored text, UTC). */
  created_at: string;
}
/** Everything the Interrogator tab opens with. */
export interface InterrogatorView {
  /** The paper's latest text, the one questions go to. */
  canonical_id: number;
  /** The newest conversation on that text, if there is one. */
  current: ConversationView | null;
  /** Every other conversation with turns, newest first. */
  earlier: ConversationSummary[];
}
/** The four PICO parts in order, mirroring bmlib's `PICO_PARTS`. */
export const PICO_PARTS = ["population", "intervention", "comparison", "outcome"] as const;
/** Every state a PICO part can be in, mirroring bmlib's `PicoPartState`. */
export const PICO_PART_STATES = ["verified", "unverified", "contradicted", "not_reported"] as const;
/** One PICO part as the card shows it. */
export interface PicoPartView {
  /** Which part. */
  part: (typeof PICO_PARTS)[number];
  /** The model's description, whatever the state. */
  description: string;
  /** Whether the paper was found to back it. */
  state: (typeof PICO_PART_STATES)[number];
  /** The model's confidence, 0–1, when it gave one. */
  confidence: number | null;
  /** The paper's spans backing the part, numbered across the run. */
  citations: CitationView[];
  /** The model's quotes that were not found in the paper, verbatim. */
  quotes_not_found: string[];
  /** The model's quotes the paper contradicts, with why (bmlib #647). */
  quotes_contradicted: ContradictedQuoteView[];
  /** How many of the model's quotes were not usable text at all. */
  quotes_dropped: number;
}
/** A model's quote the paper's passage contradicts. */
export interface ContradictedQuoteView {
  /** The model's quote, verbatim. */
  quote: string;
  /** Why, in bmlib's name for it (`number`, `negation`, `direction`, `word`); see `contradictionNote`. */
  contradiction: string;
}
/** An extraction as the card shows it. */
export interface PicoExtractionView {
  /** The four parts, in order. */
  parts: PicoPartView[];
  /** The design as the model named it; not checked against the paper. */
  study_type: string | null;
  /** The sample size as the model gave it; not checked against the paper. */
  sample_size: string | null;
  /** The mean confidence of the reported parts. */
  overall_confidence: number | null;
  /** The paper's length in characters when it was condensed first. */
  condensed_from_chars: number | null;
  /** How the condensation ended, when it did not complete cleanly. */
  condensation_status: string | null;
  /** bmlib's notes on how the extraction was made. */
  notes: string[];
}
/** A suitability check as the card shows it. */
export interface SuitabilityView {
  /** Whether the paper has a PICO to extract. */
  is_suitable: boolean;
  /** True when the check read the abstract, false for the whole text. */
  from_abstract: boolean;
  /** Whether the model found that the study tests an intervention. */
  is_intervention_study: boolean | null;
  /** Whether the model found a control or comparison group. */
  has_comparison: boolean | null;
  /** The design as the model named it. */
  study_type: string | null;
  /** The model's confidence, 0–1. */
  confidence: number | null;
  /** The model's explanation. */
  rationale: string | null;
  /** The text's length in characters when it was condensed first. */
  condensed_from_chars: number | null;
  /** How the condensation ended, when it did not complete cleanly. */
  condensation_status: string | null;
  /** bmlib's notes on how the check was made. */
  notes: string[];
}
/** A stored PICO run. */
export interface PicoRunView {
  /** The run's id. */
  id: number;
  /** The paper text its spans point into (show it with `paperViewAt`). */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was stored (stored text, UTC). */
  created_at: string;
  /** True unless this is the newest run on the paper's latest text. */
  read_only: boolean;
  /** The check, or null for a forced run. */
  suitability: SuitabilityView | null;
  /** The extraction, or null when the check found the paper unsuitable. */
  extraction: PicoExtractionView | null;
}
/** One line of a paper's list of PICO runs. */
export interface PicoRunSummary {
  /** The run's id. */
  id: number;
  /** The paper text it ran on. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was stored (stored text, UTC). */
  created_at: string;
}
/** Everything the PICO tab opens with. */
export interface PicoView {
  /** The paper's latest text, the one a run goes to. */
  canonical_id: number;
  /** The newest run on that text, if there is one. */
  current: PicoRunView | null;
  /** Every other run, newest first. */
  earlier: PicoRunSummary[];
}
/** What arrives while a question is answered. */
export type AnswerEvent =
  /** The search model on disk is being checked and loaded (slow on the first retrieval of a launch). */
  | { kind: "checking_model" }
  /** The paper is being indexed for retrieval: `done` of `total` chunks. */
  | { kind: "indexing"; done: number; total: number }
  /** The model has been asked; its first text has not arrived yet. */
  | { kind: "waiting" }
  /** A piece of the answer's text, raw (quotes still in `<q>` marks). */
  | { kind: "delta"; text: string };
/** What arrives while a PICO run condenses a long paper. */
export type PicoEvent =
  /** Part `batch` of `batches` is being condensed; above `level` 0 the parts are condensed parts, condensed again. */
  | { kind: "condensing"; batch: number; batches: number; level: number }
  /** The condensation has ended, whether it succeeded or failed; the run's result says which. */
  | { kind: "condensed" }
  /** A stage of bmlib's this version does not know, in bmlib's words. */
  | { kind: "other"; stage: string; message: string };
/** Every judgement a PRISMA item can be shown with, mirroring bmlib's `Judgement`. */
export const PRISMA_JUDGEMENTS = [
  "reported",
  "partly_reported",
  "not_reported",
  "reported_elsewhere",
  "not_applicable",
] as const;
/** The count key of the items with no shown judgement (*Not assessed*). */
export const PRISMA_NOT_ASSESSED = "not_assessed";
/** A located quote of a PRISMA item. */
export interface PrismaCitationView {
  /** Where the quote sits in the paper's text (UTF-16 units). */
  span: Utf16Span;
  /** The paper's wording at `span`, never the model's copy. */
  text: string;
  /** `find_passage`'s similarity, 0-1. */
  similarity: number;
  /** Whether the match was exact after normalisation. */
  exact: boolean;
}
/** One checklist item as the tab shows it. */
export interface PrismaItemView {
  /** The checklist id, for example `"13d"`. */
  id: string;
  /** The section's wire string (`title`, `abstract`, `introduction`, `methods`, `results`, `discussion`, `other_information`). */
  section: string;
  /** The item's short name. */
  name: string;
  /** Whether it is one of the ten key items. */
  key: boolean;
  /** The judgement shown; null means *Not assessed*. */
  judgement: string | null;
  /** What the model said; differs from `judgement` only for an unbacked claim; null with it. */
  model_judgement: string | null;
  /** True when the claim was shown as `not_reported` for want of a located quote. */
  unbacked: boolean;
  /**
   * Whether the paper was condensed for the part that first assessed the item; for a re-checked item,
   * `recheck_condensed` says how the shown answer was judged.
   */
  condensed: boolean;
  /** Whether a key-item re-check replaced the first answer. */
  rechecked: boolean;
  /** Whether the latest re-check's paper was condensed for it; false when there was none. */
  recheck_condensed: boolean;
  /** The judgement shown before the first re-check; null when there was none. */
  first_judgement: string | null;
  /** The model's explanation. */
  explanation: string | null;
  /** The paper's spans backing the item. */
  citations: PrismaCitationView[];
  /** The model's quotes not found in the paper, verbatim. */
  quotes_not_found: string[];
  /** The model's quotes the paper contradicts. */
  quotes_contradicted: ContradictedQuoteView[];
  /** How many of the model's quotes were not usable text. */
  quotes_dropped: number;
}
/** One section's tally of its items. */
export interface PrismaSectionView {
  /** The section's wire string. */
  section: string;
  /** Items per shown judgement plus `not_assessed`, zeros included. */
  counts: Record<string, number>;
}
/** How many of the ten key items are gaps. */
export interface KeyGapsView {
  /** The key item ids, in order. */
  items: string[];
  /** Key items `not_reported` (unbacked included) or `partly_reported`. */
  gaps: number;
  /** Key items `reported_elsewhere`. */
  elsewhere: number;
  /** The number of key items. */
  total: number;
  /** Whether the run is complete. */
  complete: boolean;
}
/** A part that failed (and has not succeeded since). */
export interface FailedPartView {
  /** What failed: a PRISMA part's items, as `"Methods 5–13c"`; a transparency step, as `"Re-check: Funding"`. */
  label: string;
  /** The error's kind. A part Continue made pending again keeps its last error until it is saved. */
  error_kind: string;
  /** The error's message. */
  error_message: string;
}
/** A PRISMA suitability check as the tab shows it. */
export interface PrismaSuitabilityView {
  /** Whether the model found the paper a systematic review. */
  is_systematic_review: boolean;
  /** Whether the model found the paper a meta-analysis. */
  is_meta_analysis: boolean;
  /** Whether the checklist applies. */
  is_suitable: boolean;
  /** The document type as the model named it. */
  document_type: string;
  /** The review variant as the model named it. */
  variant: string | null;
  /** The model's explanation. */
  rationale: string;
  /** The model's confidence, 0-1. */
  confidence: number;
  /** True when the check read the abstract, false for the whole text. */
  from_abstract: boolean;
  /** The text's length in characters when it was condensed first. */
  condensed_from_chars: number | null;
  /** How the condensation ended, when it did not complete cleanly. */
  condensation_status: string | null;
}
/** A stored PRISMA run. */
export interface PrismaRunView {
  /** The run's id. */
  id: number;
  /** The paper text its spans point into. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was stored (stored text, UTC). */
  created_at: string;
  /** True when the user forced the run past the check. */
  forced: boolean;
  /** `incomplete` or `complete`. */
  status: (typeof RUN_STATUSES)[number];
  /** The check, or null for a forced run with none. */
  suitability: PrismaSuitabilityView | null;
  /** All 42 items, in checklist order. */
  items: PrismaItemView[];
  /** A tally per section. */
  sections: PrismaSectionView[];
  /** The key-item gap count. */
  key_gaps: KeyGapsView;
  /** Every failed part. */
  failed_parts: FailedPartView[];
  /** The ids a reply left out, so a part of their own asks them again, in checklist order, each once. */
  left_out: string[];
  /** The labels of the parts cut off and asked in halves, as `"Methods 5–13c"`. */
  halved: string[];
  /** The ids replies answered unasked (set aside), in checklist order, each once; one not on the checklist comes last. */
  unasked: string[];
  /** Every note the user should see, each once. */
  notes: string[];
}
/** One line of a paper's list of PRISMA runs. */
export interface PrismaRunSummary {
  /** The run's id. */
  id: number;
  /** The paper text it ran on. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was stored (stored text, UTC). */
  created_at: string;
  /** `incomplete` or `complete`. */
  status: (typeof RUN_STATUSES)[number];
}
/** Everything the PRISMA tab opens with. */
export interface PrismaView {
  /** The paper's latest text, the one a run goes to. */
  canonical_id: number;
  /** The newest run on that text, if there is one. */
  current: PrismaRunView | null;
  /** Every other run, newest first. */
  earlier: PrismaRunSummary[];
}
/** What arrives while a PRISMA run works. */
export type PrismaEvent =
  /** Part `index` of `of` has begun, its items named by `label`. */
  | { kind: "part"; index: number; of: number; label: string }
  /** Batch `batch` of `batches` of a condensation is being condensed. */
  | { kind: "condensing"; batch: number; batches: number; level: number }
  /** The condensation has ended, whether it succeeded or failed. */
  | { kind: "condensed" }
  /** The part just begun checks key item `item` again (sent after its `part` event). */
  | { kind: "rechecking"; item: string }
  /** A stage of bmlib's this version does not know, in bmlib's words. */
  | { kind: "other"; stage: string; message: string };
/** The five transparency statements, in the order every run view lists them. */
export const TRANSPARENCY_STATEMENTS = [
  "funding",
  "conflicts_of_interest",
  "data_availability",
  "author_contributions",
  "registration",
] as const;
/** One transparency statement as the tab shows it. */
export interface StatementView {
  /** bmlib's word for it: today one of `TRANSPARENCY_STATEMENTS`; a string, as PRISMA's `section`, so a word this version does not know is shown as sent. */
  statement: string;
  /** The judgement shown, or null while no step has answered it. */
  judgement: string | null;
  /** What the model said; it differs from `judgement` only for an unbacked claim. */
  model_judgement: string | null;
  /** True when the model's claim was shown as `not_reported` for want of a located quote. */
  unbacked: boolean;
  /** The model's explanation. */
  explanation: string | null;
  /** How open the data are (`open`, `on_request`, `restricted`, `not_available`), on `data_availability` only. */
  data_level: string | null;
  /** Whether the shown answer was judged from a condensed paper. */
  condensed: boolean;
  /** Whether a re-check replaced the first answer. */
  rechecked: boolean;
  /** The first judgement, when a re-check replaced it. */
  first_judgement: string | null;
  /** Whether a re-check of it was added and is not done: the answer shown is the condensed question's, not final. */
  recheck_owed: boolean;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** A funder the paper names. */
export interface FunderView {
  /** The funder, as the model named it. */
  name: string;
  /** Whether bmlib's name rule marks it commercial. */
  industry: boolean;
  /** Whether no quote naming it was located; it then counts as no tie. */
  unbacked: boolean;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** A conflict of interest the paper declares. */
export interface ConflictView {
  /** The author it concerns, when the paper says. */
  author: string | null;
  /** What is declared, as the model gave it. */
  declared: string;
  /** Whether no quote declaring it was located; it then counts as no tie. */
  unbacked: boolean;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** A registry ID the model named that bmlib's patterns accept. */
export interface RegistryIdView {
  /** The ID as the model gave it. */
  id: string;
  /** Whether no quote giving it was located. */
  unbacked: boolean;
  /** Whether a located quote prints this ID; false with `unbacked`, and for an ID the model got wrong beside a real quote. */
  id_in_quotes: boolean;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** A registry ID found in the text that the model did not name, outside the reference list. */
export interface FoundIdView {
  /** The ID as written in the paper. */
  id: string;
  /** Where it sits. */
  span: Utf16Span;
}
/** A stored transparency run. */
export interface TransparencyRunView {
  /** The run's id. */
  id: number;
  /** The paper text its spans point into. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was stored (stored text, UTC). */
  created_at: string;
  /** `incomplete` or `complete`. */
  status: (typeof RUN_STATUSES)[number];
  /** Whether it was made with an earlier prompt: shown as made, never continued. */
  earlier_rules: boolean;
  /** The paper's length when the question's reply was judged from a digest. */
  condensed_from_chars: number | null;
  /** All five statements, in `TRANSPARENCY_STATEMENTS` order. */
  statements: StatementView[];
  /** The funders, from the reply `funding` is shown from. */
  funders: FunderView[];
  /** The declared conflicts, from the reply `conflicts_of_interest` is shown from. */
  conflicts: ConflictView[];
  /** The registry IDs, from the reply `registration` is shown from. */
  registry_ids: RegistryIdView[];
  /** IDs the model named that no registry pattern accepts, as given. */
  refused_ids: string[];
  /** IDs found in the text the model did not name; empty until `registration` is answered. */
  found_ids: FoundIdView[];
  /**
   * The backed industry ties: commercial funders' names, then declared conflicts. Empty also while funding and
   * conflicts are unanswered or a re-check is owed, and when every tie the model named is unbacked (`tiesLine`).
   */
  industry_ties: string[];
  /** Steps that failed (and have not succeeded since). */
  failed_steps: FailedPartView[];
}
/** One line of a paper's list of transparency runs. */
export interface TransparencyRunSummary extends PrismaRunSummary {
  /** Whether it was made with another prompt than today's: Continue refuses it, so it never holds back a new run. */
  earlier_rules: boolean;
}
/** Everything the Transparency tab opens with. */
export interface TransparencyView {
  /** The paper's latest text, the one a run goes to. */
  canonical_id: number;
  /** The newest run on that text, if there is one that can be read. */
  current: TransparencyRunView | null;
  /** Why the newest run on that text cannot be read, when it cannot; `current` is then null and a new run is offered. */
  current_error: string | null;
  /** Every other run, newest first. */
  earlier: TransparencyRunSummary[];
}
/** What arrives while a transparency run works. */
export type TransparencyEvent =
  /** Step `index` of `of` has begun, named by `label`. */
  | { kind: "step"; index: number; of: number; label: string }
  /** Batch `batch` of `batches` of a condensation is being condensed. */
  | { kind: "condensing"; batch: number; batches: number; level: number }
  /** The condensation has ended, whether it succeeded or failed. */
  | { kind: "condensed" }
  /** A stage of bmlib's this version does not know, in bmlib's words. */
  | { kind: "other"; stage: string; message: string };
/** The quotes backing one evidence claim: the paper's spans and what was lost. */
export interface QuotesView {
  /** The paper's spans, in order; each `text` is the paper's wording, never the model's copy. */
  citations: PrismaCitationView[];
  /** The model's quotes not found in the paper, verbatim. */
  quotes_not_found: string[];
  /** The model's quotes the paper contradicts. */
  quotes_contradicted: ContradictedQuoteView[];
  /** How many of the model's quotes were not usable text. */
  quotes_dropped: number;
}
/** The study design as the Evidence weight tab shows it. */
export interface DesignView {
  /** bmlib's name for the design (`rct`, `cohort_prospective`, …). */
  design: string;
  /** A randomised trial's layout (`parallel`, `cluster`, `crossover`, `other`). */
  rct_layout: string | null;
  /** The model's explanation. */
  reasoning: string;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** An outcome's reported effect. */
export interface ResultView {
  /** The measure's name, as the paper gives it. */
  measure: string;
  /** `ratio` or `difference`. */
  scale: string;
  /** The point estimate. */
  estimate: number;
  /** The interval's lower bound. */
  ci_low: number | null;
  /** The interval's upper bound. */
  ci_high: number | null;
  /** The interval's level, as a fraction (`0.95`). */
  ci_level: number | null;
  /** How many were analysed. */
  n_analysed: number | null;
}
/** One answer to a RoB 2 signalling question. */
export interface AnswerView {
  /** The question's id (`2.3`). */
  question_id: string;
  /** The question's wording, or the id itself for one today's bmlib does not ask (earlier rules). */
  question: string;
  /** The answer (`Y`, `PY`, `PN`, `N`, `NI`). */
  answer: string;
  /** The model's explanation. */
  reasoning: string;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** One D5 fact. */
export interface FactView {
  /** The fact's name (`plan_cited`, …). */
  fact: string;
  /** What it means, or the name for a fact today's bmlib does not know. */
  meaning: string;
  /** Whether the model said it is present. */
  claimed: boolean;
  /** Whether it counts, and if not, why (`present`, `not_claimed`, …). */
  verdict: string;
  /** The quotes backing it. */
  quotes: QuotesView;
}
/** One other measurement of D5's outcome. */
export interface MeasurementView {
  /** The model's short name for it. */
  label: string;
  /** The passages naming it. */
  named: PrismaCitationView[];
  /** The passages giving its result. */
  result: PrismaCitationView[];
  /** What a second look found; null when none was made. */
  second_look: PrismaCitationView[] | null;
  /** Why the second look failed, when it did. */
  second_look_error: string | null;
  /** Its lost quotes (`citations` always empty). */
  quotes: QuotesView;
}
/** D5's check of the analysis reported against the one planned. */
export interface AnalysisView {
  /** Whether the model says they differ with no reason given. */
  differs: boolean;
  /** The passages naming the planned main analysis. */
  planned: PrismaCitationView[];
  /** The passages giving the result with its analysis. */
  reported: PrismaCitationView[];
  /** Its lost quotes (`citations` always empty). */
  quotes: QuotesView;
}
/** Where an evidence step stands, mirroring Rust's `StepStatus`. */
export const STEP_STATUSES = ["pending", "done", "failed"] as const;
/** What an evidence run found, mirroring Rust's `RunKind`. */
export const RUN_KINDS = ["not_covered", "no_primary_outcome", "assessed"] as const;
/** One RoB 2 domain, whatever its step's status. */
export interface DomainView {
  /** The domain (`D1` … `D5`). */
  domain: string;
  /** Its title, in bmlib's words. */
  name: string;
  /** Where its step stands. */
  status: (typeof STEP_STATUSES)[number];
  /** Why its step failed; kept on one set back to pending until it is saved. */
  error: string | null;
  /** Its judgement (`low`, `some_concerns`, `high`); null means *Not assessed*. */
  judgement: string | null;
  /** Whether it was judged from a condensed paper. */
  condensed: boolean;
  /** The answers, by question id. */
  answers: AnswerView[];
  /** Question ids answered although they did not apply. */
  ignored: string[];
  /** D5's facts; null for every other domain and a D5 not done. */
  facts: FactView[] | null;
  /** D5's other measurements; empty otherwise. */
  measurements: MeasurementView[];
  /** D5's analysis check; null otherwise. */
  analysis: AnalysisView | null;
}
/** One step down an outcome's ladder. */
export interface LadderStepView {
  /** Why (`risk_of_bias`, `crosses_no_effect`, `small_trial`, `no_interval`, `sample_size_unknown`). */
  reason: string;
  /** The overall judgement, for `risk_of_bias`. */
  judgement: string | null;
  /** How many were analysed, for `small_trial`. */
  n: number | null;
  /** The threshold it fell under, for `small_trial`. */
  threshold: number | null;
  /** Levels lost. */
  levels: number;
}
/** An outcome's ladder. */
export interface LadderView {
  /** Where it started (`high`, `moderate`, `low`, `very_low`). */
  start: string;
  /** Where it ended. */
  level: string;
  /** The end level's weight: the outcome's number. */
  weight: number;
  /** Every step, risk of bias first. */
  steps: LadderStepView[];
}
/** An escalation the model answered. */
export interface EscalationView {
  /** Whether the concerns add up to a high risk of bias. */
  escalate: boolean;
  /** The model's explanation. */
  reasoning: string;
}
/** Something that failed, named for the user: a step by its progress label, or a second look by its measurement. */
export interface NamedErrorView {
  /** What failed. */
  label: string;
  /** Why, as stored. */
  error: string;
}
/** One primary outcome as its card shows it. */
export interface OutcomeView {
  /** Its index among the run's outcomes, from 0. */
  index: number;
  /** The outcome as the paper names it. */
  name: string;
  /** When it was measured. */
  timepoint: string | null;
  /** Its reported effect. */
  result: ResultView | null;
  /** Why its reported effect was refused. */
  result_error: string | null;
  /** The quotes naming it. */
  quotes: QuotesView;
  /** Its domains, always D2–D5 in order. */
  domains: DomainView[];
  /** The escalation, when the model answered one. */
  escalation: EscalationView | null;
  /** Why its escalation step failed. */
  escalation_error: string | null;
  /** The overall judgement; null means *Not assessed*. */
  overall: string | null;
  /** Its ladder, when one was built. */
  ladder: LadderView | null;
  /** Why there is no ladder, when its escalation stored one. */
  ladder_error: string | null;
  /** D5's other measurements whose second look failed, named beside the number. */
  second_look_failures: NamedErrorView[];
}
/** A stored evidence run. */
export interface EvidenceRunView {
  /** The run's id. */
  id: number;
  /** The paper text its spans point into. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was started (stored text, UTC). */
  created_at: string;
  /** When the tab first showed it with a RoB 2 result to the reviewer appraising now. */
  first_shown_at: string | null;
  /** `incomplete` or `complete`. */
  status: (typeof RUN_STATUSES)[number];
  /** What it found, once known. */
  kind: (typeof RUN_KINDS)[number] | null;
  /** Whether it was made under earlier rules: shown in full, Re-run only. */
  earlier_rules: boolean;
  /** Whether an attempt stopped because its outcomes left no room for the paper in its window, the context-window setting unchanged since: Re-run only. */
  too_long: boolean;
  /** Whether any step was judged from a condensed paper. */
  condensed: boolean;
  /** The study design, once its step is done. */
  design: DesignView | null;
  /** The primary outcomes, in order. */
  outcomes: OutcomeView[];
  /** D1, judged once for the trial; null until the outcomes are stored (they add D1's step). */
  study: DomainView | null;
  /** How many outcomes have a ladder. */
  assessed_outcomes: number;
  /** The largest ladder weight, only for a complete, assessed run; null otherwise. */
  paper_weight: number | null;
  /** Every step that failed (or was set back with its error kept), by its progress label. */
  failed_steps: NamedErrorView[];
  /** Whether a domain step is done: a RoB 2 result is on show. */
  has_rob2_result: boolean;
}
/** One line of a paper's list of evidence runs. */
export interface EvidenceRunSummary {
  /** The run's id. */
  id: number;
  /** The paper text it ran on. */
  canonical_id: number;
  /** The `provider:model` that ran it. */
  model: string;
  /** When it was started (stored text, UTC). */
  created_at: string;
  /** `incomplete` or `complete`. */
  status: (typeof RUN_STATUSES)[number];
}
/** One reviewer of this install, as the Evidence weight tab names who is appraising. */
export interface Reviewer {
  /** The reviewer's id. */
  id: number;
  /** The name as typed, trimmed. */
  name: string;
  /** The declared expertise. */
  expertise: string;
  /** When the reviewer was added (stored text, UTC). */
  created_at: string;
  /** When they agreed to the current consent text (stored text, UTC); null when they have not, withdrew, or agreed to an earlier text. */
  consented_at: string | null;
  /** Whether the consent they gave was to an earlier text, so the next export asks again. */
  consent_outdated: boolean;
  /** Whether their name may be written into an exported file. */
  name_in_export: boolean;
  /** Whether they are blind to the machine's verdicts. */
  blind: boolean;
}
/** What an export of appraisals came to; it never names the file. */
export type ExportOutcome =
  | {
      /** Nothing to send, so no dialog was shown. */
      status: "nothing_new";
      /** When the reviewer last exported (`YYYY-MM-DDTHH:MM:SSZ`), null when never. */
      last: string | null;
    }
  | {
      /** The save dialog was closed; nothing was written. */
      status: "cancelled";
    }
  | {
      /** The file is written and the export recorded. */
      status: "written";
      /** How many appraisals the file holds. */
      appraisals: number;
      /** How many machine runs the file holds. */
      runs: number;
      /** How many answers were left out because the rules no longer allow them. */
      left_out: number;
    };
/** One appraisal file imported from another reviewer; Rust keeps its text and the reviewer's whole ID. */
export interface ImportedFile {
  /** The import's id, passed back to remove it. */
  id: number;
  /** The reviewer's name when the file carries it, otherwise *Reviewer* and the start of their ID. */
  label: string;
  /** Their expertise when they exported, by slug. */
  expertise: string;
  /** When they exported it (`YYYY-MM-DDTHH:MM:SSZ`). */
  exported_at: string;
  /** How many appraisals it holds. */
  appraisals: number;
  /** How many machine runs it holds. */
  runs: number;
  /** How many of its records are under RoB 2 rules the app did not know at the import, so they were not checked. */
  rules_not_checked: number;
  /** When it was imported (stored text, UTC). */
  imported_at: string;
}
/** What importing one chosen file came to. */
export type ImportOutcome =
  | {
      /** The file is kept. */
      status: "imported";
      /** The file's name. */
      name: string;
    }
  | {
      /** The same bytes were imported before; nothing changed. */
      status: "already_imported";
      /** The file's name. */
      name: string;
      /** When the earlier import was (stored text, UTC). */
      imported_at: string;
    }
  | {
      /** The file could not be read or stored, is too large, or was refused; nothing of it is kept. */
      status: "not_imported";
      /** The file's name. */
      name: string;
      /** Why, in words. */
      reason: string;
    };
/** A rater of the agreement report. */
export interface AgreementRater {
  /** Whether it is a machine: a model under one RoB 2 prompt version. */
  machine: boolean;
  /** The model and its prompt version, or the reviewer's name (else *Reviewer* and the start of their ID). */
  label: string;
  /** Whether it is the reviewer appraising now. */
  own: boolean;
}
/** A paper of the agreement report, by the identifiers its records carry (more than one of a kind when they disagree). */
export interface AgreementPaper {
  /** PubMed IDs. */
  pmids: string[];
  /** Preprint accessions. */
  pprs: string[];
  /** DOIs. */
  dois: string[];
  /** PMC IDs. */
  pmc_ids: string[];
  /** The first title its records carry. */
  title: string | null;
  /** The SHA-256 of each text its records rest on. */
  texts: string[];
}
/** One item compared: the overall verdict, a domain verdict or a signalling question. */
export interface AgreementItem {
  /** `overall`, `D1` or `1.1`. */
  item: string;
  /** The question's wording; null for a verdict. */
  question: string | null;
  /** The values it takes, in the order of a tally's rows and columns. */
  values: string[];
}
/** One item's values from two sides, counted against each other. */
export interface AgreementTally {
  /** The papers with a comparison, as indices into the report's `papers`. */
  papers: number[];
  /** `counts[i][j]`: how often A gave value i and B value j. */
  counts: number[][];
  /** How often only A gave a value. */
  only_a: number;
  /** How often only B did. */
  only_b: number;
  /** How many comparisons rest on two different texts of the paper. */
  text_differs: number;
}
/** The figures bmlib reads off a tally. */
export interface AgreementReading {
  /** How often both gave a value. */
  comparisons: number;
  /** How often it was the same value. */
  same: number;
  /** For a question, the same with *Probably yes* read as *Yes* and *Probably no* as *No*; null for a verdict. */
  same_collapsed: number | null;
  /** How often A's value points to more risk than B's. */
  a_higher_risk: number;
  /** How often B's points to more than A's. */
  b_higher_risk: number;
  /** For a question, how often exactly one side said *No information*; null for a verdict. */
  ni_against_answer: number | null;
}
/** One item of an agreement table. */
export interface AgreementRow {
  /** The item, one of the report's `items`. */
  item: string;
  /** A's values against B's. */
  tally: AgreementTally;
  /** The figures read off it. */
  reading: AgreementReading;
}
/** Which classes of rater a table compares: machines (A) with humans (B), two machines, or humans. */
export type AgreementKind = "mixed" | "machines" | "humans";
/** One table: a pair of raters, or several pairs added up. */
export interface AgreementGroup {
  /** Which classes it compares. */
  kind: AgreementKind;
  /** The raters on side A, as indices into the report's `raters`; a machine with itself has its older run here. */
  a: number[];
  /** The raters on side B; for all pairs of humans, the same as `a`. */
  b: number[];
  /** Whether it shows while no rater or pair is chosen. */
  overview: boolean;
  /** Whether A and B are told apart, so a direction means something. */
  directed: boolean;
  /** Each item either side gave a value for, in order. */
  rows: AgreementRow[];
}
/** How often a reviewer departed from the verdicts RoB 2's rules derived. */
export interface AgreementConformance {
  /** The reviewer, an index into the report's `raters`. */
  rater: number;
  /** Domain verdicts with a derived one. */
  domain_verdicts: number;
  /** Those that depart from it. */
  domain_departures: number;
  /** Overall verdicts with a derived one. */
  overall_verdicts: number;
  /** Those that depart from it. */
  overall_departures: number;
}
/** Something that was not compared. */
export interface AgreementLeftOut {
  /** Why, by bmlib's name (`LEFT_OUT_LABELS`). */
  reason: string;
  /** The paper, an index into the report's `papers`. */
  paper: number;
  /** Whose it is, as indices into the report's `raters`. */
  raters: number[];
  /** The UUIDs of the appraisals and runs concerned. */
  records: string[];
  /** The outcome, where the reason is about one. */
  outcome: { name: string; timepoint: string | null } | null;
}
/** How far the raters of the imported files and the reviewer appraising now agree. */
export interface AgreementReport {
  /** How many imported files it rests on. */
  files: number;
  /** Every rater, the machines first. */
  raters: AgreementRater[];
  /** Every paper a record is about. */
  papers: AgreementPaper[];
  /** The items, in the order to show them. */
  items: AgreementItem[];
  /** Every table the screen can show. */
  groups: AgreementGroup[];
  /** Each reviewer's departures from the derived verdicts. */
  conformance: AgreementConformance[];
  /** What was not compared, and why. */
  left_out: AgreementLeftOut[];
  /** How many of the reviewer's own answers were left out because the rules no longer allow them. */
  own_left_out: number;
  /** Why this install's own records are not in the report; null when they are. */
  own_error: string | null;
}
/** What the agreement screen opens with. */
export type AgreementView =
  | {
      /** An open blind appraisal of a paper the imported files hold comes first; nothing is shown. */
      status: "withheld";
      /** Those papers. */
      papers: AgreementPaper[];
    }
  | {
      /** The files hold papers not yet marked for the reviewer: they are told first; nothing is marked yet. */
      status: "notice";
      /** How many papers. */
      papers: number;
    }
  | {
      /** The report; every paper the files hold is marked as seen. */
      status: "report";
      /** The report. */
      report: AgreementReport;
    };
/** The reviewers, who is current, and whether to ask the reader to choose. */
export interface ReviewersView {
  /** Every reviewer, oldest first. */
  reviewers: Reviewer[];
  /** The current reviewer's id (appraising once this launch's choice is made), if the setting names one. */
  current: number | null;
  /** Whether the reader must choose who is appraising before the tab opens. */
  ask: boolean;
  /** What a reviewer agrees to before their appraisals are exported. */
  consent_text: string;
}
/** Everything the Evidence weight tab opens with. */
export interface EvidenceView {
  /** The paper's latest text, the one a run goes to. */
  canonical_id: number;
  /** The newest run on that text the reviewer may be served, if there is one and it can be read; null too when it is sent as `unshown_run`. */
  current: EvidenceRunView | null;
  /** Why the newest run on that text cannot be read (`current` is then null); the run stays stored. */
  current_error: string | null;
  /** Every other run in the reviewer's list, newest first. */
  earlier: EvidenceRunSummary[];
  /** The reviewer's newest appraisal of the paper (open, or set aside when none is open). */
  appraisal: AppraisalSummary | null;
  /** The reviewer's open appraisal of the paper whose row cannot be read (`appraisal` is then null): it can still be set aside. */
  appraisal_error: DamagedAppraisal | null;
  /** Whether any run of the paper was shown to the reviewer with a RoB 2 result: then they are offered no blind appraisal. */
  any_shown: boolean;
  /** Whether the reviewer has seen the paper on the Agreement screen: an appraisal they start is then not blind, and the choice says so. */
  seen_in_agreement: boolean;
  /** The reviewer's setting *Blind me to the machine's verdicts*: off, the tab opens on the runs with no choice offered. */
  blind: boolean;
  /**
   * The id of what would be `current`, sent in its place beside the choice or an appraisal when it holds a RoB 2 result
   * this reviewer was never shown: it is fetched (`evidenceRun`, which records it shown) only once the machine's side shows.
   */
  unshown_run: number | null;
}
/** How an Overview axis's values are placed, mirroring Rust's `AxisScale`. */
export type AxisScale = { kind: "categories"; categories: string[] } | { kind: "share" };
/** One axis of an Overview radar. */
export interface AxisSpec {
  /** `D1`, `overall`, a PRISMA section's wire string, and so on. */
  key: string;
  scale: AxisScale;
}
/**
 * One shape's value on one axis: no point, and the polygon breaks, when `not_assessed` or
 * `unreadable` (a stored value the axis's scale does not know, named in the table).
 */
export type AxisValue =
  | { kind: "category"; value: string; position: number }
  | { kind: "share"; share: number }
  | { kind: "not_assessed" }
  | { kind: "unreadable"; value: string };
/** Where an Overview shape comes from: the reviewer's own appraisal, or a model's run. */
export type ShapeSource =
  | { kind: "reference" }
  | { kind: "run"; run_id: number; model: string; earlier_rules: boolean; complete: boolean };
/** One polygon: `values[i]` is the radar's `axes[i]`'s. */
export interface OverviewShape {
  source: ShapeSource;
  values: AxisValue[];
}
/** The tab an Overview radar's own axes belong to (all but the two paper-level ones). */
export type RadarTab = { kind: "evidence" } | { kind: "prisma" };
/** A tab an Overview click opens: a radar's own, or the Transparency tab from the transparency axis. */
export type OverviewTarget = RadarTab["kind"] | "transparency";
/** The outcome a trial radar is for. */
export interface RadarOutcome {
  name: string;
  timepoint: string | null;
}
/** One Overview radar: a trial's per outcome (`outcome` set), or the PRISMA one. */
export interface OverviewRadar {
  tab: RadarTab;
  outcome: RadarOutcome | null;
  axes: AxisSpec[];
  shapes: OverviewShape[];
}
/** Something said under the radars about a run that draws no shape, or not all of one. */
export type OverviewNote =
  | { kind: "not_covered"; model: string; design: string | null }
  | { kind: "no_primary_outcome"; model: string }
  | { kind: "other_outcomes"; model: string; outcomes: RadarOutcome[] }
  | { kind: "not_suitable"; model: string }
  | { kind: "nothing_assessed"; model: string; tab: RadarTab }
  | { kind: "unreadable"; model: string; tab: RadarTab; error: string }
  | { kind: "reference_unreadable"; error: string }
  | { kind: "transparency_unreadable"; model: string; error: string };
/**
 * One model's newest transparency run on the paper's latest text (design 2026-12-09, §6): what its
 * shapes take on the transparency axis, and the run itself. The value is a gap while the run is not
 * complete, or when it is complete with a statement unanswered or none applicable, and unreadable
 * when the run holds a judgement the share does not know.
 */
export interface OverviewTransparency {
  value: AxisValue;
  run: TransparencyRunView;
}
/** Everything the Overview tab opens with. */
export interface OverviewView {
  /** The paper's latest text: only runs on it are drawn. */
  canonical_id: number;
  /** The reviewer's setting *Blind me to the machine's verdicts*. */
  blind: boolean;
  /** Whether an open appraisal not yet saved withholds every Evidence weight run. */
  withheld: boolean;
  /** The models, sorted, of the judged runs hidden while the reviewer is blind on the paper: names only. */
  hidden: string[];
  /** The trial radars (in the reference's outcome order), then the PRISMA one. */
  radars: OverviewRadar[];
  notes: OverviewNote[];
  /** The paper's retraction status, the last axis of every radar, shown even with no radar. */
  retraction: RetractionView;
  /** Each model's newest transparency run on the latest text, sorted by model; listed even with no shape or radar. */
  transparency: OverviewTransparency[];
}
/** What the last refresh of the Retraction Watch database could not do (the status line). */
export interface RetractionWatchStatus {
  /** Why the download failed or was refused, or the earlier failure it waits on. */
  error: string | null;
  /** Lesser things: a copy skipped, a removal that failed, notice kinds not known. */
  problems: string[];
}
/** Where a retraction notice came from (bmlib's `RetractionSource`). */
export type RetractionSource =
  | "retraction_watch_export"
  | "crossref_retraction_watch"
  | "crossref_publisher"
  | "pubmed_label";
/** One source's statement about a paper (bmlib's `RetractionEvidence`); `date` is ISO, whole or in part. */
export interface RetractionEvidence {
  source: RetractionSource;
  /** bmlib's `RetractionKind`, snake case (`retraction`, `expression_of_concern`, …). */
  kind: string;
  date: string | null;
  notice_doi: string | null;
  record_id: string | null;
  /** The source's own spelling of the kind. */
  raw_kind: string | null;
}
/** A lookup that did not answer about the paper (design 2026-12-08, §5.5). */
export type Unanswered =
  | { kind: "no_copy"; why: string }
  | { kind: "no_identifier" }
  | { kind: "unread_notice"; source: string }
  | { kind: "no_doi" }
  | { kind: "not_asked" }
  | { kind: "no_email" }
  | { kind: "crossref_unreachable"; why: string }
  | { kind: "crossref_not_known" }
  | { kind: "label_not_looked_up" };
/** Where the paper's retraction status stands. */
export type RetractionState =
  /** No Retraction Watch index yet this launch: no verdict at all. */
  | { kind: "waiting" }
  /** No index, and no contact email to download one with. */
  | { kind: "no_email" }
  /** bmlib's verdict: `retracted`, `concern`, `clear` or `unchecked`. */
  | {
      kind: "judged";
      status: "retracted" | "concern" | "clear" | "unchecked";
      deciding: RetractionEvidence | null;
      unanswered: Unanswered[];
    };
/** The paper's retraction status as the Overview shows it. */
export interface RetractionView {
  /** Its value on the retraction axis; unchecked or no verdict yet is a gap. */
  value: AxisValue;
  state: RetractionState;
  /** The download day of the Retraction Watch copy used. */
  data_as_of: string | null;
  /** Whether `checkRetraction` has something to ask (Crossref, or the record's types). */
  check_due: boolean;
}
/** What arrives while an evidence weight run works. */
export type EvidenceEvent =
  /**
   * A step has begun, named by its progress label: `done` steps are done
   * and `failed` have failed before it, of `total` planned (null until
   * RoB 2 is planned).
   */
  | { kind: "step"; label: string; done: number; failed: number; total: number | null }
  /** Batch `batch` of `batches` of a condensation is being condensed. */
  | { kind: "condensing"; batch: number; batches: number; level: number }
  /** The condensation has ended, whether it succeeded or failed. */
  | { kind: "condensed" }
  /** A stage of bmlib's this version does not know, in bmlib's words. */
  | { kind: "other"; stage: string; message: string };
/** Where an appraisal stands, mirroring Rust's `AppraisalState`. */
export const APPRAISAL_STATES = ["confirming", "answering", "saved", "not_covered"] as const;
/** A paper's appraisal as the Evidence weight tab's opening view names it. */
export interface AppraisalSummary {
  /** The appraisal's id. */
  id: number;
  /** Where it stands. */
  state: (typeof APPRAISAL_STATES)[number];
  /** Whether it counts as blind. */
  blind: boolean;
  /** Whether it was set aside. */
  set_aside: boolean;
}
/** The reviewer's newest appraisal of the paper when its row cannot be read (a design bmlib no longer knows, a mistyped value). */
export interface DamagedAppraisal {
  /** The appraisal's id, so it can still be set aside. */
  id: number;
  /** Why its row cannot be read. */
  error: string;
}
/** One signalling question of the reader's version, with what they gave. */
export interface QuestionView {
  /** RoB 2's number (`2.3`). */
  question_id: string;
  /** Whether today's rules ask it; false: *An answer to a question this version of the rules no longer has.* */
  known: boolean;
  /** The question (bmlib's wording, first line); empty when not known. */
  headline: string;
  /** The rest of bmlib's wording: *Look in* and the answer definitions. */
  details: string;
  /** Whether it applies given the earlier answers; greyed otherwise. */
  applicable: boolean;
  /** The answers it allows (`Y`, `PY`, `PN`, `N`, `NI`; no `NI` on 3.2). */
  allowed: string[];
  /** The reader's answer as stored, counted or not. */
  answer: string | null;
  /** The sentence the answer rests on, in UTF-16 units of the appraisal's text. */
  mark: Utf16Span | null;
  /** *I also used: protocol*. */
  protocol: boolean;
  /** *I also used: registry*. */
  registry: boolean;
  /** *I also used: supplement*. */
  supplement: boolean;
}
/** A verdict that departs from RoB 2's rules on its own inputs. */
export interface DepartureView {
  /** The domain (`D1` … `D5`); null for an outcome's overall verdict. */
  domain: string | null;
  /** The outcome's index; null for D1. */
  outcome: number | null;
  /** The verdict given. */
  given: string;
  /** The verdict the rules give. */
  rules: string;
}
/** One domain of the reader's version. */
export interface ReaderDomainView {
  /** The domain (`D1` … `D5`). */
  domain: string;
  /** Its title, in bmlib's words. */
  name: string;
  /** Its questions in RoB 2's order, then any answer to a question the rules no longer have. */
  questions: QuestionView[];
  /** The verdict the rules gave the answers. */
  derived: string | null;
  /** The reader's own verdict over it. */
  override: string | null;
  /** The verdict as the reader leaves it. */
  verdict: string | null;
  /** The reader's note. */
  note: string | null;
  /** Its departure from the rules, when checked (current rules) and it departs. */
  departure: DepartureView | null;
}
/** One confirmed outcome in the reader's version. */
export interface ReaderOutcomeView {
  /** Its index among the confirmed outcomes, from 0. */
  index: number;
  /** Its confirmed name. */
  name: string;
  /** When it was measured. */
  timepoint: string | null;
  /** Its confirmed result. */
  result: ResultView | null;
  /** D2 to D5, in order. */
  domains: ReaderDomainView[];
  /** Whether the escalation question is asked. */
  needs_escalation: boolean;
  /** The reader's answer to it. */
  escalate: boolean | null;
  /** The overall verdict the rules gave. */
  derived_overall: string | null;
  /** The reader's own overall verdict. */
  override_overall: string | null;
  /** The overall verdict as the reader leaves it. */
  overall: string | null;
  /** The reader's ladder; its weight is their number. */
  ladder: LadderView | null;
  /** Why no ladder was built from the reader's overall verdict. */
  ladder_error: string | null;
  /** The overall verdict's departure from the rules. */
  overall_departure: DepartureView | null;
}
/** One version of the reader's record. */
export interface VersionView {
  /** 0 for the first record, then *after reveal 1*, 2, …. */
  number: number;
  /** Whether an edit writes to it now. */
  editable: boolean;
  /** When it was frozen (the first record's save). */
  frozen_at: string | null;
  /** When it was closed (*Done revising*). */
  closed_at: string | null;
  /** Whether it was made under earlier rules: *Not checked (earlier rules).* */
  earlier_rules: boolean;
  /** Whether every question that applies, and each escalation asked, is answered. */
  complete: boolean;
  /** D1, judged once for the trial. */
  study: ReaderDomainView;
  /** The confirmed outcomes, in order. */
  outcomes: ReaderOutcomeView[];
}
/** The paired machine run as the appraisal shows it: before the reveal, counts and neutral failures only. */
export interface MachineView {
  /** The latest paired run; null before one is made. */
  run_id: number | null;
  /** Its steps done. */
  done_steps: number;
  /** Its steps planned so far. */
  total_steps: number;
  /** Whether another evidence run holds the slot: *The machine's assessment waits for another paper's run.* */
  running_elsewhere: boolean;
  /**
   * Its failed steps with their neutral messages: before the reveal each is
   * named by Rust's `HIDDEN_STEP_LABEL`, after it by its progress label.
   */
  failed: NamedErrorView[];
  /** Whether it was made under earlier rules: only *Run the machine again on these outcomes*. */
  earlier_rules: boolean;
  /** Whether it stopped because its outcomes left no room in the window. */
  too_long: boolean;
  /** The run's own view; non-null only once the appraisal is revealed. */
  revealed: EvidenceRunView | null;
  /** The machine's departures (a defect); empty unless revealed and under the current rules. */
  departures: DepartureView[];
}
/** One signalling question side by side. */
export interface CompareRowView {
  /** The domain (`D1` … `D5`). */
  domain: string;
  /** RoB 2's number. */
  question_id: string;
  /** Whether today's rules ask it; false: the reader's stored answer to a question a re-pin dropped, never a difference. */
  known: boolean;
  /** The reader's answer, when it counts (on a row not known, as stored). */
  reader: string | null;
  /** The machine's answer, once its domain is done. */
  machine: string | null;
  /** Whether both answered and their answers differ; a side with no answer is no disagreement. */
  differs: boolean;
}
/** One confirmed outcome's questions side by side: D1's, then its D2–D5's. */
export interface CompareOutcomeView {
  /** The outcome's index. */
  index: number;
  /** Every question either rater answered, in RoB 2's order. */
  questions: CompareRowView[];
}
/** The reader's version against the paired run, once revealed. */
export interface CompareView {
  /** Per confirmed outcome. */
  outcomes: CompareOutcomeView[];
}
/** One outcome the machine proposed. */
export interface ProposedOutcomeView {
  /** The outcome as the paper names it. */
  name: string;
  /** When it was measured. */
  timepoint: string | null;
  /** Its reported effect. */
  result: ResultView | null;
  /** Why its reported effect was refused. */
  result_error: string | null;
  /** The quotes naming it. */
  quotes: QuotesView;
}
/** The machine's proposals, which steps 1 and 2 confirm. */
export interface ProposalsView {
  /** The proposed design with its quotes. */
  design: DesignView;
  /** The proposed primary outcomes; empty until their step is done. */
  outcomes: ProposedOutcomeView[];
}
/** One outcome as the reader confirmed it. */
export interface ConfirmedOutcomeView {
  /** The proposed outcome it came from; null for one the reader added. */
  from_proposed: number | null;
  /** Its name. */
  name: string;
  /** When it was measured. */
  timepoint: string | null;
  /** Its result. */
  result: ResultView | null;
}
/** What the reader confirmed; a design not covered is named from here, never from the proposal. */
export interface ConfirmedView {
  /** The design's bmlib name. */
  design: string;
  /** A randomised trial's layout. */
  rct_layout: string | null;
  /** The confirmed outcomes, in order. */
  outcomes: ConfirmedOutcomeView[];
}
/** One version in the version picker. */
export interface VersionSummary {
  /** Its number. */
  number: number;
  /** When it was frozen. */
  frozen_at: string | null;
  /** When it was closed. */
  closed_at: string | null;
}
/** Everything the appraisal pane shows. */
export interface AppraisalView {
  /** The appraisal's id. */
  id: number;
  /** The paper text its spans point into. */
  canonical_id: number;
  /** Where it stands. */
  state: (typeof APPRAISAL_STATES)[number];
  /** Whether it counts as blind. */
  blind: boolean;
  /** When it was started. */
  started_at: string;
  /** When the machine's verdict was first shown. */
  revealed_at: string | null;
  /** When the first record was saved. */
  saved_at: string | null;
  /** When it was set aside. */
  set_aside_at: string | null;
  /** The machine's design and outcome proposals, once its design is stored. */
  proposals: ProposalsView | null;
  /** What the reader confirmed, once confirmed. */
  confirmed: ConfirmedView | null;
  /** Every version, first record first. */
  versions: VersionSummary[];
  /** The version shown. */
  version: VersionView;
  /** The paired run. */
  machine: MachineView;
  /** Both raters side by side; non-null only once revealed. */
  compare: CompareView | null;
}
/**
 * What arrives while an appraisal's paired run works: its counts (steps done,
 * failed and planned), or `unread` when they could not be read just now
 * (#202; the reason is in the log only, as it may quote what the run found).
 */
export type AppraisalEvent = { kind: "progress"; done: number; failed: number; total: number } | { kind: "unread" };
/** One outcome as the reader confirms it. */
export interface ConfirmedOutcomeInput {
  /** The proposed outcome it came from; null for one the reader added. */
  from_proposed: number | null;
  /** Its name. */
  name: string;
  /** When it was measured. */
  timepoint: string | null;
  /** Its result. */
  result: ResultView | null;
}
/** What the reader confirms in steps 1 and 2. */
export interface ConfirmInput {
  /** The design's bmlib name. */
  design: string;
  /** A randomised trial's layout; null for any other design. */
  rct_layout: string | null;
  /** The confirmed outcomes, in the order they are appraised. */
  outcomes: ConfirmedOutcomeInput[];
}
/** Where a question's edit goes: D1 with no outcome, D2–D5 with a confirmed outcome's index. */
interface QuestionAt {
  /** The domain (`D1` … `D5`). */
  domain: string;
  /** The confirmed outcome's index; null for D1. */
  outcome: number | null;
  /** RoB 2's number (`2.3`). */
  question_id: string;
}
/** One write of the reader to their appraisal. */
export type AppraisalEdit =
  /** An answer; null clears it. */
  | ({ kind: "answer"; answer: string | null } & QuestionAt)
  /** The sentence the answer rests on, in UTF-16 units of the paper's text; null clears it. */
  | ({ kind: "mark"; span: Utf16Span | null } & QuestionAt)
  /** *I also used: protocol / registry / supplement*. */
  | ({ kind: "sources"; protocol: boolean; registry: boolean; supplement: boolean } & QuestionAt)
  /** The reader's own verdict on a domain; null clears it. */
  | { kind: "override"; domain: string; outcome: number | null; judgement: string | null }
  /** The answer to an outcome's escalation question; null clears it. */
  | { kind: "escalate"; outcome: number; escalate: boolean | null }
  /** The reader's own overall verdict on an outcome; null clears it. */
  | { kind: "overall_override"; outcome: number; judgement: string | null }
  /** A note on a domain; null clears it. */
  | { kind: "note"; domain: string; outcome: number | null; note: string | null };
/** Every place a provider's key can come from, mirroring Rust's `KeySource`. */
export const KEY_SOURCES = ["keychain", "env"] as const;
/** One model provider as Settings shows it; whether a key exists, never the key. */
export interface ProviderInfo {
  /** The provider's name (the part before the first `:` of a model string). */
  name: string;
  /** The model used when none is named. */
  default_model: string;
  /** Whether the provider cannot be used without a key. */
  needs_key: boolean;
  /** Whether a key is available, from the keychain or the environment. */
  has_key: boolean;
  /** Where that key comes from (the keychain wins); null when there is none. */
  key_source: (typeof KEY_SOURCES)[number] | null;
  /** The environment variable that can supply the key. */
  key_env: string | null;
}
/** Everything Settings shows about the model. */
export interface LlmSettings {
  /** The chosen `provider:model`, if any. */
  model: string | null;
  /** The user's context-window limit in tokens, if set. */
  context_tokens: number | null;
  /** Every provider bmlib supports. */
  providers: ProviderInfo[];
  /** Set when the keychain could not be read (then `has_key` reflects the environment only). */
  keychain_error: string | null;
}
/** Whether the search model is on this device. */
export interface EmbedderStatus {
  /** True when it is downloaded (and checked). */
  downloaded: boolean;
  /** The download's size in bytes. */
  size_bytes: number;
  /** Whether the device is on mobile data, where the download asks once more (always false off a phone or tablet). */
  expensive_network: boolean;
}
/** How far the search-model download has got, in bytes. */
export interface DownloadProgress {
  /** Bytes received so far. */
  done: number;
  /** Bytes in all. */
  total: number;
}
/** Every `CommandError` kind, mirroring Rust's `ErrorKind` (`contract.test.ts` checks it against the fixture). */
export const ERROR_KINDS = [
  "invalid_input",
  "too_large",
  "unsupported_format",
  "undecodable",
  "needs_email",
  "needs_model",
  "needs_api_key",
  "needs_embedder",
  "not_full_text",
  "llm",
  "cancelled",
  "storage",
  "unreadable",
  "internal",
] as const;
/** What a rejected command carries. */
export interface CommandError {
  /** A stable machine-readable category. */
  kind: (typeof ERROR_KINDS)[number];
  /** A message the user can read. */
  message: string;
}

/** Whether `k` is one of Rust's error kinds. */
function isErrorKind(k: unknown): k is CommandError["kind"] {
  return (ERROR_KINDS as readonly unknown[]).includes(k);
}

/** A rejection's text: an object as JSON (never "[object Object]"), anything else as `String` gives it. */
function rejectionText(e: unknown): string {
  if (e === null || typeof e !== "object" || e instanceof Error) return String(e);
  try {
    return JSON.stringify(e);
  } catch {
    return String(e); // circular or BigInt: the plain form is all there is
  }
}

/**
 * Turns anything a rejected `invoke` threw into a `CommandError` to show.
 * Only a known kind with a string message passes as Rust's; an unknown kind
 * becomes `internal` with its name kept in the message.
 */
export function toCommandError(e: unknown): CommandError {
  if (e && typeof e === "object" && "kind" in e && "message" in e && typeof e.message === "string") {
    if (isErrorKind(e.kind)) return e as CommandError;
    return { kind: "internal", message: `${e.message} (unknown error kind ${JSON.stringify(e.kind)})` };
  }
  return { kind: "internal", message: rejectionText(e) };
}

/**
 * Writes a failure to the app's log file. Rust already logs the errors it
 * raises; logging every failure here also catches the rest (IPC, dialog and
 * import failures). Never throws.
 */
export function logFailure(where: string, err: CommandError): void {
  import("@tauri-apps/plugin-log")
    .then(({ error }) => error(`frontend ${where} (${err.kind}): ${err.message}`))
    .catch((e) => console.error("could not write to the log:", e, err));
}

/** A file the user chose or dropped, as Rust granted it: the webview can only pass the grant back, never a path. */
export interface GrantedFile {
  /** The grant to pass to `openFile` / `attachFile`; good once. */
  id: number;
  /** The file's name, for display. */
  name: string;
}
/** Opens a file chosen in the dialog or dropped on the window, by its grant. */
export const openFile = (grant: number) => invoke<OpenOutcome>("open_file", { grant });
/** Opens pasted text as a new paper. */
export const openPaste = (text: string) => invoke<OpenOutcome>("open_paste", { text });
/** Opens a PMID, DOI or PMC ID as typed (Rust validates it). */
export const openIdentifier = (input: string) => invoke<OpenOutcome>("open_identifier", { input });
/**
 * Stops the running identifier lookup; it then rejects with kind `cancelled`,
 * unless it was reopening a stored paper or already saving the result.
 * Resolves false when no lookup was registered (send it with `stopWhilePending`).
 */
export const cancelLookup = () => invoke<boolean>("cancel_lookup");
/** Gives a stored paper its full text from a file. */
export const attachFile = (paperId: string, grant: number) =>
  invoke<OpenOutcome>("attach_file", { paperId, grant });
/** Gives a stored paper its full text from pasted text. */
export const attachPaste = (paperId: string, text: string) =>
  invoke<OpenOutcome>("attach_paste", { paperId, text });
/** Reopens a stored paper from the recent list (offline). */
export const reopenPaper = (paperId: string) => invoke<OpenOutcome>("reopen_paper", { paperId });
/** The papers opened so far, most recent first. */
export const recentPapers = () => invoke<PaperSummary[]>("recent_papers");
/** The paper's text and spans, ready to render. */
export const paperView = (paperId: string) => invoke<PaperView>("paper_view", { paperId });
/** The PDF for the Original tab, as raw bytes: the text's own, else the one kept beside its JATS (rejects when there is neither). */
export const originalPdf = (paperId: string) => invoke<ArrayBuffer>("original_pdf", { paperId });
/** Records that the user confirmed the text they saw (`PaperView.canonical_id`) is the whole paper. */
export const confirmFullText = (paperId: string, canonicalId: number) =>
  invoke<void>("confirm_full_text", { paperId, canonicalId });
/** The stored contact email, or null if none was saved. */
export const getContactEmail = () => invoke<string | null>("get_contact_email");
/** Saves the contact email the full-text services ask for. */
export const setContactEmail = (email: string) => invoke<void>("set_contact_email", { email });
/** Whether a document contradicting its stored paper opens as a paper of its own (a debugging setting). */
export const getKeepMismatched = () => invoke<boolean>("get_keep_mismatched");
/** Turns that debugging setting on or off. */
export const setKeepMismatched = (keep: boolean) => invoke<void>("set_keep_mismatched", { keep });

/**
 * Asks a question of the paper with the model chosen in Settings; indexing
 * progress and the answer's text arrive at `onEvent` as they come. Resolves
 * to the conversation with the new turn; rejects with `needs_model`,
 * `needs_api_key` (no key, or one the provider refused), `needs_embedder`,
 * `not_full_text`, `invalid_input` (the provider has no such model, or the
 * paper's text was replaced while it asked: asking again uses the new one),
 * `llm`, `cancelled`, ….
 */
export const ask = (paperId: string, question: string, onEvent: (event: AnswerEvent) => void) =>
  invoke<ConversationView>("ask", { paperId, question, onEvent: new Channel(onEvent) });
/**
 * Stops the running answer; it is kept as a `stopped` turn, or, with no text yet, `ask` rejects with
 * `cancelled`. Resolves to whether an answer was running (see `stopWhilePending`).
 */
export const stopAnswer = () => invoke<boolean>("stop_answer");
/** Starts a new conversation on the paper's latest text. */
export const newConversation = (paperId: string) =>
  invoke<ConversationView>("new_conversation", { paperId });
/** What the Interrogator tab opens with. */
export const interrogator = (paperId: string) => invoke<InterrogatorView>("interrogator", { paperId });
/** One stored conversation with its turns. */
export const conversation = (conversationId: number) =>
  invoke<ConversationView>("conversation", { conversationId });
/** The paper view of one of the paper's texts (an earlier conversation's `canonical_id`). */
export const paperViewAt = (paperId: string, canonicalId: number) =>
  invoke<PaperView>("paper_view_at", { paperId, canonicalId });
/** What the PICO tab opens with; never runs anything. */
export const pico = (paperId: string) => invoke<PicoView>("pico", { paperId });
/** One stored PICO run (an earlier one, from the tab's list). */
export const picoRun = (runId: number) => invoke<PicoRunView>("pico_run", { runId });
/**
 * Runs PICO on the paper with the model chosen in Settings (`force` skips the
 * suitability check). Resolves to the tab's view; rejects with `needs_model`,
 * `needs_api_key`, `not_full_text`, `invalid_input` (a window too small, or a
 * run already going), `llm`, `cancelled`, …. A long paper's condensation reports to `onEvent`.
 */
export const runPico = (paperId: string, force: boolean, onEvent: (event: PicoEvent) => void) =>
  invoke<PicoView>("run_pico", { paperId, force, onEvent: new Channel(onEvent) });
/**
 * Stops the running PICO extraction before its next model call; `runPico` then rejects with
 * `cancelled`. Resolves to whether a run was going (see `stopWhilePending`).
 */
export const stopPico = () => invoke<boolean>("stop_pico");
/** What the PRISMA tab opens with; never runs anything. */
export const prisma = (paperId: string) => invoke<PrismaView>("prisma", { paperId });
/** One stored PRISMA run (an earlier one, from the tab's list). */
export const prismaRun = (runId: number) => invoke<PrismaRunView>("prisma_run", { runId });
/**
 * Runs PRISMA 2020 on the paper and resolves to the tab's view. With
 * `continueRun` null, a new run with the model chosen in Settings (`force`
 * skips the suitability check); with a run's id, the parts that run has left,
 * on its own model and text. Rejects with `needs_model`, `needs_api_key`,
 * `not_full_text`, `invalid_input` (a window or reply room too small, a run not
 * stored, or a run already going), `llm`, `cancelled`, …; the parts finished
 * before a stop or failure are kept. Parts and condensations report to `onEvent`.
 */
export const runPrisma = (
  paperId: string,
  force: boolean,
  continueRun: number | null,
  onEvent: (event: PrismaEvent) => void,
) => invoke<PrismaView>("run_prisma", { paperId, force, continueRun, onEvent: new Channel(onEvent) });
/**
 * Stops the running PRISMA assessment before its next model call; `runPrisma`
 * then rejects with `cancelled`. Resolves to whether a run was going (see `stopWhilePending`).
 */
export const stopPrisma = () => invoke<boolean>("stop_prisma");
/** What the Transparency tab opens with; never runs anything. */
export const transparency = (paperId: string) => invoke<TransparencyView>("transparency", { paperId });
/** One stored transparency run (an earlier one, from the tab's list). */
export const transparencyRun = (runId: number) => invoke<TransparencyRunView>("transparency_run", { runId });
/**
 * Assesses the paper's transparency statements and resolves to the tab's view.
 * With `continueRun` null, a new run with the model chosen in Settings; with a
 * run's id, the steps that run has left, on its own model and text. Rejects
 * with `needs_model`, `needs_api_key`, `not_full_text`, `invalid_input` (a
 * window too small, a run not stored or on an earlier prompt, or a run
 * already going), `llm`, `cancelled`, …; the steps finished before a stop or
 * failure are kept. Steps and condensations report to `onEvent`.
 */
export const runTransparency = (
  paperId: string,
  continueRun: number | null,
  onEvent: (event: TransparencyEvent) => void,
) => invoke<TransparencyView>("run_transparency", { paperId, continueRun, onEvent: new Channel(onEvent) });
/**
 * Stops the running transparency assessment before its next model call;
 * `runTransparency` then rejects with `cancelled`. Resolves to whether a run
 * was going (see `stopWhilePending`).
 */
export const stopTransparency = () => invoke<boolean>("stop_transparency");
/** What the Evidence weight tab opens with; never runs anything. Serving a run with a RoB 2 result records when it was first shown. */
export const evidence = (paperId: string) => invoke<EvidenceView>("evidence", { paperId });
/** One stored evidence run (an earlier one, from the tab's list); recorded as shown, as `evidence`. */
export const evidenceRun = (runId: number) => invoke<EvidenceRunView>("evidence_run", { runId });
/**
 * Assesses the paper's evidence weight and resolves to the tab's view. With
 * `continueRun` null, a new run with the model chosen in Settings; with a run's
 * id, the steps that run has left, on its own model and text. Rejects with
 * `needs_model`, `needs_api_key`, `not_full_text`, `invalid_input` (a window
 * too small, a run made under earlier rules, a run not stored, or a run already
 * going), `llm`, `cancelled`, …; the steps finished before a stop or failure are
 * kept. Steps and condensations report to `onEvent`.
 */
export const runEvidence = (paperId: string, continueRun: number | null, onEvent: (event: EvidenceEvent) => void) =>
  invoke<EvidenceView>("run_evidence", { paperId, continueRun, onEvent: new Channel(onEvent) });
/**
 * Stops the running evidence weight assessment before its next model call;
 * `runEvidence` then rejects with `cancelled`. Resolves to whether a run was going (see `stopWhilePending`).
 */
export const stopEvidence = () => invoke<boolean>("stop_evidence");
/** What the Overview tab opens with; `reveal` shows a blind reviewer the machine's verdict first. Every run drawn with a RoB 2 result is recorded as shown. */
export const overview = (paperId: string, reveal: boolean) => invoke<OverviewView>("overview", { paperId, reveal });
/** Asks Crossref and the record sources what is due about the paper's retraction status, and stores it. */
export const checkRetraction = (paperId: string) => invoke<void>("check_retraction", { paperId });
/** What the last refresh of the Retraction Watch database could not do, for the status line. */
export const retractionWatchStatus = () => invoke<RetractionWatchStatus>("retraction_watch_status");
/** Emitted, with no payload, whenever the Retraction Watch index or its status changes: reread both. */
export const RETRACTION_WATCH_EVENT = "retraction-watch";
/** Calls `cb` on every `RETRACTION_WATCH_EVENT`; resolves to the function that stops listening. */
export const onRetractionWatch = (cb: () => void): Promise<() => void> => listen(RETRACTION_WATCH_EVENT, () => cb());
/** The reviewers of this install, who is current, and whether to ask who is appraising. */
export const reviewers = () => invoke<ReviewersView>("reviewers");
/** Adds a reviewer; `choose` makes them the one appraising (the first ever always is). Refused while an evidence run goes if that would change who is. */
export const addReviewer = (name: string, expertise: string, choose: boolean) =>
  invoke<ReviewersView>("add_reviewer", { name, expertise, choose });
/** Makes a stored reviewer the one appraising now; refused while an evidence run goes unless they already are. */
export const chooseReviewer = (reviewerId: number) => invoke<ReviewersView>("choose_reviewer", { reviewerId });
/** Renames a stored reviewer and sets their declared expertise. */
export const updateReviewer = (reviewerId: number, name: string, expertise: string) =>
  invoke<ReviewersView>("update_reviewer", { reviewerId, name, expertise });
/** Turns a reviewer's blinding to the machine's verdicts on or off. */
export const setReviewerBlinding = (reviewerId: number, blind: boolean) =>
  invoke<ReviewersView>("set_reviewer_blinding", { reviewerId, blind });
/** The reviewer appraising now agrees to the consent text; `nameIncluded` is their tick that their name may be in the file. */
export const giveConsent = (nameIncluded: boolean) => invoke<ReviewersView>("give_consent", { nameIncluded });
/** The reviewer appraising now withdraws their consent: nothing more is exported until they agree again. */
export const withdrawConsent = () => invoke<ReviewersView>("withdraw_consent");
/** Exports the appraisals of the reviewer appraising now to a file they choose in the save dialog (shown by Rust): with `full` everything, else what changed since their last export. */
export const exportAppraisals = (full: boolean) => invoke<ExportOutcome>("export_appraisals", { full });
/** The appraisal files imported from other reviewers, the latest import first. */
export const importedAppraisals = () => invoke<ImportedFile[]>("imported_appraisals");
/** Imports the appraisal files the reader chooses in the file dialog (shown by Rust): what each came to, in order; empty when cancelled. */
export const importAppraisals = () => invoke<ImportOutcome[]>("import_appraisals");
/** Deletes this install's copy of an imported file; the original stays with its reviewer. */
export const removeImportedAppraisals = (importId: number) =>
  invoke<void>("remove_imported_appraisals", { importId });
/** How far raters agree; `open`, the reader's *Open* after the notice, marks every paper the imported files hold as seen by them. */
export const agreement = (open: boolean) => invoke<AgreementView>("agreement", { open });
/** Version `version` of an appraisal (null: the editable one, else the first record); never runs anything. */
export const appraisal = (appraisalId: number, version: number | null) =>
  invoke<AppraisalView>("appraisal", { appraisalId, version });
/** Starts an appraisal of the paper (blind only if no run of it was shown to the reviewer and they have not seen it on the Agreement screen); `runAppraisal` starts its paired run. */
export const startAppraisal = (paperId: string) => invoke<AppraisalView>("start_appraisal", { paperId });
/** Confirms the appraisal's design and primary outcomes (steps 1 and 2). */
export const confirmAppraisal = (appraisalId: number, input: ConfirmInput) =>
  invoke<AppraisalView>("confirm_appraisal", { appraisalId, input });
/** Writes one of the reader's edits to the appraisal's editable version. */
export const editAppraisal = (appraisalId: number, edit: AppraisalEdit) =>
  invoke<AppraisalView>("edit_appraisal", { appraisalId, edit });
/** *Save and compare*: freezes the first record and reveals the machine's verdict. */
export const saveAppraisal = (appraisalId: number) => invoke<AppraisalView>("save_appraisal", { appraisalId });
/** *Show the machine's verdict now*: reveals it before a save; the appraisal no longer counts as blind. */
export const revealAppraisal = (appraisalId: number) => invoke<AppraisalView>("reveal_appraisal", { appraisalId });
/** *Done revising*: closes the open revision. */
export const closeRevision = (appraisalId: number) => invoke<AppraisalView>("close_revision", { appraisalId });
/** *Set this appraisal aside*; refused while its paired run is running (press Stop first). */
export const setAsideAppraisal = (appraisalId: number) =>
  invoke<AppraisalView>("set_aside_appraisal", { appraisalId });
/**
 * Runs the appraisal's paired machine run and resolves to its view: the first
 * run or the rest of the latest (`again` false), or a new run on the confirmed
 * outcomes (`again` true). One evidence run at a time; `stopEvidence` stops it.
 * Progress arrives as counts only.
 */
export const runAppraisal = (appraisalId: number, again: boolean, onEvent: (event: AppraisalEvent) => void) =>
  invoke<AppraisalView>("run_appraisal", { appraisalId, again, onEvent: new Channel(onEvent) });
/** The model settings and each provider's key status (never a key). */
export const llmSettings = () => invoke<LlmSettings>("llm_settings");
/** Chooses the `provider:model` that answers. */
export const setModel = (model: string) => invoke<void>("set_model", { model });
/** Limits the context window to `tokens`. */
export const setContextTokens = (tokens: number) => invoke<void>("set_context_tokens", { tokens });
/** Removes the context-window limit. */
export const clearContextTokens = () => invoke<void>("clear_context_tokens");
/** Saves a provider's API key in the OS keychain. */
export const setApiKey = (provider: string, key: string) => invoke<void>("set_api_key", { provider, key });
/** Removes a provider's API key from the OS keychain. */
export const deleteApiKey = (provider: string) => invoke<void>("delete_api_key", { provider });
/** The model's context window as its provider states it, or null when it states none. */
export const modelWindow = (model: string) => invoke<number | null>("model_window", { model });
/** The models `provider` offers, sorted, for Settings' model menu; every page read, nothing filtered out. */
export const listModels = (provider: string) => invoke<string[]>("list_models", { provider });
/** Whether the search model is downloaded, its size, and whether the device is on mobile data. */
export const embedderStatus = () => invoke<EmbedderStatus>("embedder_status");
/**
 * Downloads (once) and loads the search model; progress arrives at `onProgress`. Without
 * `mobileDataAgreed` (the user's yes to the second question) it stops itself, with an error
 * saying so, once the device is on mobile data.
 */
export const downloadEmbedder = (onProgress: (progress: DownloadProgress) => void, mobileDataAgreed: boolean) =>
  invoke<void>("download_embedder", { onProgress: new Channel(onProgress), mobileDataAgreed });
/** Cancels the running download; it then rejects with kind `cancelled`. Resolves to whether one was running. */
export const cancelDownload = () => invoke<boolean>("cancel_download");

/** Milliseconds before a stop that found no run is sent again (`stopWhilePending`). */
export const STOP_RESEND_MS = 50;

/**
 * Sends `stop` until it reaches a run or `pending()` turns false. Rust may handle a stop before
 * the command it is meant for has registered its run (#61); such a stop finds nothing, and
 * the run would go on. Rejects as `stop` does.
 */
export async function stopWhilePending(
  stop: () => Promise<boolean>,
  pending: () => boolean,
  waitMs = STOP_RESEND_MS,
): Promise<void> {
  while (!(await stop())) {
    await new Promise((r) => setTimeout(r, waitMs));
    // Checked after the wait: a later run may have begun during it, and must not get this stop.
    if (!pending()) return;
  }
}

/** The event Rust emits with the grants of dropped files (`FILES_DROPPED_EVENT` in handoff.rs). */
export const FILES_DROPPED_EVENT = "files-dropped";

/** Shows the system file dialog (in Rust); the granted file, or null if cancelled. */
export const pickFile = () => invoke<GrantedFile | null>("pick_file");

/** Calls `cb` with the files dropped on the window; resolves to the function that stops listening. */
export const onFilesDropped = (cb: (files: GrantedFile[]) => void): Promise<() => void> =>
  listen<GrantedFile[]>(FILES_DROPPED_EVENT, (ev) => cb(ev.payload));

/** A hand-off another app sent, stored on arrival and waiting to be opened or discarded. */
export interface HandoffSummary {
  /** The hand-off's id, for `openHandoff` / `discardHandoff`. */
  id: number;
  /** When it arrived (stored text, UTC). */
  received_at: string;
  /** The sending app, or null (a link names none). */
  sender: string | null;
  /** The title the sender had, or null. */
  title: string | null;
  /** The identifiers that passed their checks. */
  identifiers: Identifiers;
  /** True when the hand-off carried the full text. */
  has_full_text: boolean;
  /** Why the hand-off was refused, or null; a refused one holds nothing else. */
  refusal: string | null;
}

/** The event Rust emits (no payload) once a received hand-off is stored (`HANDOFF_EVENT` in handoff.rs). */
export const HANDOFF_EVENT = "handoff-received";

/** The hand-offs waiting to be opened, refusals included, newest first. */
export const pendingHandoffs = () => invoke<HandoffSummary[]>("pending_handoffs");

/** Work that was running when the app was last closed: an answer or a PICO extraction, which store nothing until they end. */
export interface Interrupted {
  /** What it was. */
  kind: "answer" | "pico";
  /** The paper it was about. */
  paper_id: string;
  /** That paper's title. */
  title: string;
  /** An answer's question; null for PICO. */
  question: string | null;
}
/** What was running when the app was last closed, given once: a later call (the page loaded again) gets nothing. */
export const takeInterrupted = () => invoke<Interrupted[]>("take_interrupted");
/**
 * Whether the system ended the page and loaded it again while the app ran: null when it did not,
 * else whether an answer is still being written. Given once.
 */
export const takePageReloaded = () => invoke<boolean | null>("take_page_reloaded");
/**
 * Opens a waiting hand-off (a lookup by its identifiers when it carries no full text, which
 * `cancelLookup` stops). Rejects with `needs_email` for such a lookup without a contact email; the
 * hand-off then stays waiting, as it does on `storage`, `internal` and a full text that contradicts
 * a stored paper (an `invalid_input` pointing to Keep mismatched, after which Open stores it). Any
 * other end removes it.
 */
export const openHandoff = (id: number) => invoke<OpenOutcome>("open_handoff", { id });
/** Removes a waiting hand-off (discarded, or its refusal shown); one already gone is fine. */
export const discardHandoff = (id: number) => invoke<void>("discard_handoff", { id });

/** Calls `cb` each time a hand-off arrives; resolves to the function that stops listening. */
export const onHandoff = (cb: () => void): Promise<() => void> => listen(HANDOFF_EVENT, () => cb());

/** How many sources are kept at each place. */
export interface PlaceCounts {
  /** In the app for good, not waiting for the library (a library may still be set: `moveIntoLibrary` moves these). */
  app: number;
  /** In the app, to be moved into the library. */
  waiting: number;
  /** In the library only. */
  library: number;
}

/** A source the Library setting lists: one waiting for the library, or one whose file was left in another library folder. */
export interface WaitingSource {
  /** Its paper. */
  paper_id: string;
  /** Its paper's title. */
  title: string;
  /** What kind of source it is. */
  kind: SourceKind;
  /** Why it is not in the library yet, once a move failed (null before); for one left behind, the folder its file is in. */
  note: string | null;
}

/** What the Library setting shows. */
export interface LibraryStatus {
  /** The library folder set, as a label (it is never passed back), or null for none. */
  path: string | null;
  /** Why the library set cannot be used now, or null. */
  unreachable: string | null;
  counts: PlaceCounts;
  /** Every source waiting for the library, oldest first. */
  waiting: WaitingSource[];
  /** Every library source whose file a change of the setting left in another folder, oldest first. */
  elsewhere: WaitingSource[];
  /** What the launch learnt of the folder but could not keep or reach (a stale bookmark not renewed, a lost bookmark), while the library is reachable; else null (an unreachable reason ends with it). */
  launch_note: string | null;
}

/** A paper whose file a change of the setting could not copy or move, and why. */
export interface PaperProblem {
  /** The paper. */
  paper_id: string;
  /** Its title. */
  title: string;
  /** Why, as a phrase for the user. */
  why: string;
}

/** What a change of the Library setting did; the two counts never overlap. */
export interface Changed {
  /** Files read back from the old library (into the new one, or the app). */
  copied: number;
  /** Files kept in the app (waiting, or moved on purpose) that went into the library. */
  moved: number;
  /** One entry per file not copied or moved. */
  failed: PaperProblem[];
}

/** What a settle of the waiting sources did (`LibrarySettled` in lib.rs). */
export interface LibrarySettled {
  /** How many moved into the library. */
  moved: number;
  /** How many still wait; after a failure (`error` set), only those noted before it. */
  left: number;
  /** Why settling failed (logged in Rust), or null. */
  error: string | null;
}

/**
 * The event Rust emits after waiting sources were settled at launch or on activation, only when a
 * source moved, one still waits, or settling failed, or, as 0/0 with no error, when a library lost
 * at launch changed status on activation, so the status line rereads (`LIBRARY_SETTLED_EVENT` in
 * lib.rs).
 */
export const LIBRARY_SETTLED_EVENT = "library-settled";

/** What the Library setting shows. */
export const libraryStatus = () => invoke<LibraryStatus>("library_status");
/** Shows the folder dialog (in Rust) and makes the chosen folder the library, bringing this app's papers along when `bring`; null if cancelled. */
export const chooseLibrary = (bring: boolean) => invoke<Changed | null>("choose_library", { bring });
/** Sets no library; with `bring`, this app's files are copied back into the app first. */
export const clearLibrary = (bring: boolean) => invoke<Changed>("clear_library", { bring });
/** Moves every source kept in the app into the library set. */
export const moveIntoLibrary = () => invoke<Changed>("move_into_library");

/** One source file of a library paper, as the manual clear lists it (`ListedFile` in library_clear.rs). */
export interface ListedFile {
  /** Its name in the folder (its kind and a prefix of its digest), what `removeLibraryFile` takes back. */
  name: string;
  /** Its size in bytes, or null when the folder cannot say. */
  size: number | null;
  /** The other installations whose records list it, by label. */
  used_by: string[];
  /** Whether this installation's record lists it. */
  used_here: boolean;
}

/** One paper folder of the library, as the manual clear lists it (`ListedPaper` in library_clear.rs). */
export interface ListedPaper {
  /** The folder's name under `papers/`, what `removeLibraryPaper` takes back. */
  folder: string;
  /** The title a record gives, or null. */
  title: string | null;
  /** Its source files, ordered by name (one only online is not listed). */
  files: ListedFile[];
  /** The other installations with a record in it (one each), by label (files on disk or not). */
  used_by: string[];
  /** Whether this installation has a record in it. */
  used_here: boolean;
  /** Whether some of its records could not be read, so who else uses it is not known. */
  users_unknown: boolean;
}

/** What the manual clear shows (`Listing` in library_clear.rs). */
export interface LibraryListing {
  /** Every paper folder, ordered by name. */
  papers: ListedPaper[];
  /** What the library scan found odd, each in the `Debug` form of bmlib's `Problem`. */
  problems: string[];
}

/** The library's papers for the manual clear (one scan of the folder). */
export const libraryPapers = () => invoke<LibraryListing>("library_papers");
/** Deletes a paper's folder from the library, records and all; refused when a fresh scan no longer lists the folder. */
export const removeLibraryPaper = (folder: string) => invoke<void>("remove_library_paper", { folder });
/** Deletes one file of a paper's folder from the library; refused when a fresh scan no longer lists the file. */
export const removeLibraryFile = (folder: string, name: string) =>
  invoke<void>("remove_library_file", { folder, name });

/** Says the webview now listens for `LIBRARY_SETTLED_EVENT`; what settles told before it did (usually the launch's), once, or null. */
export const librarySettleListening = () => invoke<LibrarySettled | null>("library_settle_listening");

/** Calls `cb` each time waiting sources are settled; resolves to the function that stops listening. */
export const onLibrarySettled = (cb: (s: LibrarySettled) => void): Promise<() => void> =>
  listen<LibrarySettled>(LIBRARY_SETTLED_EVENT, (ev) => cb(ev.payload));
