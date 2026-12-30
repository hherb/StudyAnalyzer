// The Agreement screen (design 2026-12-28, §8): its words, which tables show for the raters chosen, and how a
// table's figures read. Rust compares, pools and reads every tally (bmlib's rules), so nothing is added up here.
import type {
  AgreementConformance,
  AgreementGroup,
  AgreementItem,
  AgreementKind,
  AgreementLeftOut,
  AgreementPaper,
  AgreementRater,
  AgreementReport,
  AgreementRow,
} from "./api";
import { ANSWER_LABELS, DOMAIN_LABELS, JUDGEMENT_LABELS, labelOf } from "./evidence";
import { counted } from "./reviewers";

/** The words of the screen. */
export const AGREEMENT_LABELS = {
  heading: "Agreement",
  intro:
    "How often raters of the same trials gave the same RoB 2 answers, and in which direction they differ. " +
    "No rater is taken to be right.",
  sources:
    "Other reviewers come in through the appraisal files they exported: import them in Settings, under Reviewers.",
  compare: "Compare",
  raters: "Raters",
  all: "All",
  oneRater: "One rater",
  onePair: "One pair",
  open: "Open",
  back: "Back",
  failed: "The report could not be read.",
  retry: "Try again",
  withheld: "You have a blind appraisal open of a paper the imported files hold:",
  withheldHelp:
    "The files hold other people's answers to it. Finish that appraisal or set it aside, then open this screen again.",
  item: "Item",
  papers: "Papers",
  compared: "Compared",
  agree: "Agree",
  stricterHelp:
    "Stricter means the higher risk of bias; for a question, an answer that points to a risk against one that points away from it.",
  rules: "Rules followed",
  leftOut: "Left out",
  nothingLeftOut: "Nothing was left out.",
  onlyOwnLeftOut: "Your own records, as said above.",
  ownError: "Your own records are not in this report, which rests on the imported files alone:",
} as const;

/** Each choice of *Compare*, in order. */
export const KIND_LABELS: Record<AgreementKind, string> = {
  mixed: "machines with humans",
  machines: "machines with machines",
  humans: "humans with humans",
};

/** What a comparison with no table says is missing. */
export const EMPTY_LABELS: Record<AgreementKind, string> = {
  mixed: "No paper yet on which a reviewer's appraisal and a machine's assessment can be compared.",
  machines: "No paper yet on which two assessments by machines can be compared.",
  humans: "No paper yet on which two reviewers' appraisals can be compared.",
};

/** Why something was not compared, by bmlib's name for it. */
export const LEFT_OUT_LABELS: Record<string, string> = {
  not_blind: "Appraisal not blind",
  set_aside: "Appraisal set aside",
  no_first_record: "Appraisal not saved yet",
  second_appraisal: "Second blind appraisal of the paper by its reviewer",
  appraisal_missing: "Machine run whose appraisal is in no file",
  outcomes_mismatch: "Record that does not fit its appraisal's outcomes or text",
  no_outcomes: "Machine run with no outcome",
  duplicate_outcome: "Outcome named twice in one record",
  conflicting_identifiers: "Paper whose records disagree on an identifier",
  different_rules: "Raters who judged the paper only under different rules",
  rules_not_known: "Questions answered under rules this app does not know (their verdicts were compared)",
  outcome_unmatched: "Outcome the other rater did not judge",
};

/** What the notice says before the first look at `papers` papers, for the reviewer it marks them for. */
export function noticeText(papers: number): string {
  const [held, them] = papers === 1 ? ["a paper", "it"] : [`${papers} papers`, "any of them"];
  return (
    `The imported files hold other raters' answers on ${held} you have not seen here yet. ` +
    `If you open this screen, an appraisal of ${them} that you start afterwards will not count as blind. ` +
    "This cannot be undone."
  );
}

/** Each rater's name: the reviewer appraising now says so, and a name two raters share is numbered from its second. */
export function raterNames(raters: AgreementRater[]): string[] {
  const seen = new Map<string, number>();
  return raters.map((r) => {
    const n = (seen.get(r.label) ?? 0) + 1;
    seen.set(r.label, n);
    return r.label + (n > 1 ? ` (${n})` : "") + (r.own ? " (you)" : "");
  });
}

/** The line under the heading: what the report rests on. */
export function reportLine(r: AgreementReport): string {
  const machines = r.raters.filter((x) => x.machine).length;
  return [
    counted(r.files, "imported file"),
    counted(r.raters.length - machines, "reviewer"),
    counted(machines, "machine"),
    counted(r.papers.length, "paper"),
  ].join(" · ");
}

/** Whether table `g` is one pair of raters, not several added up. */
const isPair = (g: AgreementGroup) => g.a.length === 1 && g.b.length === 1;

/** What the *Raters* menu narrows to: everyone, one rater, or one pair (a table's place in `groups`). */
export type RaterChoice = "all" | `rater:${number}` | `pair:${number}`;

