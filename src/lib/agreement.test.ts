import { render } from "svelte/server";
import { describe, expect, test } from "vitest";
import AgreementCounts from "../components/AgreementCounts.svelte";
import AgreementGroupTable from "../components/AgreementGroup.svelte";
import AgreementReportView from "../components/AgreementReport.svelte";
import {
  AGREEMENT_LABELS,
  EMPTY_LABELS,
  conformanceLine,
  groupsShown,
  groupTitle,
  itemLabel,
  leftOutByReason,
  noticeText,
  outcomeName,
  ownLeftOutLine,
  paperIds,
  percent,
  raterChoices,
  raterNames,
  reportLine,
  rowNotes,
  sideNames,
  valueLabel,
} from "./agreement";
import type { AgreementGroup, AgreementKind, AgreementReport } from "./api";
import fixture from "./fixtures/ipc_contract.json";

/** Rust's fixture: a machine against two humans, and the two humans against each other. */
const report = fixture.agreement_report.report as AgreementReport;
const names = raterNames(report.raters);

/** A table with no row, of `kind` between `a` and `b`. */
function table(kind: AgreementKind, a: number[], b: number[], over: Partial<AgreementGroup> = {}): AgreementGroup {
  return { kind, a, b, overview: false, directed: true, rows: [], ...over };
}

/** Machines 0 and 1, humans 2 to 4, with a table for each pair the tests need and the pools. */
const many: AgreementReport = {
  ...report,
  raters: ["m1", "m2", "Ada", "Ada", "Bo"].map((label, i) => ({ machine: i < 2, label, own: i === 2 })),
  groups: [
    table("mixed", [0], [2, 3], { overview: true }),
    table("mixed", [0], [2]),
    table("mixed", [0], [3]),
    table("machines", [0], [0], { overview: true }),
    table("machines", [0], [1], { overview: true }),
    table("humans", [2, 3, 4], [2, 3, 4], { overview: true, directed: false }),
    table("humans", [2], [3]),
    table("humans", [3], [4]),
  ],
};

describe("the names", () => {
  test("the reviewer appraising is marked, a shared name is numbered", () => {
    expect(raterNames(many.raters)).toEqual(["m1", "m2", "Ada (you)", "Ada (2)", "Bo"]);
  });

  test("a table is titled and its sides named by what it compares", () => {
    const n = raterNames(many.raters);
    expect(many.groups.map((g) => groupTitle(g, n))).toEqual([
      "m1 – 2 reviewers",
      "m1 – Ada (you)",
      "m1 – Ada (2)",
      "m1, repeated",
      "m1 – m2",
      "All pairs of 3 reviewers",
      "Ada (you) – Ada (2)",
      "Ada (2) – Bo",
    ]);
    expect(many.groups.map((g) => sideNames(g, n))).toEqual([
      ["Machine", "Human"],
      ["Machine", "Human"],
      ["Machine", "Human"],
      ["Older run", "Newer run"],
      ["m1", "m2"],
      ["One reviewer", "The other"],
      ["Ada (you)", "Ada (2)"],
      ["Ada (2)", "Bo"],
    ]);
  });
});

describe("the tables shown", () => {
  const at = (kind: AgreementKind, choice: Parameters<typeof groupsShown>[2]) =>
    groupsShown(many, kind, choice).map((g) => many.groups.indexOf(g));

  test("all shows the pools, a rater their pairs, a pair itself", () => {
    expect(at("mixed", "all")).toEqual([0]);
    expect(at("machines", "all")).toEqual([3, 4]);
    expect(at("humans", "all")).toEqual([5]);
    expect(at("mixed", "rater:0")).toEqual([1, 2]);
    expect(at("humans", "rater:3")).toEqual([6, 7]);
    expect(at("humans", "pair:7")).toEqual([7]);
  });

  test("the menu offers the raters and pairs of the comparison, each once", () => {
    const { raters, pairs } = raterChoices(many, "machines");
    expect(raters).toEqual([
      ["rater:0", "m1"],
      ["rater:1", "m2"],
    ]);
    expect(pairs).toEqual([
      ["pair:3", "m1, repeated"],
      ["pair:4", "m1 – m2"],
    ]);
    expect(raterChoices(many, "humans").raters.map(([v]) => v)).toEqual(["rater:2", "rater:3", "rater:4"]);
  });
});

describe("the figures", () => {
  test("a percentage is 0 or 100 only for none or all", () => {
    expect([percent(0, 300), percent(1, 300), percent(299, 300), percent(300, 300)]).toEqual([
      "0 %",
      "1 %",
      "99 %",
      "100 %",
    ]);
    expect(percent(13, 22)).toBe("59 %");
    expect(percent(0, 0)).toBe("–");
  });

  test("a question's notes give the collapsed agreement and each gap; a verdict's no more than it has", () => {
    const [overall, , question] = report.groups[0].rows;
    const gaps = ["Only one side gave a value: Machine 1, Human 0.", "1 comparison between two different texts of the paper."];
    expect(rowNotes(question, ["Machine", "Human"])).toEqual([
      "With Probably yes read as Yes and Probably no as No, 1 of 3 agree (33 %).",
      "No information against an answer: 1.",
      ...gaps,
    ]);
    expect(rowNotes(overall, ["Machine", "Human"])).toEqual(gaps);
  });

  test("the report's line and the conformance count what they rest on", () => {
    expect(reportLine(report)).toBe("2 imported files · 2 reviewers · 1 machine · 2 papers");
    expect(conformanceLine(report.conformance[0])).toBe(
      "3 of 70 verdicts depart from the rules (domains 2 of 60, overall 1 of 10)",
    );
    expect(conformanceLine({ ...report.conformance[0], domain_departures: 0 })).toContain("1 of 70 verdicts departs");
  });

  test("an item and its values are named as the Evidence tab names them", () => {
    expect(itemLabel("overall")).toBe("Overall verdict");
    expect(itemLabel("D1")).not.toBe("D1");
    expect(itemLabel("1.1")).toBe("1.1");
    const [verdict, , question] = report.items;
    expect(verdict.values.map((v) => valueLabel(verdict, v))).toEqual(["Low", "Some concerns", "High"]);
    expect(question.values.map((v) => valueLabel(question, v)).slice(0, 2)).toEqual(["Yes", "Probably yes"]);
  });
});

