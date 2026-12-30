//! The database schema, as bmlib migrations.

use bmlib::db::{execute, fetch_all, fetch_one, Db, DbError, Migration, Value};
use bmlib::library::sha256_hex;
use uuid::Uuid;

/// The DDL of migration 1: papers, their original sources, canonical texts, settings.
const SCHEMA_V1: [&str; 4] = [
    "CREATE TABLE papers (id TEXT PRIMARY KEY, pmid TEXT UNIQUE, doi TEXT UNIQUE, pmc_id TEXT UNIQUE,
  title TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (datetime('now')), opened_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE sources (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  kind TEXT NOT NULL, origin TEXT NOT NULL, file_name TEXT, bytes BLOB NOT NULL,
  encoding TEXT, encoding_guessed INTEGER NOT NULL DEFAULT 0, received_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE canonical_texts (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  source_id INTEGER NOT NULL REFERENCES sources(id), converter_version TEXT NOT NULL, canonical_json TEXT NOT NULL,
  assessment_json TEXT NOT NULL, confirmed_full_text INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
];

/// The DDL of migration 2: a canonical text remembers a failed attempt to
/// re-derive it (the converter version tried and the error), so the attempt
/// is not repeated on every open (#22).
const SCHEMA_V2: [&str; 2] = [
    "ALTER TABLE canonical_texts ADD COLUMN rederive_failed_version TEXT",
    "ALTER TABLE canonical_texts ADD COLUMN rederive_error TEXT",
];

/// The DDL of migration 3: a source keeps the notices given when it was
/// stored (intake's and storage's notices about its identifiers, and a
/// mismatch kept under the debugging setting), shown on every later open of
/// a text derived from it (#25).
const SCHEMA_V3: [&str; 1] =
    ["ALTER TABLE sources ADD COLUMN notices_json TEXT NOT NULL DEFAULT '[]'"];

/// The DDL of migration 4: a paper keeps why the document its last lookup
/// fetched was not stored on it, shown when it is reopened without text (#25).
const SCHEMA_V4: [&str; 1] = ["ALTER TABLE papers ADD COLUMN refusal TEXT"];

/// The DDL of migration 5: conversations with one paper, their turns, and the
/// verified quotes each answer cites (2b). A conversation is on one canonical
/// text, so a quote's span always points into it.
const SCHEMA_V5: [&str; 3] = [
    "CREATE TABLE conversations (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id), created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE turns (id INTEGER PRIMARY KEY, conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  question TEXT NOT NULL, answer TEXT NOT NULL, status TEXT NOT NULL, error TEXT, model TEXT NOT NULL, mode TEXT NOT NULL,
  passages_json TEXT NOT NULL, input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE quotes (id INTEGER PRIMARY KEY, turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, number INTEGER, quote TEXT NOT NULL, span_start INTEGER, span_end INTEGER, similarity REAL NOT NULL)",
];

/// The DDL of migration 6: PICO runs on one paper (2c), their four parts, and
/// the paper's spans backing each. A run is on one canonical text, so a
/// citation's span always points into it; its wording is re-read from there.
const SCHEMA_V6: [&str; 3] = [
    "CREATE TABLE pico_runs (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id), model TEXT NOT NULL,
  suitability_json TEXT, suitability_from_abstract INTEGER, extracted INTEGER NOT NULL, study_type TEXT, sample_size TEXT,
  overall_confidence REAL, condensed_from_chars INTEGER, condensation_status TEXT, notes_json TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE pico_parts (id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES pico_runs(id) ON DELETE CASCADE,
  part TEXT NOT NULL, description TEXT NOT NULL, state TEXT NOT NULL, confidence REAL,
  quotes_not_found_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL)",
    "CREATE TABLE pico_citations (id INTEGER PRIMARY KEY, part_id INTEGER NOT NULL REFERENCES pico_parts(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, span_start INTEGER NOT NULL, span_end INTEGER NOT NULL,
  similarity REAL NOT NULL, exact INTEGER NOT NULL)",
];

/// The DDL of migration 7: why `find_passage`'s guard rejected a quote
/// (bmlib #632), stored as bmlib names it, so an unlocated quote can say so.
const SCHEMA_V7: [&str; 1] = ["ALTER TABLE quotes ADD COLUMN contradiction TEXT"];

/// The DDL of migration 8: hand-offs received from other apps, kept until the
/// user opens or discards them. A refused hand-off is a row with only
/// `refusal`; one without full text has no `kind` or `bytes`.
const SCHEMA_V8: [&str; 1] = ["CREATE TABLE handoffs (
    id INTEGER PRIMARY KEY,
    received_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    sender TEXT, title TEXT, pmid TEXT, doi TEXT, pmc_id TEXT,
    notices_json TEXT NOT NULL DEFAULT '[]',
    kind TEXT, file_name TEXT, source TEXT, bytes BLOB, refusal TEXT)"];

/// The DDL of migration 9: a PICO quote the paper contradicts, kept apart
/// from the ones not found with why it was refused (bmlib #647), as
/// `[{"quote", "contradiction"}]` in bmlib's names.
const SCHEMA_V9: [&str; 1] =
    ["ALTER TABLE pico_parts ADD COLUMN quotes_contradicted_json TEXT NOT NULL DEFAULT '[]'"];

/// The DDL of migration 10: a PDF kept beside another source, for the
/// *Original* tab: the JATS a paper's text was read from does not show as
/// the paper does, so the PDF fetched with it is kept, naming that source
/// (bmlib #739). An ordinary source has none. Indexed: the column sits after
/// `bytes`, so an unindexed lookup would read every stored document.
const SCHEMA_V10: [&str; 2] = [
    "ALTER TABLE sources ADD COLUMN pdf_beside INTEGER REFERENCES sources(id) ON DELETE CASCADE",
    "CREATE INDEX sources_pdf_beside ON sources(pdf_beside)",
];

/// The DDL of migration 11 before its digests are filled in: a source's
/// bytes move to their own table, so a source kept in the shared library
/// (design 2026-11-13, §5.2) has none here. `place` says where they are
/// (`app`, `waiting` or `library`, see `store::SourcePlace`), `sha256` is the
/// reference into the library, and `library_note` says why a waiting source
/// is not in the library yet. SQLite cannot drop `NOT NULL` from `bytes`
/// without rebuilding `sources`, which other tables reference, so the bytes
/// move out instead.
const SCHEMA_V11_BEFORE: [&str; 5] = [
    "CREATE TABLE source_bytes (source_id INTEGER PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
  bytes BLOB NOT NULL)",
    "INSERT INTO source_bytes (source_id, bytes) SELECT id, bytes FROM sources",
    "ALTER TABLE sources ADD COLUMN sha256 TEXT",
    "ALTER TABLE sources ADD COLUMN place TEXT NOT NULL DEFAULT 'app'",
    "ALTER TABLE sources ADD COLUMN library_note TEXT",
];

