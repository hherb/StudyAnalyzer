// Who is appraising, and their export (design 2026-12-04, plans 4b and 4c): the labels of the reviewer
// prompt and of the export, its notices, the few pure helpers over a `ReviewersView`, and the order of
// turning blinding off (`afterBlindingOff`). Rust decides everything about blinding per reviewer and what
// an export holds.
import type { ExportOutcome, Reviewer, ReviewersView } from "./api";

/** What each declared expertise is called, by the slug Rust stores. */
export const EXPERTISE_LABELS: Record<string, string> = {
  student: "Student",
  trainee: "Doctor in training",
  specialist: "Specialist",
  methodologist: "Methodologist (systematic reviews)",
};

/** The expertise slugs in the order they are offered: Rust's `EXPERTISE_LEVELS`, pinned by the contract test. */
export const EXPERTISE_LEVELS: string[] = Object.keys(EXPERTISE_LABELS);

/** The words of the reviewer prompt, the tab's line and the Settings section. */
export const REVIEWER_LABELS = {
  who: "Who is appraising?",
  first: "Before you appraise, tell the app who you are.",
  add: "Add reviewer",
  switch: "Switch",
  appraising: "Appraising:",
  current: "appraising now",
  choose: "Choose",
  save: "Save",
  name: "Name",
  expertise: "Expertise",
  cancel: "Cancel",
  heading: "Reviewers",
  blind: "Blind me to the machine's verdicts",
  blindHelp:
    "Off: the Evidence and Overview tabs show the machine's verdicts at once, and an appraisal you start after is marked not blind.",
} as const;

/** The words of the export under Settings' reviewers (design 2026-12-04, §5 and §7). */
export const EXPORT_LABELS = {
  heading: "Export of appraisals",
  choose: "Choose who is appraising above to export their appraisals.",
  incremental: "Export my appraisals",
  full: "Export all",
  nameTick: "My display name may be included",
  agree: "I agree",
  notNow: "Not now",
  withdraw: "Withdraw consent",
  noConsent: "No consent given yet: the first export asks for it.",
  consentChanged: "The consent text has changed: the next export asks you to agree again.",
  renameWithdrew: "The consent covered the old name, so the rename withdrew it: the next export asks you to agree again.",
} as const;

/** The date part of a stored or exported time (`YYYY-MM-DD HH:MM:SS` or `YYYY-MM-DDTHH:MM:SSZ`). */
export function dateOf(time: string): string {
  return time.slice(0, 10);
}

/** The line saying reviewer `name` consented on the day of `consentedAt`. */
export function consentLine(name: string, consentedAt: string): string {
  return `${name} agreed to the export on ${dateOf(consentedAt)}.`;
}

/** `n` with its noun, plural unless one: `1 appraisal`, `2 machine runs`. */
export function counted(n: number, noun: string): string {
  return `${n} ${noun}${n === 1 ? "" : "s"}`;
}

/** What the reader is told an export came to. A closed dialog says so too: on Linux one that never opened looks the same. */
export function exportNotice(outcome: ExportOutcome): string {
  switch (outcome.status) {
    case "cancelled":
      return "Export cancelled: nothing was written.";
    case "nothing_new":
      return outcome.last === null
        ? "Nothing to export yet."
        : `Nothing new since your last export (${dateOf(outcome.last)}).`;
    case "written": {
      const held = `Exported ${counted(outcome.appraisals, "appraisal")} and ${counted(outcome.runs, "machine run")}.`;
      return outcome.left_out === 0
        ? held
        : `${held} ${counted(outcome.left_out, "answer")} the rules no longer allow ` +
            `${outcome.left_out === 1 ? "was" : "were"} left out of the file; ` +
            `${outcome.left_out === 1 ? "it stays" : "they stay"} in the app.`;
    }
  }
}

/** The label of expertise `slug`, or the slug itself when it is none of ours. */
export function expertiseLabel(slug: string): string {
  return EXPERTISE_LABELS[slug] ?? slug;
}

/** The current reviewer (appraising once this launch's choice is made), or null when the setting names none. */
export function currentReviewer(v: ReviewersView): Reviewer | null {
  return v.reviewers.find((r) => r.id === v.current) ?? null;
}

/**
 * Whether row `reviewer` shows *appraising now*: they are current and this launch's choice is made. While
 * the tab asks (`ask`), the reviewer who appraised last is still current but must confirm, so their row
 * offers *Choose* like everyone else's.
 */
export function appraisingNow(view: ReviewersView, reviewer: Reviewer): boolean {
  return reviewer.id === view.current && !view.ask;
}

/** Whether there is anyone to switch to: more than one reviewer. */
export function canSwitch(v: ReviewersView): boolean {
  return v.reviewers.length > 1;
}

/**
 * Whether saving `before` withdrew their consent: it let their name into an export, and the view after the save
 * holds none (Rust withdraws such a consent on a rename, #179), so the reader is told why it is gone.
 */
export function renameWithdrewConsent(before: Reviewer, after: ReviewersView): boolean {
  const now = after.reviewers.find((r) => r.id === before.id);
  return before.name_in_export && now !== undefined && now.consented_at === null;
}

/**
 * *Always show at once*'s order: `write` turns blinding off, and only once it
 * is stored does `then` run with the reviewers it gave. A failed write goes to
 * `report` and `then` never runs, so the setting and the screen agree.
 */
export async function afterBlindingOff(
  write: () => Promise<ReviewersView>,
  then: (v: ReviewersView) => Promise<void>,
  report: (e: unknown) => void,
): Promise<void> {
  let v: ReviewersView;
  try {
    v = await write();
  } catch (e) {
    report(e);
    return;
  }
  await then(v);
}
