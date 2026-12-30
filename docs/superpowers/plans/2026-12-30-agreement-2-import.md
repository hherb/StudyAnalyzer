# Agreement 2: importing appraisal files, implementation plan

> **For agentic workers:** executed inline (superpowers:executing-plans), test first.

**Goal:** StudyAnalyzer keeps other reviewers' appraisal files as received, and
can give bmlib's agreement report its record sets: one per imported file, and
one for the reviewer appraising now.

**Spec:** `docs/superpowers/specs/2026-12-28-agreement-view-design.md`, §6, §7
and §11 step 2 (section numbers below are its). The screen, the mark of §9 and
the blind-at-start check are step 3.

**Architecture:** a new core module `appraisal_import.rs` over one table
(migration 23); `appraisal_export.rs` splits its selection of records from its
file, so the reviewer's own record set is what *Export all* would write; three
commands in `src-tauri/src/import_commands.rs`; one component,
`ImportedAppraisals.svelte`, under Settings' *Reviewers*.

**Constraints:** CLAUDE.md's gates; no path in the webview; nothing imported
reaches the Evidence tab, compare, the run picker, the Overview or the export;
no full ID of a reviewer in the webview.

## The builder's calls (§12)

- **The file's text is in SQLite**, in its row: one place to back up, and no
  file that can go missing under its row. The list never reads it.
- **Every chosen file has its own outcome** (imported, already imported on a
  date, not imported and why): one bad file does not stop the others, and each
  is stored in its own transaction.
- **The reviewer is shown by bmlib's label** (the name in the file, else
  `Reviewer` and the ID's first eight characters), made in Rust.
- **A stored file that can no longer be read** fails `imported_record_sets`
  with the reviewer and date of the file, so it can be removed by hand; it is
  never skipped.
- **The own record set passes bmlib's writer** before it is used, so a stored
  record the file format cannot hold is found here (§7) and not as an odd
  figure. The writer wants a consent, which this set does not have or need: it
  gets a stand-in, and the bytes are dropped.
- **No reviewer is needed to import** or remove: imports belong to the install.

## Tasks

1. **Re-pin** to bmlib `48853101` (0.15.1, PRs #980 to #983). `overview.rs`'s
   `outcome_key` goes; `overview_view.rs` uses bmlib's. *Changes:* a combining
   mark stays in its word, and a name of symbols alone is its own key.
2. **Migration 23 and the store** (`appraisal_import.rs`): `import_file`,
   `imported_files`, `remove_import`, `imported_record_sets`. Tests: kept as
   received; the same bytes again; a later file beside the earlier; a refused
   file leaves nothing; removal; a damaged row.
3. **`own_record_set`** (`appraisal_export.rs`). Tests: equals *Export all*'s
   records, without consent and recording nothing; a record the file cannot
   hold; an unrevealed appraisal's run stays out; the round trip (exported,
   imported under other UUIDs, compared: full agreement; imported as it is: the
   same report as without it, so no second human rater).
4. **Commands** `imported_appraisals`, `import_appraisals`,
   `remove_imported_appraisals`, with the request and response fixtures.
5. **Settings → Reviewers → Imported appraisals**: the list, *Import appraisal
   files…*, each file's outcome, *Remove* after a confirmation, and the line
   that everyone who uses this install sees them.
6. **Docs:** DECISIONS, HAND-CHECKS, HANDOVER, ROADMAP.
