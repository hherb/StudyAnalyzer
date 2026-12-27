// What the Overview tab draws (design 2026-12-07, §4): the radar's geometry, its values and
// notes in words, and each model's colour, and the tab's loading and opening steps with
// their effects passed in. The tab and `Radar.svelte` only lay these out.
import { toCommandError } from "./api";
import type {
  AxisSpec,
  AxisValue,
  CommandError,
  EvidenceRunView,
  OverviewNote,
  OverviewRadar,
  OverviewShape,
  OverviewTarget,
  OverviewTransparency,
  OverviewView,
  RadarOutcome,
  RadarTab,
  RetractionEvidence,
  RetractionView,
  RetractionWatchStatus,
  Unanswered,
} from "./api";
import { DOMAIN_LABELS, JUDGEMENT_LABELS, LEVEL_LABELS, designLine, labelOf } from "./evidence";
import { NOT_ASSESSED_LABEL, SECTION_HEADINGS } from "./prisma";
import { tiesLine } from "./transparency";

/** A point in the radar's drawing, the centre at (0, 0) and y pointing down as in SVG. */
export type Point = { x: number; y: number };

/** How many rings a share axis has: 25 % steps (§4.2). */
export const SHARE_RINGS = 4;

/**
 * The models' colours, each model's picked by its name (`modelColours`). Each is a CSS
 * variable set in app.css for the light and the dark background, with its light
 * value as the fallback. Checked with the dataviz skill's validator against style
 * A's backgrounds (#fbfaf6, #1b1d22): blue, orange, aqua, red, violet, magenta,
 * green, in an order that passes its adjacent-pair colour-blindness checks in
 * both modes. Yellow is left out: it is the citation highlights' colour.
 */
export const MODEL_PALETTE: readonly string[] = [
  "var(--model-1, #257de0)",
  "var(--model-2, #f47230)",
  "var(--model-3, #00b894)",
  "var(--model-4, #ec4647)",
  "var(--model-5, #6a4ce2)",
  "var(--model-6, #ee7fac)",
  "var(--model-7, #008a17)",
];

/**
 * The words of the axes that are neither RoB 2 domains nor PRISMA sections:
 * the trial's own and the two paper-level ones.
 */
const AXIS_LABELS: Record<string, string> = {
  overall: "Risk of bias",
  precision: "Precision",
  certainty: "Certainty",
  retraction: "Retraction",
  transparency: "Transparency",
};

/** The transparency axis's key: paper-level, each shape's value its model's own run's (design 2026-12-09, §6). */
export const TRANSPARENCY_KEY = "transparency";
/** What a transparency run not complete reads in place of a value (design 2026-12-09, §6). */
const TRANSPARENCY_NOT_COMPLETE = "Run not complete";
/** The same when a step of it failed: the run's own tab names the step and the error. */
const TRANSPARENCY_FAILED = "Run not complete: a step failed";
/**
 * What the cell of a model with no transparency run on the paper's latest
 * text reads; it names the version, as a run on an earlier one is not drawn
 * but is listed in the Transparency tab (#198).
 */
const TRANSPARENCY_NO_RUN = "No transparency run on this version of the text";
/** What the cell of a model whose newest transparency run cannot be read reads; its note says why. */
const TRANSPARENCY_UNREADABLE = "Run cannot be read";
/** What a transparency value made with an earlier prompt says after its words. */
const EARLIER_PROMPT = "made with an earlier prompt";

/** The retraction axis's key: paper-level, with no tab behind it (design 2026-12-08, §5.5). */
const RETRACTION_KEY = "retraction";
/** The words of the retraction statuses, the axis's categories and *unchecked*. */
const RETRACTION_LABELS: Record<string, string> = {
  retracted: "Retracted",
  concern: "Expression of concern",
  clear: "Clear",
  unchecked: "Not checked",
};
/** Where a retraction notice came from, in words. */
const RETRACTION_SOURCES: Record<string, string> = {
  retraction_watch_export: "Retraction Watch",
  crossref_retraction_watch: "Crossref (from Retraction Watch)",
  crossref_publisher: "Crossref (from the publisher)",
  pubmed_label: "PubMed's label",
};