/// The DDL of migration 11 after its digests are filled in: `bytes` goes,
/// and a document without identifiers is found by its digest
/// (`store::holder_of_source`).
const SCHEMA_V11_AFTER: [&str; 2] = [
    "ALTER TABLE sources DROP COLUMN bytes",
    "CREATE INDEX sources_digest ON sources(kind, sha256)",
];

/// The DDL of migration 12: a paper names its identifier columns filled
/// from a looked-up record, as a JSON array of column names. Such an
/// identifier finds the paper but never refuses a document, whose own
/// identifier replaces it (#39).
const SCHEMA_V12: [&str; 1] =
    ["ALTER TABLE papers ADD COLUMN record_ids_json TEXT NOT NULL DEFAULT '[]'"];

/// The DDL of migration 13: PRISMA 2020 runs (design 2026-11-18, §7), stored
/// part by part so a stopped or failed run keeps what it finished. A run is
/// on one canonical text, so a citation's span always points into it. The
/// part plan is stored when the run starts; `item_ids_json` lists a part's
/// checklist ids in order, and id order is the parts' order. A shown item
/// row belongs to a non-`recheck` part. A re-check swaps answers with it: the
/// shown row takes the re-check's answer and names its part in
/// `recheck_part_id`, and the re-check's own row keeps the answer it
/// replaced, so both stay stored, each once.
const SCHEMA_V13: [&str; 4] = [
    "CREATE TABLE prisma_runs (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id), model TEXT NOT NULL,
  suitability_json TEXT, suitability_from_abstract INTEGER, forced INTEGER NOT NULL, variant TEXT,
  status TEXT NOT NULL CHECK (status IN ('incomplete', 'complete')),
  created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE prisma_parts (id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES prisma_runs(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('plan', 'half', 'missing', 'recheck')), item_ids_json TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending', 'done', 'split', 'failed')),
  condensed_from_chars INTEGER, condensation_status TEXT, notes_json TEXT NOT NULL DEFAULT '[]',
  error_kind TEXT, error_message TEXT)",
    "CREATE TABLE prisma_items (id INTEGER PRIMARY KEY, part_id INTEGER NOT NULL REFERENCES prisma_parts(id) ON DELETE CASCADE,
  item_id TEXT NOT NULL, model_judgement TEXT NOT NULL, judgement TEXT NOT NULL, unbacked INTEGER NOT NULL,
  explanation TEXT NOT NULL, condensed INTEGER NOT NULL, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL, first_judgement TEXT,
  recheck_part_id INTEGER REFERENCES prisma_parts(id), UNIQUE (part_id, item_id))",
    "CREATE TABLE prisma_citations (id INTEGER PRIMARY KEY,
  prisma_item_id INTEGER NOT NULL REFERENCES prisma_items(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, span_start INTEGER NOT NULL, span_end INTEGER NOT NULL,
  similarity REAL NOT NULL, exact INTEGER NOT NULL)",
];

