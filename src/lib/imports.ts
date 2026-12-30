// Settings' *Imported appraisals* (agreement design 2026-12-28, §6): the labels, and the lines saying what an
// imported file holds, what importing one came to and what removing one does. Rust reads and checks the files.
import type { ImportedFile, ImportOutcome } from "./api";
import { counted, dateOf, expertiseLabel } from "./reviewers";

/** The minute in a file's export time (`YYYY-MM-DDTHH:MM:SSZ`): one reviewer can send two files on one day. */
function exportedAt(f: ImportedFile): string {
  return `${f.exported_at.slice(0, 16).replace("T", " ")} UTC`;
}

/** The words of the list, the import and the removal. */
export const IMPORT_LABELS = {
  heading: "Imported appraisals",
  help:
    "Appraisal files other reviewers exported and sent you, kept to compare raters on the Agreement screen, which opens from Papers. " +
    "Everyone who uses this app on this device can see them.",
  import: "Import appraisal files…",
  none: "No appraisal file has been imported.",
  unread: "The imported files could not be listed.",
  cancelled: "Import cancelled: no file was chosen.",
  remove: "Remove",
  removeFile: "Remove the file of",
  keep: "Keep it",
  confirm: "Confirm removal",
} as const;

/** What imported file `f` holds and when it came, for its row after the reviewer's label. */
export function importedLine(f: ImportedFile): string {
  const unchecked =
    f.rules_not_checked === 0 ? "" : `; rules not checked for ${counted(f.rules_not_checked, "record")}`;
  return (
    `${expertiseLabel(f.expertise)}; ${counted(f.appraisals, "appraisal")}, ${counted(f.runs, "machine run")}` +
    `${unchecked}; exported ${exportedAt(f)}, imported ${dateOf(f.imported_at)}`
  );
}

/** What importing one file came to, for after its name. */
export function importNotice(o: ImportOutcome): string {
  switch (o.status) {
    case "imported":
      return "imported.";
    case "already_imported":
      return `already imported (${dateOf(o.imported_at)}).`;
    case "not_imported":
      return `not imported. ${o.reason}`;
  }
}

/** What the reader is asked before imported file `f` is removed, for after `removeFile` and the reviewer's label. */
export function removeImportQuestion(f: ImportedFile): string {
  return (
    `, exported ${exportedAt(f)}? ` +
    "This deletes the copy in this app; the original stays with its reviewer."
  );
}