/** The precision axis's key: its categories are levels lost, `"0"` to `"-n"`. */
const PRECISION_KEY = "precision";
/** The certainty axis's key: its categories are the ladder's levels. */
const CERTAINTY_KEY = "certainty";
/** The PRISMA radar's title. */
const PRISMA_TITLE = "PRISMA 2020";
/** The title of a trial radar no drawn run has an outcome for: the notes under the radars say why. */
const NO_OUTCOME_TITLE = "Evidence weight: no outcome assessed yet";
/** The table's word for a stored value the axis's scale does not know (#186). */
export const UNREADABLE_LABEL = "Unreadable";
/** Percent in a whole: a share of 1 is 100 %. */
const PERCENT = 100;
/** FNV-1a's 32-bit offset basis and prime, for `modelColour`'s hash. */
const FNV_OFFSET = 0x811c9dc5;
const FNV_PRIME = 0x01000193;

/** The angle of axis `index` of `count`, in radians: axis 0 points straight up, the rest follow clockwise. */
export function axisAngle(index: number, count: number): number {
  return -Math.PI / 2 + (2 * Math.PI * index) / count;
}

/** Where `position` (0 the centre, 1 the outer ring) on axis `index` of `count` sits, in a radar of `radius`. */
export function point(index: number, count: number, position: number, radius: number): Point {
  const a = axisAngle(index, count);
  return { x: Math.cos(a) * position * radius, y: Math.sin(a) * position * radius };
}

/** How far out a value sits (0 to 1); null for one not assessed or unreadable, which has no point (§2). */
export function positionOf(value: AxisValue): number | null {
  if (value.kind === "category") return value.position;
  if (value.kind === "share") return value.share;
  return null;
}

/**
 * One shape's lines. `solid`: each run of neighbouring assessed axes, in axis
 * order and wrapping past the last axis to the first; a shape with every axis
 * assessed is one run that ends where it began (closed). `gaps`: a dashed span
 * from the end of each run to the start of the next across the axes with no
 * point (not assessed, or unreadable). Nothing assessed gives neither, never a
 * point at the centre.
 */
export function shapeSegments(values: AxisValue[], radius: number): { solid: Point[][]; gaps: [Point, Point][] } {
  const n = values.length;
  const at = (i: number) => point(i, n, positionOf(values[i]) ?? 0, radius);
  const assessed = (i: number) => positionOf(values[(i + n) % n]) !== null;
  const indices = values.map((_, i) => i);
  if (!indices.some(assessed)) return { solid: [], gaps: [] };
  if (indices.every(assessed)) return { solid: [[...indices.map(at), at(0)]], gaps: [] };
  // Start at a run's first axis, so no run is split by the wrap.
  const start = indices.find((i) => assessed(i) && !assessed(i - 1)) as number;
  const runs: number[][] = [];
  let run: number[] = [];
  for (let k = 0; k < n; k++) {
    const i = (start + k) % n;
    if (assessed(i)) run.push(i);
    else if (run.length > 0) {
      runs.push(run);
      run = [];
    }
  }
  if (run.length > 0) runs.push(run);
  const gaps: [Point, Point][] = [];
  runs.forEach((r, k) => {
    const from = r[r.length - 1];
    const to = runs[(k + 1) % runs.length][0];
    if (from !== to) gaps.push([at(from), at(to)]);
  });
  return { solid: runs.map((r) => r.map(at)), gaps };
}

/** The precision category's words: `"0"` is *No levels lost*, `"-1"` *−1 level*, `"-2"` *−2 levels*. */
function precisionLabel(value: string): string {
  const lost = -Number(value);
  if (!Number.isInteger(lost) || lost < 0) return value;
  if (lost === 0) return "No levels lost";
  return `−${lost} ${lost === 1 ? "level" : "levels"}`;
}

/** `value` on `axis` in words, for the table: each axis on its own scale, a share as a percentage. */
export function valueLabel(axis: AxisSpec, value: AxisValue): string {
  if (value.kind === "not_assessed") return NOT_ASSESSED_LABEL;
  if (value.kind === "unreadable") return `${UNREADABLE_LABEL}: ${value.value}`;
  if (value.kind === "share") return `${Math.round(value.share * PERCENT)} %`;
  if (axis.key === PRECISION_KEY) return precisionLabel(value.value);
  if (axis.key === CERTAINTY_KEY) return labelOf(LEVEL_LABELS, value.value);
  if (axis.key === RETRACTION_KEY) return labelOf(RETRACTION_LABELS, value.value);
  return labelOf(JUDGEMENT_LABELS, value.value);
}