/** The raters and the pairs the menu offers for `kind`, each with its value and name. */
export function raterChoices(
  r: AgreementReport,
  kind: AgreementKind,
): { raters: [RaterChoice, string][]; pairs: [RaterChoice, string][] } {
  const names = raterNames(r.raters);
  const pairs = r.groups.map((g, i) => ({ g, i })).filter(({ g }) => g.kind === kind && isPair(g));
  const raters = [...new Set(pairs.flatMap(({ g }) => [g.a[0], g.b[0]]))].sort((x, y) => x - y);
  return {
    raters: raters.map((i) => [`rater:${i}`, names[i]]),
    pairs: pairs.map(({ g, i }) => [`pair:${i}`, groupTitle(g, names)]),
  };
}

/** The tables of `kind` to show under `choice`: the overview's, a rater's pairs, or one pair. */
export function groupsShown(r: AgreementReport, kind: AgreementKind, choice: RaterChoice): AgreementGroup[] {
  const [what, at] = choice.split(":");
  return r.groups.filter((g, i) => {
    if (g.kind !== kind) return false;
    if (what === "all") return g.overview;
    return what === "pair" ? i === Number(at) : isPair(g) && (g.a[0] === Number(at) || g.b[0] === Number(at));
  });
}

/** A table's title: its two sides by name, or what was added up. */
export function groupTitle(g: AgreementGroup, names: string[]): string {
  if (!g.directed) return `All pairs of ${g.a.length} reviewers`;
  if (g.kind === "machines" && g.a[0] === g.b[0]) return `${names[g.a[0]]}, repeated`;
  const b = g.b.length === 1 ? names[g.b[0]] : `${g.b.length} reviewers`;
  return `${names[g.a[0]]} – ${b}`;
}

/** What sides A and B are called in a table's columns and counts. */
export function sideNames(g: AgreementGroup, names: string[]): [string, string] {
  if (!g.directed) return ["One reviewer", "The other"];
  if (g.kind === "mixed") return ["Machine", "Human"];
  if (g.a[0] === g.b[0]) return ["Older run", "Newer run"];
  return [names[g.a[0]], names[g.b[0]]];
}

/** `n` of `of` as a whole percentage; 0 % and 100 % only when it is none and all. */
export function percent(n: number, of: number): string {
  if (of === 0) return "–";
  const rounded = Math.round((100 * n) / of);
  return `${n === 0 || n === of ? rounded : Math.min(99, Math.max(1, rounded))} %`;
}

/** An item's name in the first column. */
export function itemLabel(item: string): string {
  return item === "overall" ? "Overall verdict" : labelOf(DOMAIN_LABELS, item);
}

/** A value's name in a counts table. */
export function valueLabel(item: AgreementItem, value: string): string {
  return labelOf(item.question === null ? JUDGEMENT_LABELS : ANSWER_LABELS, value);
}

/** What a row's counts table says below it, for the sides named `sides`. */
export function rowNotes({ tally, reading }: AgreementRow, sides: [string, string]): string[] {
  const { comparisons, same_collapsed, ni_against_answer } = reading;
  const notes: string[] = [];
  if (same_collapsed !== null && comparisons > 0) {
    notes.push(
      `With Probably yes read as Yes and Probably no as No, ${same_collapsed} of ${comparisons} agree ` +
        `(${percent(same_collapsed, comparisons)}).`,
    );
  }
  if (ni_against_answer) notes.push(`No information against an answer: ${ni_against_answer}.`);
  if (tally.only_a || tally.only_b) {
    notes.push(`Only one side gave a value: ${sides[0]} ${tally.only_a}, ${sides[1]} ${tally.only_b}.`);
  }
  if (tally.text_differs) {
    notes.push(`${counted(tally.text_differs, "comparison")} between two different texts of the paper.`);
  }
  return notes;
}

/** How often reviewer `c` departed from the verdicts the rules derived. */
export function conformanceLine(c: AgreementConformance): string {
  const verdicts = c.domain_verdicts + c.overall_verdicts;
  const departures = c.domain_departures + c.overall_departures;
  return (
    `${departures} of ${counted(verdicts, "verdict")} ${departures === 1 ? "departs" : "depart"} from the rules ` +
    `(domains ${c.domain_departures} of ${c.domain_verdicts}, overall ${c.overall_departures} of ${c.overall_verdicts})`
  );
}

/** What was left out, by reason, in the order the reasons first appear. */
export function leftOutByReason(r: AgreementReport): { label: string; entries: AgreementLeftOut[] }[] {
  const by = new Map<string, AgreementLeftOut[]>();
  for (const x of r.left_out) by.set(x.reason, [...(by.get(x.reason) ?? []), x]);
  return [...by].map(([reason, entries]) => ({ label: labelOf(LEFT_OUT_LABELS, reason), entries }));
}

/** What the reviewer's own answers left out say; null when there are none. */
export function ownLeftOutLine(n: number): string | null {
  return n === 0 ? null : `${counted(n, "answer")} of yours that the rules no longer allow`;
}

/** A paper by its identifiers, for after its title. */
export function paperIds(p: AgreementPaper): string {
  const named = [
    ...p.pmids.map((x) => `PMID ${x}`),
    ...p.pprs,
    ...p.pmc_ids,
    ...p.dois.map((x) => `DOI ${x}`),
  ];
  return named.join(" · ") || "no identifier";
}

/** An outcome with its timepoint, as its record names it. */
export function outcomeName(o: { name: string; timepoint: string | null }): string {
  return o.timepoint ? `${o.name} (${o.timepoint})` : o.name;
}
