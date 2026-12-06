// Who is appraising (design 2026-12-04, plan 4b): the labels of the reviewer prompt and the few pure
// helpers over a `ReviewersView`. Rust decides everything about blinding per reviewer; this only names them.
import type { Reviewer, ReviewersView } from "./api";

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
} as const;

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
