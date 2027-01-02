/**
 * Pure helpers for the work that was running when the app was closed (design
 * 2027-01-01, §6; Rust's `running_work`): the line that names it at the next
 * launch, and what the question box holds when a paper opens.
 */
import type { Interrupted } from "./api";

/** What the next launch says about an answer or a PICO extraction the app was closed during. */
export function interruptedLine(i: Interrupted): string {
  return i.kind === "answer"
    ? `StudyAnalyzer was closed while it was answering a question about “${i.title}”. Open the paper to ask it again: the question is in its box.`
    : `StudyAnalyzer was closed while it was extracting the PICO of “${i.title}”. Open the paper to start it again.`;
}

/**
 * What the page says at its start when the system ended it and loaded it again while the app ran;
 * `answering`: an answer is still being written, which this page can no longer show.
 */
export function reloadedLine(answering: boolean): string {
  const what = "The system reloaded StudyAnalyzer's page, as it does when memory is short.";
  return answering
    ? `${what} The answer that was being written goes on: open its paper again once it is done to read it, there is no need to ask again.`
    : `${what} Anything typed and not yet sent is gone.`;
}

/**
 * The question box's text when paper `opened` opens while paper `shown` (if any)
 * is on screen with `typed` in the box: what is typed stays when the same paper
 * opens again; another paper gets the question `kept` for it (one the app was
 * closed while answering), else an empty box.
 */
export function questionOnOpen(
  opened: string,
  shown: string | undefined,
  typed: string,
  kept: ReadonlyMap<string, string>,
): string {
  return opened === shown ? typed : (kept.get(opened) ?? "");
}
