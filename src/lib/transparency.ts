// What the Transparency tab shows and when it runs: labels, notes, the industry
// ties line, citation groups and marks. The run lifecycle is PRISMA's
// (`runTab.svelte.ts`); auto-run, the first run and the caption are PICO's.
import type {
  PrismaCitationView,
  StatementView,
  TRANSPARENCY_STATEMENTS,
  TransparencyEvent,
  TransparencyRunView,
  TransparencyView,
  Utf16Span,
} from "./api";
import { marksOf, type EvidenceCite } from "./evidence";
import { CREATED_AT_FORMAT, parseSqliteUtc } from "./interrogator";
import { runningNote as picoRunningNote } from "./pico";
import { judgementLabel } from "./prisma";

export { continueCaption, continueHint, judgementLabel } from "./prisma";

/** A transparency citation in focus: its group's key (`citeKeys`) and its place in the group. */
export type TransparencyCite = EvidenceCite;

/** Each statement's heading. */
export const STATEMENT_LABELS: Record<(typeof TRANSPARENCY_STATEMENTS)[number], string> = {
  funding: "Funding",
  conflicts_of_interest: "Conflicts of interest",
  data_availability: "Data availability",
  author_contributions: "Author contributions",
  registration: "Registration",
};

/** A statement's heading; one this version does not know shows as Rust sent it. */
export function statementLabel(statement: string): string {
  return STATEMENT_LABELS[statement as keyof typeof STATEMENT_LABELS] ?? statement;
}

/** Each data availability level, as the tab words it. */
export const DATA_LEVEL_LABELS: Record<string, string> = {
  open: "Open",
  on_request: "On request",
  restricted: "Restricted",
  not_available: "Not available",
};

/** A data level's words; one this version does not know shows as Rust sent it. */
export function dataLevelLabel(level: string): string {
  return DATA_LEVEL_LABELS[level] ?? level;
}

/**
 * The key of each group of citations, which the tab and `citationGroups` both
 * build, so a click and its marks agree.
 */
export const citeKeys = {
  /** A statement's quotes. */
  statement: (statement: string) => `s.${statement}`,
  /** Funder `index`'s quotes. */
  funder: (index: number) => `f${index}`,
  /** Conflict `index`'s quotes. */
  conflict: (index: number) => `c${index}`,
  /** Registry ID `index`'s quotes. */
  registryId: (index: number) => `r${index}`,
  /** The IDs found in the text. */
  found: "found",
};

/** The IDs found in the text as citations, each worded as the ID, so they show and mark as quotes do. */
export function foundCitations(run: TransparencyRunView): PrismaCitationView[] {
  return run.found_ids.map((f) => ({ span: f.span, text: f.id, similarity: 1, exact: true }));
}

/** Every group of the run's citations with its key: statements, funders, conflicts, registry IDs, IDs found. */
export function citationGroups(run: TransparencyRunView): Array<{ key: string; citations: PrismaCitationView[] }> {
  return [
    ...run.statements.map((s) => ({ key: citeKeys.statement(s.statement), citations: s.quotes.citations })),
    ...run.funders.map((f, i) => ({ key: citeKeys.funder(i), citations: f.quotes.citations })),
    ...run.conflicts.map((c, i) => ({ key: citeKeys.conflict(i), citations: c.quotes.citations })),
    ...run.registry_ids.map((r, i) => ({ key: citeKeys.registryId(i), citations: r.quotes.citations })),
    { key: citeKeys.found, citations: foundCitations(run) },
  ];
}

/**
 * The run's citations as marks on the paper: with one in focus, its group's,
 * that one current (the current one dark, the group's others pale); with none,
 * every citation of the run, none current.
 */
export function transparencyMarks(
  run: TransparencyRunView,
  current: TransparencyCite | null,
): Array<{ span: Utf16Span; current: boolean }> {
  return marksOf(citationGroups(run), current);
}

/** The note on a claim shown as not reported for want of a located quote. */
const UNBACKED_NOTE = "Not reported: the model's claim could not be checked against the paper";

/**
 * How a statement was judged, joined by " · ": its claim unbacked (naming
 * what the model said), re-checked (naming the first judgement) or judged from
 * a condensed paper. Null when none applies. Lost quotes show with the quotes
 * (`EvidenceQuotes`).
 */
export function statementNote(s: StatementView): string | null {
  const notes: string[] = [];
  if (s.unbacked) notes.push(`${UNBACKED_NOTE} (it said ${judgementLabel(s.model_judgement).toLowerCase()})`);
  if (s.rechecked) {
    const first = judgementLabel(s.first_judgement).toLowerCase();
    notes.push(`Checked again on its own (first ${first})${s.condensed ? ", on a condensed paper" : ""}`);
  } else if (s.condensed) notes.push("Judged from a condensed paper");
  return notes.length ? notes.join(" · ") : null;
}

/** The line under the statements naming the industry ties, or that none were declared; null until funding and conflicts are both answered. */
export function tiesLine(run: TransparencyRunView): string | null {
  const answered = (name: string) => run.statements.some((s) => s.statement === name && s.judgement !== null);
  if (!answered("funding") || !answered("conflicts_of_interest")) return null;
  return run.industry_ties.length ? `Industry ties: ${run.industry_ties.join("; ")}` : "No industry ties declared";
}

/**
 * What the tab says while a run goes: the step begun, how far a condensation
 * has got (PICO's words), or that the stop was pressed. `event` is null
 * before any arrives.
 */
export function runningNote(event: TransparencyEvent | null, stopping: boolean): string {
  if (stopping) return "Stopping…";
  if (event === null) return "Assessing transparency… A long paper is condensed first and can take several minutes.";
  if (event.kind === "step") return `Step ${event.index} of ${event.of}: ${event.label}`;
  return picoRunningNote(event, false);
}

/** Whether an earlier run is left incomplete; opening the tab then starts no run of its own (as PRISMA's). */
export function earlierIncomplete(view: TransparencyView): boolean {
  return view.earlier.some((r) => r.status === "incomplete");
}

/**
 * Whether *Continue* is offered for the run shown: it is incomplete, made with
 * today's prompt, and no run goes. An earlier run counts too, since Continue
 * runs on the run's own text.
 */
export function continueOffered(shown: TransparencyRunView | null, running: boolean): boolean {
  return shown?.status === "incomplete" && !shown.earlier_rules && !running;
}

/** The caption under a run: its model, when, condensed from how much, on an older text. */
export function runCaption(run: TransparencyRunView, latestCanonicalId: number): string {
  const when = parseSqliteUtc(run.created_at)?.toLocaleString(undefined, CREATED_AT_FORMAT) ?? run.created_at;
  const parts = [run.model, when];
  if (run.condensed_from_chars !== null)
    parts.push(`condensed from ${run.condensed_from_chars.toLocaleString("en-US")} characters`);
  if (run.canonical_id !== latestCanonicalId) parts.push("on an earlier version of the text");
  if (run.earlier_rules) parts.push("made with an earlier prompt");
  return parts.join(" · ");
}