/// The DDL of migration 14: a PRISMA part keeps the checklist ids its reply
/// answered although the part did not ask them (bmlib #808), as a JSON array,
/// so the tab can say the model went beyond its question (#152).
const SCHEMA_V14: [&str; 1] =
    ["ALTER TABLE prisma_parts ADD COLUMN unasked_json TEXT NOT NULL DEFAULT '[]'"];

/// The DDL of migration 15: Evidence weight runs (design 2026-11-24, §6),
/// stored step by step so a stopped or failed run keeps what it finished. A
/// run is on one canonical text, so a citation's span always points into it;
/// its wording is re-read from there. A run starts with its `design` step; the
/// design adds the `outcomes` step, and the outcomes add RoB 2's plan
/// (`evidence_store`). Each step's result has its own table, keyed by the
/// step, and `evidence_citations.owner_id` is the owning row's id (the step's
/// for a design and an analysis). Enum columns keep the names bmlib gave, as
/// text, so a run stays readable when bmlib's rules move on.
const SCHEMA_V15: [&str; 15] = [
    "CREATE TABLE evidence_runs (id INTEGER PRIMARY KEY, paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id), model TEXT NOT NULL,
  design_prompt_version INTEGER NOT NULL, outcome_prompt_version INTEGER NOT NULL,
  rob2_prompt_version INTEGER NOT NULL, algorithm_version TEXT NOT NULL, ladder_version TEXT NOT NULL,
  ladder_settings_json TEXT NOT NULL, status TEXT NOT NULL CHECK (status IN ('incomplete', 'complete')),
  kind TEXT CHECK (kind IS NULL OR kind IN ('not_covered', 'no_primary_outcome', 'assessed')),
  created_at TEXT NOT NULL DEFAULT (datetime('now')), first_shown_at TEXT)",
    "CREATE TABLE evidence_steps (id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES evidence_runs(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('design', 'outcomes', 'domain', 'escalation')),
  domain TEXT CHECK (domain IS NULL OR domain IN ('D1', 'D2', 'D3', 'D4', 'D5')), outcome INTEGER,
  status TEXT NOT NULL CHECK (status IN ('pending', 'done', 'failed')), condensed INTEGER,
  error_message TEXT, error_retryable INTEGER, error_status INTEGER, UNIQUE (run_id, position))",
    "CREATE TABLE evidence_designs (step_id INTEGER PRIMARY KEY REFERENCES evidence_steps(id) ON DELETE CASCADE,
  design TEXT NOT NULL, rct_layout TEXT, reasoning TEXT NOT NULL, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL)",
    "CREATE TABLE evidence_outcomes (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  name TEXT NOT NULL, timepoint TEXT, measure TEXT, scale TEXT, estimate REAL, ci_low REAL, ci_high REAL,
  ci_level REAL, n_analysed INTEGER, result_error TEXT, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL, UNIQUE (step_id, position))",
    "CREATE TABLE evidence_domains (step_id INTEGER PRIMARY KEY REFERENCES evidence_steps(id) ON DELETE CASCADE,
  judgement TEXT NOT NULL, ignored_json TEXT NOT NULL, facts_outcome TEXT)",
    "CREATE TABLE evidence_answers (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE, question_id TEXT NOT NULL,
  answer TEXT NOT NULL, reasoning TEXT NOT NULL, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL, UNIQUE (step_id, question_id))",
    "CREATE TABLE evidence_d5_facts (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE, fact TEXT NOT NULL,
  claimed INTEGER NOT NULL, verdict TEXT NOT NULL, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL, UNIQUE (step_id, fact))",
    "CREATE TABLE evidence_d5_measurements (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  label TEXT NOT NULL, second_look_asked INTEGER NOT NULL, second_look_error TEXT,
  second_look_retryable INTEGER NOT NULL, second_look_status INTEGER, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL)",
    "CREATE TABLE evidence_d5_analyses (step_id INTEGER PRIMARY KEY REFERENCES evidence_steps(id) ON DELETE CASCADE,
  differs INTEGER NOT NULL, quotes_not_found_json TEXT NOT NULL,
  quotes_contradicted_json TEXT NOT NULL, quotes_dropped INTEGER NOT NULL)",
    "CREATE TABLE evidence_outcome_results (step_id INTEGER PRIMARY KEY REFERENCES evidence_steps(id) ON DELETE CASCADE,
  escalation TEXT NOT NULL CHECK (escalation IN ('not_needed', 'asked', 'failed')), escalate INTEGER,
  escalation_reasoning TEXT, overall TEXT, ladder_start TEXT, ladder_level TEXT, ladder_weight REAL,
  ladder_error TEXT)",
    "CREATE TABLE evidence_ladder_steps (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  reason TEXT NOT NULL, judgement TEXT, n INTEGER, threshold INTEGER, levels INTEGER NOT NULL)",
    "CREATE TABLE evidence_citations (id INTEGER PRIMARY KEY,
  step_id INTEGER NOT NULL REFERENCES evidence_steps(id) ON DELETE CASCADE,
  owner TEXT NOT NULL CHECK (owner IN ('design', 'outcome', 'answer', 'fact', 'measurement', 'analysis')),
  owner_id INTEGER NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('quote', 'named', 'result', 'second_look', 'planned', 'reported')),
  position INTEGER NOT NULL, span_start INTEGER NOT NULL, span_end INTEGER NOT NULL,
  similarity REAL NOT NULL, exact INTEGER NOT NULL)",
    // These are read and deleted by their step; unindexed, each lookup would read every paper's.
    "CREATE INDEX evidence_citations_step ON evidence_citations(step_id)",
    "CREATE INDEX evidence_d5_measurements_step ON evidence_d5_measurements(step_id)",
    "CREATE INDEX evidence_ladder_steps_step ON evidence_ladder_steps(step_id)",
];

