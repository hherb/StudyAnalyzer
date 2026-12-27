import { describe, expect, test } from "vitest";
import fixture from "./fixtures/ipc_contract.json";
import { TRANSPARENCY_STATEMENTS, type StatementView, type TransparencyRunView, type TransparencyView } from "./api";
import {
  STATEMENT_LABELS,
  autoRunHeld,
  citeKeys,
  continueOffered,
  currentErrorNote,
  unreadableRunNote,
  dataLevelLabel,
  registryIdNote,
  runCaption,
  runningNote,
  statementLabel,
  statementNote,
  tiesLine,
  transparencyMarks,
} from "./transparency";

/** The fixture's run: funding re-checked and reported, the rest not reported, registration unbacked. */
const RUN = fixture.transparency_run_rechecked as TransparencyRunView;

/** `RUN` with `changes`. */
const run = (changes: Partial<TransparencyRunView>): TransparencyRunView => ({ ...RUN, ...changes });

/** Statement `i` of `RUN` with `changes`. */
const statement = (i: number, changes: Partial<StatementView>): StatementView => ({ ...RUN.statements[i], ...changes });

describe("labels", () => {
  test("every statement has its heading; one unknown shows as sent", () => {
    expect(Object.keys(STATEMENT_LABELS).sort()).toEqual([...TRANSPARENCY_STATEMENTS].sort());
    expect(statementLabel("conflicts_of_interest")).toBe("Conflicts of interest");
    expect(statementLabel("ethics")).toBe("ethics");
    expect(dataLevelLabel("on_request")).toBe("On request");
    expect(dataLevelLabel("embargoed")).toBe("embargoed");
  });
});

describe("a statement's note", () => {
  test("names a re-check with its first judgement, an unbacked claim with what the model said, a condensation", () => {
    expect(statementNote(RUN.statements[0])).toBe("Checked again on its own (first not reported), on a condensed paper");
    expect(statementNote(RUN.statements[4])).toBe(
      "Not reported: the model's claim could not be checked against the paper (it said reported) · " +
        "Judged from a condensed paper · Not final: its check on its own has not run",
    );
    expect(statementNote(statement(1, { condensed: false, recheck_owed: false }))).toBeNull();
    expect(statementNote(statement(0, { condensed: false }))).toBe("Checked again on its own (first not reported)");
  });
});

describe("the industry ties", () => {
  /** `RUN` with no re-check owed, and `changes`. */
  const settled = (changes: Partial<TransparencyRunView>) =>
    run({ statements: RUN.statements.map((s) => ({ ...s, recheck_owed: false })), ...changes });

  test("lists the run's backed ties, or says none were declared", () => {
    expect(tiesLine(settled({}))).toBe("Industry ties: Acme Pharma; A. Smith: fees from Acme");
    expect(tiesLine(settled({ industry_ties: [] }))).toBe("No industry ties declared");
  });

  test("never says none while a re-check of funding or conflicts is owed", () => {
    // The fixture's conflicts re-check is pending.
    expect(tiesLine(RUN)).toBe(
      "Industry ties: Acme Pharma; A. Smith: fees from Acme · Not complete: a check of funding or conflicts has not run",
    );
    expect(tiesLine(run({ industry_ties: [] }))).toBe("Not complete: a check of funding or conflicts has not run");
  });

  test("counts the ties left out for want of a located quote", () => {
    const funders = RUN.funders.map((f) => ({ ...f, unbacked: true }));
    const conflicts = RUN.conflicts.map((c) => ({ ...c, unbacked: true }));
    // Acme Pharma (industry) and the conflict; NIH is no industry funder.
    expect(tiesLine(settled({ industry_ties: [], funders, conflicts }))).toBe(
      "No industry ties declared · 2 named by the model could not be checked against the paper",
    );
  });

  test("says nothing until funding and conflicts are both answered", () => {
    const statements = RUN.statements.map((s, i) => (i === 1 ? { ...s, judgement: null } : s));
    expect(tiesLine(run({ statements }))).toBeNull();
  });
});

describe("a registry ID's note", () => {
  const id = (unbacked: boolean, id_in_quotes: boolean) => ({ ...RUN.registry_ids[0], unbacked, id_in_quotes });

  test("none when a located quote gives the ID", () => {
    expect(registryIdNote(id(false, true))).toBeNull();
  });

  test("a lost quote is named before a quote that does not give the ID", () => {
    expect(registryIdNote(id(true, false))).toBe("its quote was not found in the paper");
    expect(registryIdNote(id(false, false))).toBe("its quote does not give this ID");
  });
});

