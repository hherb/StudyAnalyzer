import { describe, expect, test } from "vitest";
import type { Reviewer, ReviewersView } from "./api";
import {
  EXPERTISE_LEVELS,
  afterBlindingOff,
  appraisingNow,
  canSwitch,
  consentLine,
  currentReviewer,
  expertiseLabel,
  exportNotice,
  renameWithdrewConsent,
} from "./reviewers";

/** A reviewer named `name`, with id `id`. */
const person = (id: number, name: string): Reviewer => ({
  id,
  name,
  expertise: "student",
  created_at: "t",
  consented_at: null,
  consent_outdated: false,
  name_in_export: false, blind: true,
});

/** A view of `reviewers` with `current` appraising. */
const viewOf = (reviewers: Reviewer[], current: number | null): ReviewersView => ({
  reviewers,
  current,
  ask: false,
  consent_text: "c",
});

describe("expertiseLabel", () => {
  test("names each level, and an unknown one by its slug", () => {
    expect(EXPERTISE_LEVELS.map(expertiseLabel)).toEqual([
      "Student",
      "Doctor in training",
      "Specialist",
      "Methodologist (systematic reviews)",
    ]);
    expect(expertiseLabel("guru")).toBe("guru");
  });
});

describe("currentReviewer", () => {
  test("is the one named, or null with none or one that is no row", () => {
    const a = person(1, "Ann");
    expect(currentReviewer(viewOf([a, person(2, "Bo")], 1))).toEqual(a);
    expect(currentReviewer(viewOf([a], null))).toBeNull();
    expect(currentReviewer(viewOf([a], 9))).toBeNull();
  });
});

describe("canSwitch", () => {
  test("needs more than one reviewer", () => {
    expect(canSwitch(viewOf([person(1, "Ann")], 1))).toBe(false);
    expect(canSwitch(viewOf([person(1, "Ann"), person(2, "Bo")], 1))).toBe(true);
  });
});

describe("appraisingNow", () => {
  test("is the current reviewer once the launch's choice is made", () => {
    const a = person(1, "Ann");
    const b = person(2, "Bo");
    expect(appraisingNow(viewOf([a, b], 1), a)).toBe(true);
    expect(appraisingNow({ ...viewOf([a, b], 1), ask: true }, a)).toBe(false);
    expect(appraisingNow(viewOf([a, b], 1), b)).toBe(false);
  });
});

describe("exportNotice", () => {
  test("says a closed dialog wrote nothing", () => {
    expect(exportNotice({ status: "cancelled" })).toBe("Export cancelled: nothing was written.");
  });

  test("names the last export's day, or that there is nothing yet", () => {
    expect(exportNotice({ status: "nothing_new", last: "2026-12-06T10:05:00Z" })).toBe(
      "Nothing new since your last export (2026-12-06).",
    );
    expect(exportNotice({ status: "nothing_new", last: null })).toBe("Nothing to export yet.");
  });

  test("counts what was written, one or several", () => {
    expect(exportNotice({ status: "written", appraisals: 1, runs: 2, left_out: 0 })).toBe(
      "Exported 1 appraisal and 2 machine runs.",
    );
    expect(exportNotice({ status: "written", appraisals: 0, runs: 1, left_out: 0 })).toBe(
      "Exported 0 appraisals and 1 machine run.",
    );
  });

  test("says what was left out, never silently", () => {
    expect(exportNotice({ status: "written", appraisals: 1, runs: 0, left_out: 1 })).toBe(
      "Exported 1 appraisal and 0 machine runs. 1 answer the rules no longer allow was left out of the file; it stays in the app.",
    );
    expect(exportNotice({ status: "written", appraisals: 1, runs: 0, left_out: 2 })).toContain(
      "2 answers the rules no longer allow were left out of the file; they stay in the app.",
    );
  });
});

describe("consentLine", () => {
  test("names the reviewer and the day of a stored time", () => {
    expect(consentLine("Ada", "2026-12-06 10:00:00")).toBe("Ada agreed to the export on 2026-12-06.");
  });
});

describe("renameWithdrewConsent", () => {
  test("only a consent with the name that the save left without one", () => {
    const named = { ...person(1, "Ann"), consented_at: "2026-12-06 10:00:00", name_in_export: true };
    expect(renameWithdrewConsent(named, viewOf([person(1, "Anne")], 1))).toBe(true);
    // An expertise change keeps the consent; one without the name was never withdrawn.
    expect(renameWithdrewConsent(named, viewOf([named], 1))).toBe(false);
    const unnamed = { ...named, name_in_export: false, blind: true };
    expect(renameWithdrewConsent(unnamed, viewOf([person(1, "Anne")], 1))).toBe(false);
    expect(renameWithdrewConsent(named, viewOf([], null))).toBe(false);
  });
});

describe("afterBlindingOff", () => {
  const view = { reviewers: [], current: null, ask: false, consent_text: "" } as unknown as ReviewersView;

  test("a stored write goes on, with the reviewers it gave", async () => {
    const got: ReviewersView[] = [];
    const reported: unknown[] = [];
    await afterBlindingOff(
      async () => view,
      async (v) => {
        got.push(v);
      },
      (e) => reported.push(e),
    );
    expect(got).toEqual([view]);
    expect(reported).toEqual([]);
  });

  test("a failed write is reported and never shows the machine (#187)", async () => {
    let shown = false;
    const reported: unknown[] = [];
    const fault = new Error("database is locked");
    await afterBlindingOff(
      () => Promise.reject(fault),
      async () => {
        shown = true;
      },
      (e) => reported.push(e),
    );
    expect(shown).toBe(false);
    expect(reported).toEqual([fault]);
  });
});
