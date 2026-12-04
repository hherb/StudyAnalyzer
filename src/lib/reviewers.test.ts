import { describe, expect, test } from "vitest";
import type { Reviewer, ReviewersView } from "./api";
import { EXPERTISE_LEVELS, appraisingNow, canSwitch, currentReviewer, expertiseLabel } from "./reviewers";

/** A reviewer named `name`, with id `id`. */
const person = (id: number, name: string): Reviewer => ({ id, name, expertise: "student", created_at: "t" });

/** A view of `reviewers` with `current` appraising. */
const viewOf = (reviewers: Reviewer[], current: number | null): ReviewersView => ({
  reviewers,
  current,
  ask: false,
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
