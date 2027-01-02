import { describe, expect, test } from "vitest";
import { interruptedLine, questionOnOpen } from "./interrupted";

describe("interruptedLine", () => {
  test("an answer's line names the paper and says where the question is", () => {
    expect(
      interruptedLine({ kind: "answer", paper_id: "p1", title: "A trial of X", question: "Was it blinded?" }),
    ).toBe(
      "StudyAnalyzer was closed while it was answering a question about “A trial of X”. Open the paper to ask it again: the question is in its box.",
    );
  });
  test("a PICO run's line names the paper and says how to start again", () => {
    expect(interruptedLine({ kind: "pico", paper_id: "p1", title: "A trial of X", question: null })).toBe(
      "StudyAnalyzer was closed while it was extracting the PICO of “A trial of X”. Open the paper to start it again.",
    );
  });
});

describe("questionOnOpen", () => {
  const kept = new Map([["p1", "Was it blinded?"]]);
  test("keeps what is typed when the same paper opens again", () => {
    expect(questionOnOpen("p1", "p1", "half a ques", kept)).toBe("half a ques");
    expect(questionOnOpen("p2", "p2", "", kept)).toBe("");
  });
  test("gives the kept question when its paper opens", () => {
    expect(questionOnOpen("p1", undefined, "", kept)).toBe("Was it blinded?");
    expect(questionOnOpen("p1", "p2", "about the other paper", kept)).toBe("Was it blinded?");
  });
  test("is empty for another paper with nothing kept", () => {
    expect(questionOnOpen("p2", "p1", "about the first paper", kept)).toBe("");
    expect(questionOnOpen("p2", undefined, "", new Map())).toBe("");
  });
});