/// The DDL of migration 16: an Evidence weight run whose stored outcomes
/// left no room for the paper in its model's window is marked, so the tab no
/// longer offers a Continue that cannot succeed (#166).
const SCHEMA_V16: [&str; 1] = [
    "ALTER TABLE evidence_runs ADD COLUMN too_long INTEGER NOT NULL DEFAULT 0 CHECK (too_long IN (0, 1))",
];

/// The DDL of migration 17: the reader's own appraisal of a paper (design
/// 2026-11-26, §8), in tables of its own beside the machine's runs. An
/// appraisal is on one canonical text, so a mark's span always points into
/// it; its wording is re-read from there. Its versions are the first record
/// (`number` 0), then each revision after the reveal (1, 2, …); answers,
/// domains and overalls belong to one version. A NULL `outcome` is D1's, the
/// study's, hence the `IFNULL` in the unique indexes. A run paired with an
/// appraisal names it in `appraisal_id` (`appraisal_store`).
const SCHEMA_V17: [&str; 10] = [
    "CREATE TABLE evidence_appraisals (id INTEGER PRIMARY KEY,
  paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id) ON DELETE CASCADE,
  blind INTEGER NOT NULL CHECK (blind IN (0, 1)), started_at TEXT NOT NULL DEFAULT (datetime('now')),
  confirmed_at TEXT, revealed_at TEXT, saved_at TEXT, set_aside_at TEXT, design TEXT, rct_layout TEXT)",
    "CREATE UNIQUE INDEX evidence_appraisals_open ON evidence_appraisals(paper_id) WHERE set_aside_at IS NULL",
    "CREATE TABLE evidence_appraisal_outcomes (id INTEGER PRIMARY KEY,
  appraisal_id INTEGER NOT NULL REFERENCES evidence_appraisals(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, from_proposed INTEGER, name TEXT NOT NULL, timepoint TEXT, measure TEXT,
  scale TEXT, estimate REAL, ci_low REAL, ci_high REAL, ci_level REAL, n_analysed INTEGER,
  UNIQUE (appraisal_id, position))",
    "CREATE TABLE evidence_appraisal_versions (id INTEGER PRIMARY KEY,
  appraisal_id INTEGER NOT NULL REFERENCES evidence_appraisals(id) ON DELETE CASCADE,
  number INTEGER NOT NULL, algorithm_version TEXT NOT NULL, ladder_version TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')), frozen_at TEXT, closed_at TEXT,
  UNIQUE (appraisal_id, number))",
    "CREATE TABLE evidence_appraisal_answers (id INTEGER PRIMARY KEY,
  version_id INTEGER NOT NULL REFERENCES evidence_appraisal_versions(id) ON DELETE CASCADE,
  domain TEXT NOT NULL CHECK (domain IN ('D1', 'D2', 'D3', 'D4', 'D5')), outcome INTEGER,
  question_id TEXT NOT NULL, answer TEXT CHECK (answer IS NULL OR answer IN ('Y', 'PY', 'PN', 'N', 'NI')),
  mark_start INTEGER, mark_end INTEGER,
  used_protocol INTEGER NOT NULL DEFAULT 0 CHECK (used_protocol IN (0, 1)),
  used_registry INTEGER NOT NULL DEFAULT 0 CHECK (used_registry IN (0, 1)),
  used_supplement INTEGER NOT NULL DEFAULT 0 CHECK (used_supplement IN (0, 1)))",
    "CREATE UNIQUE INDEX evidence_appraisal_answers_key
  ON evidence_appraisal_answers(version_id, domain, IFNULL(outcome, -1), question_id)",
    "CREATE TABLE evidence_appraisal_domains (id INTEGER PRIMARY KEY,
  version_id INTEGER NOT NULL REFERENCES evidence_appraisal_versions(id) ON DELETE CASCADE,
  domain TEXT NOT NULL CHECK (domain IN ('D1', 'D2', 'D3', 'D4', 'D5')), outcome INTEGER,
  derived TEXT, override TEXT, note TEXT)",
    "CREATE UNIQUE INDEX evidence_appraisal_domains_key
  ON evidence_appraisal_domains(version_id, domain, IFNULL(outcome, -1))",
    "CREATE TABLE evidence_appraisal_overalls (id INTEGER PRIMARY KEY,
  version_id INTEGER NOT NULL REFERENCES evidence_appraisal_versions(id) ON DELETE CASCADE,
  outcome INTEGER NOT NULL, escalate INTEGER CHECK (escalate IS NULL OR escalate IN (0, 1)),
  derived TEXT, override TEXT, ladder_start TEXT, ladder_level TEXT, ladder_weight REAL,
  ladder_error TEXT, ladder_steps_json TEXT, UNIQUE (version_id, outcome))",
    "ALTER TABLE evidence_runs ADD COLUMN appraisal_id INTEGER REFERENCES evidence_appraisals(id) ON DELETE CASCADE",
];