/** An axis's name: a RoB 2 domain's short label, a trial or paper-level axis's word, or a PRISMA section's heading. */
export function axisLabel(key: string): string {
  return DOMAIN_LABELS[key] ?? AXIS_LABELS[key] ?? SECTION_HEADINGS[key] ?? key;
}

/** An outcome as the Evidence tab writes it: its name, and *at* its timepoint when it has one. */
function outcomeLine(o: RadarOutcome): string {
  return o.timepoint ? `${o.name} at ${o.timepoint}` : o.name;
}

/** A radar's title: *PRISMA 2020* for a review's, else its outcome, or that none was assessed yet. */
export function radarTitle(radar: OverviewRadar): string {
  if (radar.tab.kind === "prisma") return PRISMA_TITLE;
  return radar.outcome ? outcomeLine(radar.outcome) : NO_OUTCOME_TITLE;
}

/** A tab's name in a note. */
function tabName(tab: RadarTab): string {
  return tab.kind === "evidence" ? "Evidence weight" : "PRISMA";
}

/** A note under the radars in words (§4.2, §4.3). */
export function noteLine(note: OverviewNote): string {
  switch (note.kind) {
    case "not_covered":
      return `${note.model}: ${designLine(note.design ?? "unknown", null)}, no method for this design yet`;
    case "no_primary_outcome":
      return `${note.model} found no primary outcome`;
    case "other_outcomes":
      return `${note.model} chose other primary outcomes: ${note.outcomes.map(outcomeLine).join("; ")}`;
    case "not_suitable":
      return `${note.model}: not a systematic review`;
    case "nothing_assessed":
      return `${note.model}'s newest ${tabName(note.tab)} run has assessed nothing yet`;
    case "unreadable":
      return `${note.model}'s ${tabName(note.tab)} run cannot be read: ${note.error}`;
    case "reference_unreadable":
      return `Your appraisal cannot be read, so it is not drawn: ${note.error}`;
    case "transparency_unreadable":
      return `${note.model}'s Transparency run cannot be read: ${note.error}`;
  }
}

/**
 * Why the machine's verdicts are withheld, or null when they are not: an open appraisal can be saved
 * or set aside, a damaged one (a `reference_unreadable` note, which only it makes in a withheld
 * view) only set aside.
 */
export function withheldLine(view: OverviewView): string | null {
  if (!view.withheld) return null;
  return view.notes.some((n) => n.kind === "reference_unreadable")
    ? "Your appraisal cannot be read: the machine's verdicts stay hidden until you set it aside in the Evidence weight tab."
    : "Your appraisal is open: the machine's verdicts stay hidden until you save it or set it aside.";
}

/** The run a click on `radar` opens: its only model shape's, or null (several, or none) to open the tab as it is. */
export function runToOpen(radar: OverviewRadar): number | null {
  const runs = radar.shapes.flatMap((s) => (s.source.kind === "run" ? [s.source.run_id] : []));
  return runs.length === 1 ? runs[0] : null;
}

/** `model`'s preferred slot in a palette of `size` colours: an FNV-1a hash of its name. */
function preferredSlot(model: string, size: number): number {
  let hash = FNV_OFFSET;
  for (let i = 0; i < model.length; i++) hash = Math.imul(hash ^ model.charCodeAt(i), FNV_PRIME);
  return (hash >>> 0) % size;
}

/** `model`'s preferred colour from `palette`, the same on every paper and every call. */
export function modelColour(model: string, palette: readonly string[]): string {
  return palette[preferredSlot(model, palette.length)];
}

/**
 * The colours of one view's `models`, each different (up to the palette's
 * size): each model takes its preferred colour (`modelColour`), or, when an
 * earlier model in name order has it, the next free one. So the colours do not
 * depend on the order the models come in, and are the same for the same set of
 * models. With more models than colours, the ones past the palette's size take
 * their preferred colour again, shared with another model: the legend and the
 * table still name them.
 */