describe("marks", () => {
  test("with none in focus, every citation, none current", () => {
    const marks = transparencyMarks(RUN, null);
    // Funding's, Acme's and the conflict's quote, all at the same span.
    expect(marks).toHaveLength(3);
    expect(marks.every((m) => !m.current)).toBe(true);
  });

  test("with one in focus, its group's, that one current", () => {
    const marks = transparencyMarks(RUN, { key: citeKeys.funder(0), index: 0 });
    expect(marks).toEqual([{ span: RUN.funders[0].quotes.citations[0].span, current: true }]);
    expect(transparencyMarks(RUN, { key: citeKeys.funder(1), index: 0 })).toEqual([]);
  });

  test("a conflict's or a registry ID's citation in focus marks its own group only", () => {
    const span = { start: 40, end: 51 };
    const located = { span, text: "NCT01234567", similarity: 1, exact: true };
    const withId = run({
      registry_ids: [{ ...RUN.registry_ids[0], quotes: { ...RUN.registry_ids[0].quotes, citations: [located] } }],
    });
    expect(transparencyMarks(withId, { key: citeKeys.conflict(0), index: 0 })).toEqual([
      { span: RUN.conflicts[0].quotes.citations[0].span, current: true },
    ]);
    expect(transparencyMarks(withId, { key: citeKeys.registryId(0), index: 0 })).toEqual([{ span, current: true }]);
    // The fixture's own registry ID has no located quote: nothing to mark.
    expect(transparencyMarks(RUN, { key: citeKeys.registryId(0), index: 0 })).toEqual([]);
  });

  test("the IDs found in the text mark as a group of their own", () => {
    const found = run({ found_ids: [{ id: "ISRCTN12345678", span: { start: 3, end: 17 } }] });
    expect(transparencyMarks(found, { key: citeKeys.found, index: 0 })).toEqual([
      { span: { start: 3, end: 17 }, current: true },
    ]);
  });
});

describe("the run's lifecycle", () => {
  test("the running note names the step, a condensation, or the stop", () => {
    expect(runningNote({ kind: "step", index: 2, of: 4, label: "Re-check: Funding" }, false)).toBe(
      "Step 2 of 4: Re-check: Funding",
    );
    expect(runningNote({ kind: "condensed" }, false)).toBe("Reading the condensed paper…");
    expect(runningNote(null, true)).toBe("Stopping…");
    expect(runningNote(null, false)).toMatch(/^Assessing transparency/);
  });

  test("Continue is offered for an incomplete run on today's prompt while none goes", () => {
    expect(continueOffered(RUN, false)).toBe(true);
    expect(continueOffered(RUN, true)).toBe(false);
    expect(continueOffered(run({ status: "complete" }), false)).toBe(false);
    expect(continueOffered(run({ earlier_rules: true }), false)).toBe(false);
    expect(continueOffered(null, false)).toBe(false);
  });

  test("an incomplete earlier run on today's prompt, or an unreadable newest run, holds back the automatic run", () => {
    const view = fixture.transparency_view as TransparencyView;
    expect(autoRunHeld(view)).toBe(true);
    expect(autoRunHeld({ ...view, earlier: [] })).toBe(false);
    expect(autoRunHeld({ ...view, earlier: view.earlier.map((r) => ({ ...r, earlier_rules: true })) })).toBe(false);
    expect(autoRunHeld({ ...view, earlier: [], current: null, current_error: "damaged" })).toBe(true);
    expect(currentErrorNote("damaged")).toBe(
      "The latest transparency run cannot be read: damaged. It is kept; a new run can be started.",
    );
    expect(unreadableRunNote("damaged")).toBe("That transparency run cannot be read: damaged. It is kept.");
  });

  test("the caption names the model, the condensation, an older text and an earlier prompt", () => {
    expect(runCaption(RUN, RUN.canonical_id)).toMatch(/^anthropic:claude · .+ · condensed from 9,000 characters$/);
    expect(runCaption(run({ earlier_rules: true }), RUN.canonical_id + 1)).toMatch(
      / · on an earlier version of the text · made with an earlier prompt$/,
    );
    // A paper sent whole: the model and the time only.
    const whole = runCaption(run({ condensed_from_chars: null }), RUN.canonical_id);
    expect(whole).toMatch(/^anthropic:claude · /);
    expect(whole.split(" · ")).toHaveLength(2);
  });
});