/// The DDL of migration 18: named reviewers, and what each was shown. A
/// reviewer has a private `uuid` (never sent to the webview), a name kept as
/// typed but trimmed, and `name_key`, its lower case, which must be unique.
/// The consent columns (`consented_at`, `consent_version`, `name_in_export`)
/// hold the export's consent, written by `reviewers::give_consent` and
/// `withdraw_consent`. An
/// appraisal belongs to a reviewer and records the expertise they declared
/// when it started; one reviewer may have one open appraisal per paper. A
/// run's first showing is kept per reviewer in `evidence_shown_marks`; the
/// rows that exist now have no reviewer until the first one is added
/// (`reviewers::add_reviewer`), and `evidence_runs.first_shown_at`, copied
/// into those marks, goes.
const SCHEMA_V18: [&str; 8] = [
    "CREATE TABLE reviewers (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, expertise TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  consented_at TEXT, consent_version INTEGER,
  name_in_export INTEGER NOT NULL DEFAULT 0 CHECK (name_in_export IN (0, 1)))",
    "ALTER TABLE evidence_appraisals ADD COLUMN reviewer_id INTEGER REFERENCES reviewers(id)",
    "ALTER TABLE evidence_appraisals ADD COLUMN expertise_at_start TEXT",
    "DROP INDEX evidence_appraisals_open",
    "CREATE UNIQUE INDEX evidence_appraisals_open
  ON evidence_appraisals(paper_id, reviewer_id) WHERE set_aside_at IS NULL",
    "CREATE TABLE evidence_shown_marks (
  run_id INTEGER NOT NULL REFERENCES evidence_runs(id) ON DELETE CASCADE,
  reviewer_id INTEGER REFERENCES reviewers(id), first_shown_at TEXT NOT NULL,
  UNIQUE (run_id, reviewer_id))",
    "INSERT INTO evidence_shown_marks (run_id, first_shown_at)
  SELECT id, first_shown_at FROM evidence_runs WHERE first_shown_at IS NOT NULL",
    "ALTER TABLE evidence_runs DROP COLUMN first_shown_at",
];