export function modelColours(models: readonly string[], palette: readonly string[]): Map<string, string> {
  const taken = new Set<number>();
  const colours = new Map<string, string>();
  for (const model of [...new Set(models)].sort()) {
    let slot = preferredSlot(model, palette.length);
    if (taken.size < palette.length) while (taken.has(slot)) slot = (slot + 1) % palette.length;
    taken.add(slot);
    colours.set(model, palette[slot]);
  }
  return colours;
}

/**
 * Whether opening `run` from the Overview turns the Evidence tab to the
 * machine's side: only for a run already recorded shown to this reviewer. A
 * run never shown (one with no RoB 2 result yet, which the Overview draws
 * without marking) opens as the tab's history list opens it, so a blind
 * reviewer is still offered the choice.
 */
export function opensMachineSide(run: EvidenceRunView | null): boolean {
  return run !== null && run.first_shown_at !== null;
}

/**
 * Whether the Overview has nothing to show, so it says *No assessment of this
 * version of the text yet*: no radar, no note, no hidden model, no
 * transparency run and nothing withheld. A blind reviewer whose runs are
 * hidden or withheld is never told there is none.
 */
export function nothingToShow(view: OverviewView): boolean {
  return (
    view.radars.length === 0 &&
    view.notes.length === 0 &&
    view.hidden.length === 0 &&
    view.transparency.length === 0 &&
    !view.withheld
  );
}

/** The share axis the transparency values are worded on. */
const TRANSPARENCY_AXIS: AxisSpec = { key: TRANSPARENCY_KEY, scale: { kind: "share" } };

/**
 * A model's transparency run in words, joined by " · " (design 2026-12-09,
 * §6): its disclosure completeness as a percentage, how many of its claims
 * count as not reported only because their quote was not found in the paper
 * (so a low percentage is not read as poor disclosure), the industry ties it
 * found or that none were declared (the tab's own `tiesLine`), and that an
 * earlier prompt made it. A run not complete has no value and says so, and
 * that a step failed when one did; a stored judgement the scale does not know
 * reads *Unreadable: ‹value›*.
 */
export function transparencyWords(t: OverviewTransparency): string {
  const parts: string[] = [];
  if (t.value.kind === "not_assessed" && t.run.status !== "complete") {
    parts.push(t.run.failed_steps.length ? TRANSPARENCY_FAILED : TRANSPARENCY_NOT_COMPLETE);
  } else {
    parts.push(valueLabel(TRANSPARENCY_AXIS, t.value));
    if (t.value.kind === "share") {
      const unbacked = t.run.statements.filter((s) => s.unbacked).length;
      if (unbacked) parts.push(`${unbacked} of its claims could not be checked against the paper`);
      const ties = tiesLine(t.run);
      if (ties) parts.push(ties);
    }
  }
  if (t.run.earlier_rules) parts.push(EARLIER_PROMPT);
  return parts.join(" · ");
}

/** The transparency run `shape` takes its value from: its model's entry, or null (the reference, or a model with none). */
export function transparencyEntry(view: OverviewView, shape: OverviewShape): OverviewTransparency | null {
  const source = shape.source;
  if (source.kind !== "run") return null;
  return view.transparency.find((t) => t.run.model === source.model) ?? null;
}

/**
 * `shape`'s cell in the table's transparency row: its run in words
 * (`transparencyWords`), or the gap's reason: the reference is not assessed
 * (the reader appraises no transparency), a model's newest run cannot be read
 * (its note says why), or the model has no transparency run on this text.
 */
export function transparencyCell(view: OverviewView, shape: OverviewShape): string {
  const source = shape.source;
  if (source.kind !== "run") return NOT_ASSESSED_LABEL;
  const entry = transparencyEntry(view, shape);
  if (entry) return transparencyWords(entry);
  const unreadable = view.notes.some((n) => n.kind === "transparency_unreadable" && n.model === source.model);
  return unreadable ? TRANSPARENCY_UNREADABLE : TRANSPARENCY_NO_RUN;
}

/**
 * The transparency runs `radar` draws no shape for, each as a line
 * (*Transparency, ‹model›: 80 % · …*): transparency never makes a shape, so a
 * model hidden while the reviewer appraises, one with no run of the radar's
 * tab, or one whose outcomes did not match this radar's is listed under it.
 * With `radar` null (the paper has no radar), every run.
 */