describe("what was left out", () => {
  test("is grouped by reason, an unknown one by its own name", () => {
    const x = report.left_out[0];
    const r = { ...report, left_out: [x, { ...x, reason: "new_reason" }, x] };
    expect(leftOutByReason(r).map((g) => [g.label, g.entries.length])).toEqual([
      ["Outcome the other rater did not judge", 2],
      ["new_reason", 1],
    ]);
    expect([ownLeftOutLine(0), ownLeftOutLine(1)]).toEqual([null, "1 answer of yours that the rules no longer allow"]);
  });

  test("names the paper and the outcome", () => {
    expect(report.papers.map(paperIds)).toEqual(["PMID 1 · PMC1 · DOI 10.1/x", "PPR1"]);
    expect(paperIds({ ...report.papers[1], pprs: [] })).toBe("no identifier");
    expect(outcomeName(report.left_out[0].outcome!)).toBe("Mortality (30 days)");
    expect(outcomeName({ name: "Pain", timepoint: null })).toBe("Pain");
  });
});

test("the notice says how many papers and what opening costs", () => {
  expect(noticeText(1)).toContain("answers on a paper you have not seen");
  expect(noticeText(3)).toContain("answers on 3 papers you have not seen");
  expect(noticeText(3)).toContain("will not count as blind");
});

/** Rendered HTML without Svelte's markers and with single spaces. */
const plain = (rendered: { body: string }) => rendered.body.replace(/<!--.*?-->/g, "").replace(/\s+/g, " ");

describe("a table", () => {
  /** Table `group` rendered with the fixture's items. */
  const html = (group: AgreementGroup) =>
    plain(render(AgreementGroupTable, { props: { group, items: report.items, names } }));

  test("every percentage stands beside its counts, with both directions", () => {
    const body = html(report.groups[0]);
    expect(body).toContain("Overall verdict");
    // 2 papers, 6 comparisons.
    expect(body).toMatch(/>2<\/td> ?<td[^>]*>6<\/td>/);
    // 3 of 6 the same; the machine is stricter twice, the humans once.
    expect(body).toMatch(/>6<\/td> ?<td[^>]*>50 % <span[^>]*>\(3\)<\/span><\/td> ?<td[^>]*>2<\/td> ?<td[^>]*>1<\/td>/);
    expect(body.match(/stricter/g)).toHaveLength(2);
  });

  test("a pool within one class shows no direction", () => {
    expect(html({ ...report.groups[1], a: [1, 2], b: [1, 2], directed: false })).not.toContain("stricter");
  });
});

test("the counts have side A down and side B across", () => {
  const [row] = report.groups[0].rows;
  const body = plain(
    render(AgreementCounts, { props: { row, item: report.items[0], sides: ["Machine", "Human"] as [string, string] } }),
  );
  const cells = (label: string) =>
    [...body.split(new RegExp(`<th scope="row"[^>]*>${label}</th>`))[1].split("</tr>")[0].matchAll(/>(\d+)<\/td>/g)].map((m) => +m[1]);
  // The machine said High where the humans said Low twice, and Some concerns where they said High once.
  expect([cells("Low"), cells("Some concerns"), cells("High")]).toEqual([
    [3, 0, 0],
    [0, 0, 1],
    [2, 0, 0],
  ]);
});

describe("the report", () => {
  /** The fixture's report, with `over`, rendered. */
  const html = (over: Partial<AgreementReport> = {}) =>
    plain(render(AgreementReportView, { props: { report: { ...report, ...over } } }));

  test("says why the reader's own records are missing, and then never that nothing was left out", () => {
    const bare = { left_out: [], own_left_out: 0 };
    const missing = html({ ...bare, own_error: "appraisal 3 has no UUID" });
    expect(missing).toContain(AGREEMENT_LABELS.ownError);
    expect(missing).toContain("appraisal 3 has no UUID");
    expect(missing).not.toContain(AGREEMENT_LABELS.nothingLeftOut);
    const whole = html({ ...bare, own_error: null });
    expect(whole).toContain(AGREEMENT_LABELS.nothingLeftOut);
    expect(whole).not.toContain(AGREEMENT_LABELS.ownError);
  });

  test("says where files come from while there are none, and what a comparison with no table lacks", () => {
    expect(html()).not.toContain(AGREEMENT_LABELS.sources);
    const empty = html({ files: 0, groups: [] });
    expect(empty).toContain(AGREEMENT_LABELS.sources);
    expect(empty).toContain(EMPTY_LABELS.mixed);
  });
});