/// The DDL of migration 20: whether a reviewer is blind to the machine's
/// verdicts (Overview design 2026-12-07, §5). Existing reviewers stay blind,
/// which is what every reviewer was before the setting existed.
const SCHEMA_V20: [&str; 1] =
    ["ALTER TABLE reviewers ADD COLUMN blind INTEGER NOT NULL DEFAULT 1 CHECK (blind IN (0, 1))"];

/// The DDL of migration 21: the stored inputs of a paper's retraction status
/// (design 2026-12-08, §5.3). Crossref's raw answer for the paper's DOI, an
/// HTTP status and body or the failure in words (never both), parsed again
/// each time it is read; and the record's publication types, as JSON.
const SCHEMA_V21: [&str; 2] = [
    "CREATE TABLE crossref_checks (paper_id TEXT PRIMARY KEY REFERENCES papers(id) ON DELETE CASCADE,
  doi TEXT NOT NULL, asked_at TEXT NOT NULL DEFAULT (datetime('now')),
  http_status INTEGER, body BLOB, error TEXT,
  CHECK ((error IS NULL AND http_status IS NOT NULL AND body IS NOT NULL)
      OR (error IS NOT NULL AND http_status IS NULL AND body IS NULL)))",
    "CREATE TABLE publication_types (paper_id TEXT PRIMARY KEY REFERENCES papers(id) ON DELETE CASCADE,
  types_json TEXT NOT NULL, looked_up_at TEXT NOT NULL DEFAULT (datetime('now')))",
];

/// The DDL of migration 22: transparency runs (design 2026-12-09, §5),
/// stored step by step so a stopped or failed run keeps what it finished. A
/// run is on one canonical text and starts with its `assess` step (all five
/// statements); a condensed reply adds one `recheck` step per statement it
/// found not reported. A done step holds bmlib's reply whole
/// (`TransparencyReply::to_json`), its citations' spans pointing into the
/// run's text. A run is complete when every step is done, so no status is
/// stored.
const SCHEMA_V22: [&str; 2] = [
    "CREATE TABLE transparency_runs (id INTEGER PRIMARY KEY,
  paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
  canonical_id INTEGER NOT NULL REFERENCES canonical_texts(id), model TEXT NOT NULL,
  prompt_version INTEGER NOT NULL, created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    "CREATE TABLE transparency_steps (id INTEGER PRIMARY KEY,
  run_id INTEGER NOT NULL REFERENCES transparency_runs(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('assess', 'recheck')), statement TEXT,
  status TEXT NOT NULL CHECK (status IN ('pending', 'done', 'failed')),
  reply_json TEXT, error_kind TEXT, error_message TEXT,
  CHECK ((kind = 'assess') = (statement IS NULL)),
  CHECK ((status = 'done') = (reply_json IS NOT NULL)))",
];

/// The DDL of migration 23: appraisal files other reviewers exported, each
/// kept whole as received (agreement design 2026-12-28, §6) with what the
/// list shows of it, so the list never reads `content`. They belong to the
/// install and refer to no other table; `reviewer_uuid` is a reviewer of
/// another install, or one of this one's own whose file came back.
const SCHEMA_V23: [&str; 1] = [
    "CREATE TABLE imported_appraisal_files (id INTEGER PRIMARY KEY,
  sha256 TEXT NOT NULL UNIQUE, reviewer_uuid TEXT NOT NULL, reviewer_name TEXT,
  expertise TEXT NOT NULL, exported_at TEXT NOT NULL, appraisals INTEGER NOT NULL,
  runs INTEGER NOT NULL, rules_not_checked INTEGER NOT NULL,
  imported_at TEXT NOT NULL DEFAULT (datetime('now')), content TEXT NOT NULL)",
];