export function undrawnTransparency(view: OverviewView, radar: OverviewRadar | null): string[] {
  const drawn = new Set((radar?.shapes ?? []).flatMap((s) => (s.source.kind === "run" ? [s.source.model] : [])));
  return view.transparency
    .filter((t) => !drawn.has(t.run.model))
    .map((t) => `${AXIS_LABELS[TRANSPARENCY_KEY]}, ${t.run.model}: ${transparencyWords(t)}`);
}

/**
 * What a click on axis `key` of `radar` opens, or null for the paper-level
 * retraction axis, which opens nothing. The transparency axis opens the
 * Transparency tab, on the run when exactly one of the radar's models has one;
 * every other axis the radar's own tab, on its only run (`runToOpen`).
 */
export function axisTarget(
  view: OverviewView,
  radar: OverviewRadar,
  key: string,
): { tab: OverviewTarget; runId: number | null } | null {
  if (!opensTab(key)) return null;
  if (key !== TRANSPARENCY_KEY) return { tab: radar.tab.kind, runId: runToOpen(radar) };
  const runs = radar.shapes.flatMap((s) => transparencyEntry(view, s)?.run.id ?? []);
  return { tab: "transparency", runId: runs.length === 1 ? runs[0] : null };
}

/**
 * One load of the Overview through `get`: the view, or null after a failure,
 * which goes to `report` (to log and show) as a `CommandError`. The tab keeps
 * the view it had and offers *Try again* on null.
 */
export async function fetchOverview(
  get: () => Promise<OverviewView>,
  report: (err: CommandError) => void,
): Promise<OverviewView | null> {
  try {
    return await get();
  } catch (e) {
    report(toCommandError(e));
    return null;
  }
}

/**
 * Numbers the calls of a task that may overlap: each call of the returned
 * function begins one and gives back a check, true while no later call has
 * begun. The Overview's loads use it so an older load that answers late never
 * replaces a newer one's view (#189).
 */
export function latestOnly(): () => () => boolean {
  let calls = 0;
  return () => {
    const mine = ++calls;
    return () => mine === calls;
  };
}

/** What one load of the Overview reads and sets (`loadLatest`). */
export interface OverviewLoad {
  /** Whether no later load has begun (`latestOnly`). */
  latest: () => boolean;
  /** Reads the view. */
  get: () => Promise<OverviewView>;
  /** Logs and shows a failed read, whichever load it was. */
  report: (err: CommandError) => void;
  /** Marks the tab's load as failed, so it offers *Try again*. */
  failed: () => void;
  /** Sets the tab's view. */
  loaded: (view: OverviewView) => void;
  /** Ends the tab's wait. */
  idle: () => void;
  /** What follows the load: the retraction check, when one is due. */
  after: () => Promise<void>;
}

/**
 * One load of the Overview among loads that may overlap (a run ending, the
 * Retraction Watch database changing, a check done): only the latest load
 * marks a failure, sets the view, ends the wait and goes on to `after`, so an
 * older one that answers late changes nothing (#189). A failure is always
 * reported.
 */
export async function loadLatest(load: OverviewLoad): Promise<void> {
  try {
    const got = await fetchOverview(load.get, (err) => {
      load.report(err);
      if (load.latest()) load.failed();
    });
    if (got && load.latest()) load.loaded(got);
  } finally {
    if (load.latest()) load.idle();
  }
  if (load.latest()) await load.after();
}

/** What an Overview axis, row or cell click acts through: the Interrogator's tabs (`openFromOverview`). */
export interface OverviewTargets {
  /** Opens the PRISMA tab. */
  openPrisma: () => Promise<void>;
  /** Shows a PRISMA run from the tab's history. */
  openPrismaRun: (runId: number) => Promise<unknown>;
  /** Opens the Transparency tab. */
  openTransparency: () => Promise<void>;
  /** Shows a transparency run from the tab's history. */
  openTransparencyRun: (runId: number) => Promise<unknown>;
  /** Opens the Evidence tab, reading who is appraising first. */
  openEvidence: () => Promise<void>;
  /** Whether the reviewer prompt still shows, so no run may be opened. */
  reviewerPending: () => boolean;
  /** Shows an Evidence run from the tab's history; false when it failed (reported). */
  openEvidenceRun: (runId: number) => Promise<boolean>;
  /** The Evidence run shown now. */
  shownEvidenceRun: () => EvidenceRunView | null;
  /** Turns the Evidence tab to the machine's side. */
  toMachineSide: () => void;
}

