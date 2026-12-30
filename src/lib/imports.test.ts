import { describe, expect, test } from "vitest";
import type { ImportedFile } from "./api";
import { importedLine, importNotice, removeImportQuestion } from "./imports";

/** An imported file, with `over` changed. */
function file(over: Partial<ImportedFile> = {}): ImportedFile {
  return {
    id: 1,
    label: "Reviewer 7c9e6679",
    expertise: "specialist",
    exported_at: "2026-12-29T10:05:00Z",
    appraisals: 1,
    runs: 3,
    rules_not_checked: 0,
    imported_at: "2026-12-30 09:00:00",
    ...over,
  };
}

describe("importedLine", () => {
  test("says what the file holds and both days", () => {
    expect(importedLine(file())).toBe(
      "Specialist; 1 appraisal, 3 machine runs; exported 2026-12-29, imported 2026-12-30",
    );
  });
  test("counts the records whose rules were not checked", () => {
    expect(importedLine(file({ rules_not_checked: 2 }))).toContain("; rules not checked for 2 records;");
  });
});

describe("importNotice", () => {
  test("a refusal keeps the reader's own words, a repeat its day", () => {
    expect(importNotice({ status: "imported", name: "a.json" })).toBe("imported.");
    expect(importNotice({ status: "already_imported", name: "a.json", imported_at: "2026-12-30 09:00:00" })).toBe(
      "already imported (2026-12-30).",
    );
    expect(importNotice({ status: "not_imported", name: "a.json", reason: "format: is missing" })).toBe(
      "not imported. format: is missing",
    );
  });
});

describe("removeImportQuestion", () => {
  test("names the reviewer and the day, and says the original stays", () => {
    const q = removeImportQuestion(file());
    expect(q).toContain("Reviewer 7c9e6679, exported 2026-12-29?");
    expect(q).toContain("the original stays with its reviewer");
  });
});