/// The DDL of migration 24: the papers a reviewer has seen in the agreement
/// view (design 2026-12-28, §9), one row for each distinct reference an
/// imported file held when they opened it: its identifiers and its text's
/// SHA-256 ([`crate::agreement_marks`]). A row refers to no import and no
/// paper of this install, and is never deleted, not even with its file.
const SCHEMA_V24: [&str; 1] = ["CREATE TABLE agreement_seen_marks (id INTEGER PRIMARY KEY,
  reviewer_id INTEGER NOT NULL REFERENCES reviewers(id),
  pmid TEXT, ppr TEXT, doi TEXT, pmc_id TEXT, text_sha256 TEXT NOT NULL,
  seen_at TEXT NOT NULL DEFAULT (datetime('now')))"];

/// The DDL of migration 19 before the UUIDs are made: an appraisal and a run
/// each get a `uuid`, the name they keep in every exported file (design
/// 2026-12-04, §6). The column is nullable, as SQLite adds no `NOT NULL`
/// column without a default; `start_appraisal` and `insert_run` always set it.
const SCHEMA_V19_BEFORE: [&str; 2] = [
    "ALTER TABLE evidence_appraisals ADD COLUMN uuid TEXT",
    "ALTER TABLE evidence_runs ADD COLUMN uuid TEXT",
];

/// The tables migration 19 gives a `uuid`.
const UUID_TABLES: [&str; 2] = ["evidence_appraisals", "evidence_runs"];

/// The DDL of migration 19 after the UUIDs are made: they are unique, and
/// the record of each export (design §7). `evidence_exports` is one file a
/// reviewer wrote; `evidence_export_records` holds, for each appraisal and
/// run in it, the digest of the form it was sent in, so the next incremental
/// export sends only what changed (`appraisal_export`).
const SCHEMA_V19_AFTER: [&str; 4] = [
    "CREATE UNIQUE INDEX evidence_appraisals_uuid ON evidence_appraisals(uuid)",
    "CREATE UNIQUE INDEX evidence_runs_uuid ON evidence_runs(uuid)",
    "CREATE TABLE evidence_exports (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE,
  reviewer_id INTEGER NOT NULL REFERENCES reviewers(id),
  kind TEXT NOT NULL CHECK (kind IN ('incremental', 'full')), exported_at TEXT NOT NULL)",
    "CREATE TABLE evidence_export_records (
  export_id INTEGER NOT NULL REFERENCES evidence_exports(id) ON DELETE CASCADE,
  record TEXT NOT NULL CHECK (record IN ('appraisal', 'run')),
  uuid TEXT NOT NULL, digest TEXT NOT NULL, UNIQUE (export_id, record, uuid))",
];

/// Migration 19 (see [`SCHEMA_V19_BEFORE`]): every appraisal and run stored
/// so far gets a random UUID, made here once.
fn migrate_v19(db: &mut dyn Db) -> Result<(), DbError> {
    run_all(db, &SCHEMA_V19_BEFORE)?;
    for table in UUID_TABLES {
        for row in fetch_all(db, &format!("SELECT id FROM {table}"), &[])? {
            execute(
                db,
                &format!("UPDATE {table} SET uuid = ? WHERE id = ?"),
                &[
                    Value::from(Uuid::new_v4().to_string()),
                    Value::from(row.get_i64("id")?),
                ],
            )?;
        }
    }
    run_all(db, &SCHEMA_V19_AFTER)
}