/**
 * An Overview axis, row or cell was clicked: opens the target tab and, when
 * it names one, that run, as the tab's own history list does. An Evidence run
 * already recorded shown to the reviewer also turns the tab to the machine's
 * side (`opensMachineSide`); one never shown, one that failed to open, or
 * any while the reviewer prompt shows, leaves a blind reviewer the choice.
 * A run that cannot be read counts as opened: the tab's note says so on
 * whichever side shows, and the run shown before decides the side (#241).
 */
export async function openFromOverview(
  target: OverviewTarget,
  runId: number | null,
  t: OverviewTargets,
): Promise<void> {
  if (target === "prisma") {
    await t.openPrisma();
    if (runId !== null) await t.openPrismaRun(runId);
    return;
  }
  if (target === "transparency") {
    await t.openTransparency();
    if (runId !== null) await t.openTransparencyRun(runId);
    return;
  }
  // A target added to `OverviewTarget` fails to compile here until it has its own branch.
  target satisfies "evidence";
  await t.openEvidence();
  if (runId === null || t.reviewerPending()) return;
  if ((await t.openEvidenceRun(runId)) && opensMachineSide(t.shownEvidenceRun())) t.toMachineSide();
}

/** Whether a click on axis `key` opens a tab (`axisTarget` says which): every axis but the paper-level retraction one (§5.5). */
export function opensTab(key: string): boolean {
  return key !== RETRACTION_KEY;
}

/** The notice that decided a retraction verdict, in words: its kind, its date, its source. */
function decidingLine(e: RetractionEvidence): string {
  const kind = e.raw_kind ?? e.kind.replaceAll("_", " ");
  const date = e.date ? ` of ${e.date}` : "";
  return `${kind}${date}, from ${RETRACTION_SOURCES[e.source] ?? e.source}`;
}

/** A lookup that did not answer, in words (§5.5). */
function unansweredLine(u: Unanswered): string {
  switch (u.kind) {
    case "no_copy":
      return `no usable Retraction Watch copy: ${u.why}`;
    case "no_identifier":
      return "the paper has no PMID or DOI that Retraction Watch can be searched by";
    case "unread_notice":
      return `${u.source} holds a notice of a kind this version cannot read`;
    case "no_doi":
      return "no DOI, so Crossref cannot be asked";
    case "not_asked":
      return "Crossref not asked yet";
    case "no_email":
      return "set a contact email in Settings so Crossref can be asked";
    case "crossref_unreachable":
      return `Crossref could not be reached: ${u.why}`;
    case "crossref_not_known":
      return "Crossref does not know this DOI";
    case "label_not_looked_up":
      return "PubMed's label not looked up yet (asked again at the next check)";
  }
}

/**
 * The paper's retraction status in words, shown above the radars (§5.5): the
 * waiting states, or the verdict with what decided it, each lookup that did not
 * answer, and the Retraction Watch data's date.
 */
export function retractionLine(r: RetractionView): string {
  if (r.state.kind === "waiting") return "Waiting for the Retraction Watch database to download…";
  if (r.state.kind === "no_email") return "Set a contact email in Settings to check retractions";
  const status = labelOf(RETRACTION_LABELS, r.state.status);
  let line = r.state.deciding ? `${status}: ${decidingLine(r.state.deciding)}.` : `${status}.`;
  if (r.state.unanswered.length > 0) line += ` Not answered: ${r.state.unanswered.map(unansweredLine).join("; ")}.`;
  if (r.data_as_of) line += ` Retraction Watch data as of ${r.data_as_of}.`;
  return line;
}

/** The status line for the Retraction Watch database: a failed download and lesser problems, or null. */
export function retractionStatusLine(s: RetractionWatchStatus): string | null {
  const said = [...(s.error ? [s.error] : []), ...s.problems];
  return said.length > 0 ? `The Retraction Watch database: ${said.join("; ")}` : null;
}

/** Whether the tab asks for the paper's retraction check: one is due and none was asked since the tab mounted. */
export function shouldCheck(view: OverviewView, checked: boolean): boolean {
  return view.retraction.check_due && !checked;
}