/// Migration 11 (see [`SCHEMA_V11_BEFORE`]): every stored source's SHA-256
/// is computed here, one row at a time, so memory holds one source's bytes
/// at a time.
fn migrate_v11(db: &mut dyn Db) -> Result<(), DbError> {
    run_all(db, &SCHEMA_V11_BEFORE)?;
    let ids = fetch_all(db, "SELECT source_id FROM source_bytes", &[])?;
    for row in ids {
        let id = row.get_i64("source_id")?;
        let row = fetch_one(
            db,
            "SELECT bytes FROM source_bytes WHERE source_id = ?",
            &[Value::from(id)],
        )?;
        let digest = match row.as_ref().map(|r| r.get("bytes")).transpose()? {
            Some(Value::Blob(b)) => sha256_hex(b),
            // `bytes BLOB NOT NULL` still takes a TEXT value, so hash its UTF-8.
            Some(Value::Text(t)) => sha256_hex(t.as_bytes()),
            other => {
                return Err(DbError::Column(format!(
                    "source {id}'s bytes are not a BLOB: {other:?}"
                )))
            }
        };
        execute(
            db,
            "UPDATE sources SET sha256 = ? WHERE id = ?",
            &[Value::from(digest), Value::from(id)],
        )?;
    }
    run_all(db, &SCHEMA_V11_AFTER)
}

/// Every migration, in order. bmlib records the applied ones in `schema_version`.
pub fn migrations() -> Vec<Migration> {
    vec![
        Migration::new(1, "initial schema", |db| run_all(db, &SCHEMA_V1)),
        Migration::new(2, "failed re-derive recorded", |db| run_all(db, &SCHEMA_V2)),
        Migration::new(3, "notices stored with a source", |db| {
            run_all(db, &SCHEMA_V3)
        }),
        Migration::new(4, "lookup refusal stored with a paper", |db| {
            run_all(db, &SCHEMA_V4)
        }),
        Migration::new(5, "conversations, turns and quotes", |db| {
            run_all(db, &SCHEMA_V5)
        }),
        Migration::new(6, "PICO runs, parts and citations", |db| {
            run_all(db, &SCHEMA_V6)
        }),
        Migration::new(7, "why a quote was rejected", |db| run_all(db, &SCHEMA_V7)),
        Migration::new(8, "hand-offs received from other apps", |db| {
            run_all(db, &SCHEMA_V8)
        }),
        Migration::new(
            9,
            "a PICO quote the paper contradicts keeps its reason",
            |db| run_all(db, &SCHEMA_V9),
        ),
        Migration::new(10, "a PDF kept beside another source", |db| {
            run_all(db, &SCHEMA_V10)
        }),
        Migration::new(11, "sources by digest, bytes kept apart", migrate_v11),
        Migration::new(12, "identifiers taken from a record", |db| {
            run_all(db, &SCHEMA_V12)
        }),
        Migration::new(13, "PRISMA 2020 runs, parts, items and citations", |db| {
            run_all(db, &SCHEMA_V13)
        }),
        Migration::new(14, "a PRISMA part keeps the items answered unasked", |db| {
            run_all(db, &SCHEMA_V14)
        }),
        Migration::new(15, "Evidence weight runs, steps and results", |db| {
            run_all(db, &SCHEMA_V15)
        }),
        Migration::new(16, "an Evidence weight run too long for its window", |db| {
            run_all(db, &SCHEMA_V16)
        }),
        Migration::new(17, "Evidence weight appraisals", |db| {
            run_all(db, &SCHEMA_V17)
        }),
        Migration::new(18, "reviewers, and what each was shown", |db| {
            run_all(db, &SCHEMA_V18)
        }),
        Migration::new(
            19,
            "a UUID on appraisals and runs, and the exports",
            migrate_v19,
        ),
        Migration::new(20, "a reviewer's blinding setting", |db| {
            run_all(db, &SCHEMA_V20)
        }),
        Migration::new(
            21,
            "retraction checks: Crossref answers and publication types",
            |db| run_all(db, &SCHEMA_V21),
        ),
        Migration::new(22, "transparency runs and steps", |db| {
            run_all(db, &SCHEMA_V22)
        }),
        Migration::new(23, "appraisal files imported from other reviewers", |db| {
            run_all(db, &SCHEMA_V23)
        }),
        Migration::new(24, "papers seen in the agreement view", |db| {
            run_all(db, &SCHEMA_V24)
        }),
    ]
}

/// Runs one migration's statements in order.
fn run_all(db: &mut dyn Db, ddl: &[&str]) -> Result<(), DbError> {
    for statement in ddl {
        execute(db, statement, &[])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Versions are sequential from 1, as bmlib requires.
    #[test]
    fn versions_are_sequential() {
        let v: Vec<i64> = migrations().iter().map(|m| m.version).collect();
        assert_eq!(
            v,
            vec![
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
                24
            ]
        );
    }
}
