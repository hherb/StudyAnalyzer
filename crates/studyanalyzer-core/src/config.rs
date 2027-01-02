//! Every limit, default and name the core uses lives here (no magic numbers).

/// The product name shown in window titles and messages.
pub const APP_NAME: &str = "StudyAnalyzer";

/// The longest free-text or stored identifier accepted, in characters.
/// The check runs after surrounding whitespace is trimmed, so padding does not
/// count. Anything longer is refused before it is looked at, so a hostile
/// hand-off file cannot push an oversized string through the validators.
pub const MAX_IDENTIFIER_CHARS: usize = 256;

/// The prefix of a PMC ID, the PubMed Central archive's identifier.
pub const PMC_PREFIX: &str = "PMC";

/// The prefix of a preprint accession (PubMed's `PPR` numbers), followed by digits.
pub const PREPRINT_PREFIX: &str = "PPR";

/// The leading part of every DOI, the Crossref/DataCite namespace.
pub const DOI_NAMESPACE: &str = "10.";

/// The fewest digits a DOI registrant code may have.
pub const DOI_REGISTRANT_MIN_DIGITS: usize = 4;

/// The most digits a DOI registrant code may have.
pub const DOI_REGISTRANT_MAX_DIGITS: usize = 9;

/// The largest PDF accepted, in bytes (100 MB). Scanned papers are big; the
/// limit only stops absurd files before they are written to scratch space.
pub const MAX_PDF_BYTES: usize = 100 * 1024 * 1024;

/// Whether a paper whose full text is JATS also has its PDF fetched, for the
/// *Original* tab: the JATS is what gets processed, the PDF what gets shown
/// (bmlib's `fetch_pdf_with_jats`, #739). Costs a few extra requests and up to
/// one PDF download per JATS paper looked up (a cached JATS hit is served as
/// it is).
pub const FETCH_PDF_WITH_JATS: bool = true;

/// The largest JATS, Markdown or plain-text file accepted, in bytes (20 MB).
pub const MAX_TEXT_BYTES: usize = 20 * 1024 * 1024;

/// The largest HTML file accepted, in bytes: the text cap plus 10% for markup
/// (22 MB), since a saved page may carry `data:` images. bmlib caps what its
/// parse time grows with, not the page's length: a page holding more than
/// `HTML_MAX_TAGS` `<` (bmlib #656), one whose parse builds too many elements
/// (#723), or one still parsing after `HTML_PARSE_SECONDS` (#563) is refused,
/// so a page under this cap can still be refused, saying why.
pub const MAX_HTML_BYTES: usize = 22 * 1024 * 1024;

/// How many leading bytes of an HTML or XML file are searched for a charset
/// declaration (the HTML standard's prescan window).
pub const HTML_CHARSET_PRESCAN_BYTES: usize = 1024;

/// How many leading characters of a paste are looked at to tell XML or HTML
/// (enough for the longest marker, `<!doctype html`).
pub const PASTE_SNIFF_CHARS: usize = 16;

/// The magic bytes every PDF file starts with.
pub const PDF_MAGIC: &[u8] = b"%PDF-";

/// The file extension (lower case, no dot) that means PDF; a file named so
/// without [`PDF_MAGIC`] is refused as not a PDF.
pub const PDF_EXTENSION: &str = "pdf";

/// The file extensions (lower case, no dot) that mean JATS XML.
pub const JATS_EXTENSIONS: [&str; 2] = ["xml", "nxml"];

/// The file extensions that mean HTML.
pub const HTML_EXTENSIONS: [&str; 2] = ["html", "htm"];

/// The file extensions that mean Markdown.
pub const MARKDOWN_EXTENSIONS: [&str; 2] = ["md", "markdown"];

/// The file extension that means plain text.
pub const PLAIN_TEXT_EXTENSION: &str = "txt";

/// Every file extension the file dialog offers as a paper (the formats above).
pub const PAPER_FILE_EXTENSIONS: [&str; 8] = [
    PDF_EXTENSION,
    JATS_EXTENSIONS[0],
    JATS_EXTENSIONS[1],
    HTML_EXTENSIONS[0],
    HTML_EXTENSIONS[1],
    MARKDOWN_EXTENSIONS[0],
    MARKDOWN_EXTENSIONS[1],
    PLAIN_TEXT_EXTENSION,
];

/// The `format` value that marks a hand-off file.
pub const HANDOFF_FORMAT: &str = "studyanalyzer-handoff";

/// The hand-off format version this app reads; a larger one is refused.
pub const HANDOFF_VERSION: u64 = 1;

/// The file extension (lower case, no dot) of a hand-off file.
pub const HANDOFF_EXTENSION: &str = "studyanalyzer";

/// The UTF-8 byte order mark, which Windows tools write at the start of a
/// file; a hand-off file may start with it.
pub const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Room, in bytes, for everything in a hand-off file but the base64 full text.
pub const HANDOFF_MANIFEST_BYTES: usize = 1024 * 1024;

/// The largest hand-off file read, in bytes: the largest PDF in base64, plus
/// room for the rest.
pub const MAX_HANDOFF_BYTES: usize = MAX_PDF_BYTES.div_ceil(3) * 4 + HANDOFF_MANIFEST_BYTES;

/// The longest `sender`, `source` or `file_name` in a hand-off, in characters.
pub const MAX_HANDOFF_LABEL_CHARS: usize = 200;

/// The bidirectional embeddings, overrides and isolates (U+202A–U+202E,
/// U+2066–U+2069) a hand-off label refuses: together they can reorder how the
/// text after them displays (U+202C and U+2069 close an earlier one), so a
/// sender name could read as another (#69). They are
/// format characters, which `char::is_control` does not catch.
pub const BIDI_CONTROLS: [char; 9] = [
    '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}',
];

/// The invisible and line-separating characters a hand-off label refuses
/// beside [`BIDI_CONTROLS`] (#78), as inclusive ranges: the bidi marks
/// (U+200E, U+200F, U+061C), which can move neutral characters, the line and
/// paragraph separators (U+2028, U+2029), and the characters with which a
/// sender name could look like another: the soft hyphen (U+00AD), the
/// combining grapheme joiner (U+034F), the Hangul fillers (U+115F, U+1160,
/// U+3164, U+FFA0), the Mongolian vowel separator (U+180E), the zero-width
/// space (U+200B), the word joiner and invisible operators (U+2060–U+2064),
/// the deprecated format characters (U+206A–U+206F), the byte-order mark
/// (U+FEFF), the interlinear annotation characters (U+FFF9–U+FFFB) and the
/// tag characters (U+E0000–U+E007F, so a flag of a region is refused too).
/// U+200C and U+200D (ZWNJ, ZWJ) and the variation selectors pass: Persian
/// and Indic names, CJK names and emoji need them.
pub const LABEL_INVISIBLES: [std::ops::RangeInclusive<char>; 15] = [
    '\u{00AD}'..='\u{00AD}',
    '\u{034F}'..='\u{034F}',
    '\u{061C}'..='\u{061C}',
    '\u{115F}'..='\u{1160}',
    '\u{180E}'..='\u{180E}',
    '\u{200B}'..='\u{200B}',
    '\u{200E}'..='\u{200F}',
    '\u{2028}'..='\u{2029}',
    '\u{2060}'..='\u{2064}',
    '\u{206A}'..='\u{206F}',
    '\u{3164}'..='\u{3164}',
    '\u{FEFF}'..='\u{FEFF}',
    '\u{FFA0}'..='\u{FFA0}',
    '\u{FFF9}'..='\u{FFFB}',
    '\u{E0000}'..='\u{E007F}',
];

/// The longest `title` in a hand-off, in characters.
pub const MAX_HANDOFF_TITLE_CHARS: usize = 2000;

/// The longest `studyanalyzer://` link accepted, in characters.
pub const MAX_LINK_CHARS: usize = 2048;

/// The scheme of a hand-off link.
pub const LINK_SCHEME: &str = "studyanalyzer";

/// The host of a hand-off link.
pub const LINK_HOST: &str = "open";

/// What a hand-off from a link (which has no sender) is said to come from.
pub const LINK_ORIGIN: &str = "a studyanalyzer:// link";

/// The file name of the SQLite database inside the app's data directory.
pub const DB_FILE_NAME: &str = "studyanalyzer.sqlite3";

/// The size at which the log file is set aside and a new one begun. The log
/// plugin's own default deletes the file at 40 kB, a run's warnings with it.
pub const LOG_FILE_BYTES: u128 = 2 * 1024 * 1024;

/// How many earlier log files are kept beside the current one.
pub const LOG_FILES_KEPT: usize = 3;

/// The settings key under which the contact email for retrieval is stored.
pub const CONTACT_EMAIL_KEY: &str = "contact_email";

/// Crossref's public export of the Retraction Watch database (a CC0 CSV of
/// about 65 MB, monthly), lite's `RETRACTION_WATCH_EXPORT_URL`; it is sent
/// with `?mailto=` and the contact email (design 2026-12-08, §5.1).
pub const RETRACTION_WATCH_URL: &str = "https://api.labs.crossref.org/data/retractionwatch";

/// Days after its download date a copy of the export is stale and a new one
/// is fetched (lite's `RETRACTION_WATCH_MAX_AGE_DAYS`).
pub const RETRACTION_WATCH_MAX_AGE_DAYS: i64 = 35;

/// The least share of the notices of the copy in use a new copy must hold to
/// replace it; fewer means a truncated or partial download (lite's
/// `RETRACTION_WATCH_MIN_KEEP_RATIO`, §5.2).
pub const RETRACTION_WATCH_MIN_KEEP_RATIO: f64 = 0.95;

/// Hours a failed or refused download of the export waits before it is
/// tried again, across relaunches (as lite's `.refused`, §5.1).
pub const RETRACTION_WATCH_RETRY_HOURS: f64 = 24.0;

/// Seconds the export's download may wait for each read of its body (lite's
/// download timeout): a slow download is never cut off, a stalled one is.
pub const RETRACTION_WATCH_IDLE_SECONDS: u64 = 120;

/// Days a paper's stored Crossref answer stays fresh before the Overview
/// asks again (lite's `RETRACTION_CHECK_MAX_AGE_DAYS`, §5.3).
pub const CROSSREF_CHECK_MAX_AGE_DAYS: f64 = 7.0;

/// The settings key holding the export copy in use: its SHA-256 and how many
/// notices its index holds, so a new copy's count is checked against it
/// without rebuilding the old one (§5.2).
pub const RETRACTION_WATCH_IN_USE_KEY: &str = "retraction_watch_in_use";

/// The settings key holding the last failed download of the export: when it
/// failed and why (§5.1).
pub const RETRACTION_WATCH_FAILED_KEY: &str = "retraction_watch_failed";

/// The settings key holding the shared paper library's folder, when the
/// user has chosen one (design 2026-11-13); without it, sources stay in the
/// app's own storage.
pub const LIBRARY_PATH_KEY: &str = "library_path";

/// The settings key holding the library folder's security-scoped bookmark
/// (base64), on macOS: a sandboxed build reaches the folder through it after
/// a relaunch (`bookmark.rs`).
pub const LIBRARY_BOOKMARK_KEY: &str = "library_bookmark";

/// The settings key holding why the library could not be reached through
/// its bookmark at launch (it did not resolve, or resolved into the Trash),
/// until a launch reaches it or the setting changes. It ends an unreachable
/// reason only without a launch note (`library::configured_with`); a launch
/// note replaces it.
pub const LIBRARY_BOOKMARK_FAULT_KEY: &str = "library_bookmark_fault";

/// The names of macOS's Trash folders (the home folder's and each volume's):
/// a library bookmark that resolves into one is not followed there, since
/// emptying the Trash would delete the library.
pub const TRASH_FOLDERS: &[&str] = &[".Trash", ".Trashes"];

/// Where macOS mounts drives and network shares: a library whose volume
/// there is gone is on one not connected, which the launch does not mount
/// (#126).
pub const VOLUMES_DIR: &str = "/Volumes";

/// How long a look at the library folder may take before the folder counts
/// as not answering (#149): a network share still mounted while its server
/// is gone can block every look for minutes. Long enough for a sleeping
/// drive to spin up; a drive slower than this answers on the next try (at
/// launch, the next time the app comes to the front).
pub const LIBRARY_ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The environment variable macOS sets in a sandboxed process (its
/// container's id): there a bookmark whose access did not start gives no
/// access to the library folder.
pub const SANDBOX_ENV: &str = "APP_SANDBOX_CONTAINER_ID";

/// The title of the dialog that chooses the library folder.
pub const LIBRARY_DIALOG_TITLE: &str = "Choose the paper library folder";

/// The prefix of the settings keys naming each library folder this app has
/// opened (`library_opened:<folder>`; the key alone held the one folder an
/// older build kept): an empty folder becomes a library only while it is not
/// one of these, so a folder that comes back empty (an unmounted drive's
/// mount point) is unreachable, not a new library on the wrong disk.
pub const LIBRARY_OPENED_KEY: &str = "library_opened";

/// The settings key holding this installation's id in the library's records:
/// a lower-case UUID made on first use.
pub const LIBRARY_INSTALLATION_KEY: &str = "library_installation";

/// This app's name in the library's record file names.
pub const LIBRARY_APP: &str = "studyanalyzer";

/// The label of this installation's records when the machine's name cannot
/// be part of it (bmlib takes 1 to 200 characters, without control or bidi
/// characters).
pub const LIBRARY_LABEL_FALLBACK: &str = "StudyAnalyzer";

/// The settings key of the debugging switch that opens a document
/// contradicting its stored paper as a paper of its own instead of refusing it.
pub const KEEP_MISMATCHED_KEY: &str = "keep_mismatched";

/// What Settings calls that switch; error messages name it so the user can find it.
pub const KEEP_MISMATCHED_LABEL: &str = "Open a mismatching document as a paper of its own";

/// How long a connection waits for another connection's write lock before
/// failing; each command opens its own connection to the same WAL database.
pub const DB_BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The title given to a paper when neither its text nor its sender names one.
pub const UNTITLED_PAPER: &str = "Untitled paper";

/// The reason shown for a paper without full text when nothing more is known.
pub const NO_FULL_TEXT_YET: &str = "No full text has been added to this paper yet.";

/// The notice when a document replaces a text the user had confirmed as the
/// whole paper with one that differs (another file, or a renamed one).
pub const REPLACED_CONFIRMED_NOTICE: &str = "This document differs from the text you had confirmed as the whole paper, so it is stored as a new text and needs confirming again.";

/// How a notice about the PDF engine's messages begins; a re-derive finds the
/// old one by it to replace it.
pub const ENGINE_NOTICE_LEAD: &str =
    "The PDF engine reported problems while reading this file, so some text may be missing";

/// Bytes per megabyte, for messages shown to the user.
pub const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// How many times a failing network call is tried in all (first try included).
pub const RETRIEVAL_ATTEMPTS: u32 = 3;

/// The wait before the first retry; it doubles after each failed attempt.
pub const RETRY_BASE_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

/// The longest a lookup by identifier may take in all, every attempt and
/// retry included (StudyAnalyzer #7). A healthy lookup takes seconds; this
/// stops a blackholed network from holding the UI for many minutes. It is
/// checked before every request and retry, so it can be overrun by under a
/// second of rounding plus one backoff wait already begun.
pub const RETRIEVAL_DEADLINE: std::time::Duration = std::time::Duration::from_secs(120);

/// The lowest HTTP status that is a server error (5xx): a free PDF whose
/// server answered one may download on a retry.
pub const HTTP_SERVER_ERROR_MIN: u16 = 500;

/// HTTP client errors a retry may get past: 408 (request timeout) and 429
/// (too many requests). Any other 4xx refuses the PDF the same way again.
pub const HTTP_RETRYABLE_CLIENT_ERRORS: [u16; 2] = [408, 429];

/// bmlib's error for a request with no identifiers (service.rs, the start of `retrieve`).
pub const BMLIB_NO_IDENTIFIERS: &str = "No identifiers provided";

/// The `origin` stored for a source the user chose from a file.
pub const ORIGIN_UPLOAD: &str = "upload";

/// The `origin` stored for a source the user pasted as text.
pub const ORIGIN_PASTE: &str = "paste";

/// The mark that opens a quote in a model's answer.
pub const QUOTE_OPEN: &str = "<q>";

/// The mark that closes a quote in a model's answer.
pub const QUOTE_CLOSE: &str = "</q>";

/// The mark that opens a quote in an answer with no [`QUOTE_OPEN`]: some
/// models (deepseek-flash) ignore the format and write typographic quotes.
pub const FALLBACK_QUOTE_OPEN: &str = "“";

/// The mark that closes a [`FALLBACK_QUOTE_OPEN`] quote.
pub const FALLBACK_QUOTE_CLOSE: &str = "”";

/// The fewest words a curly-quoted span needs to count as a fallback quote;
/// shorter ones are terms (“per-protocol”) that would match almost anywhere.
/// bmlib's floor for an ellipsis piece, for the same reason.
pub const FALLBACK_QUOTE_MIN_WORDS: usize =
    bmlib::citations::passage_match::ELLIPSIS_PIECE_MIN_WORDS;

/// The least similarity at which a quote counts as found in the paper.
///
/// `find_passage`'s similarity is a character ratio, so one changed character
/// scores about `1 - 1/L` for a quote of `L` characters. bmlib's guard rejects
/// a match that reaches this value but changes a number, a negation or a
/// direction (#632; #946: in Chinese and Japanese too), or replaces or moves a
/// word (#651: the wrong arm named, the two arms swapped; #946: also at the
/// quote's very start or end; #949: an article added at the start is let by
/// unless the paper's word there is a number, a negation or a direction), or
/// starts just past a negation while it reads as a whole sentence (#950: even
/// verbatim, the paper's "No" left out), or runs an exponent into its number
/// (#528: "103" for the paper's "10³"). So this value only has to part a
/// dropped, doubled or added small word from what the guard does not see:
/// longer words dropped or added ("significantly"). A dropped or added word
/// passes in a sentence of about 25 characters per character of it, its space
/// included (a 3-letter word from about 100, a 13-letter one from about 350);
/// shorter near-verbatim quotes lose their citation (visibly). So does a word
/// added at the quote's edge where the paper's clause goes on.
///
/// Measured with `tests/quote_threshold.rs` and `tests/fixtures/quotes.json`
/// (126 labelled cases on `article.xml` and the CC BY trial `real_rct.xml`; see
/// `tests/fixtures/README.md`), scores taken at a 0.5 floor. Highest reject the
/// guard lets through 0.9764 (a table row with a column header inserted: an
/// added word, which the guard does not name); lowest accepted 0.9819 ("the"
/// dropped twice in a 220-character sentence). The tool prints 0.9758 as the
/// lowest: a templated `article.xml` sentence that meets its neighbour at that
/// floor and scores 0.9839 at this value. No labelled quote is misjudged; one
/// true accept is refused by the guard as labelled (a clause from just past the
/// paper's "No", quoted with its full stop, #950). Quotes from ollama
/// `gemma4:31b-it-qat` and `medgemma:27b-it-q8_0` scored 1.0 when verbatim.
pub const MIN_QUOTE_SIMILARITY: f64 = 0.98;

/// The characters one token is taken to span when checking a prompt against a
/// model's window. Low on purpose, so the estimate errs towards "too big".
pub const FIT_CHARS_PER_TOKEN: u64 = 3;

/// The usual least room for a model's reply, in tokens: its `max_tokens` and
/// the room kept free when checking fit. Also the room when the window is
/// unknown or, outside [`UNCAPPED_REPLY_PROVIDERS`], the model's output limit
/// is, since a larger `max_tokens` than a model allows is refused. A model
/// whose own output limit is lower gets that instead (see `prompt::reply_tokens`).
pub const MIN_REPLY_TOKENS: u64 = 4096;

/// The most room a reply is given, in tokens, however large the window: a
/// thinking model's reasoning counts against `max_tokens` (`deepseek-flash`
/// spent 4096 on it before a PICO reply ended), and this bounds what one
/// reply may cost.
pub const MAX_REPLY_TOKENS: u64 = 32_768;

/// A reply is given at most this fraction (1/n) of the window, between
/// [`MIN_REPLY_TOKENS`] and [`MAX_REPLY_TOKENS`], so the paper keeps the rest.
pub const REPLY_WINDOW_SHARE: u64 = 4;

/// Providers whose servers take any `max_tokens` (Ollama's `num_predict`;
/// oMLX took 2,000,000 on 2026-11-22), so their reply is sized from the
/// window, up to [`MAX_REPLY_TOKENS`], though they state no output limit.
pub const UNCAPPED_REPLY_PROVIDERS: [&str; 2] = ["ollama", "omlx"];

/// The `stop_reason`s bmlib passes through for a reply cut off at its
/// `max_tokens`: Anthropic's `max_tokens`; OpenAI-compatible servers'
/// `length` (their `finish_reason`), which bmlib also gives for Ollama's
/// `done_reason` `length`.
pub const LENGTH_STOP_REASONS: [&str; 2] = ["max_tokens", "length"];

/// The temperature of an Interrogator answer: 0, so the same question gives
/// the same quotes.
pub const ANSWER_TEMPERATURE: f64 = 0.0;

/// How many passages a retrieval prompt carries.
pub const RETRIEVAL_PASSAGES: usize = 8;

/// The embedding model passages are found with: 16-bit (1.1 GB) on a
/// computer, 8-bit (0.6 GB) on a phone or tablet (DECISIONS, *Phase 4*).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub const EMBEDDING_MODEL: bmlib::embed::ModelFile = bmlib::embed::ARCTIC_EMBED_L_V2_F16;

/// The embedding model passages are found with: 8-bit (0.6 GB) on a phone
/// or tablet, 16-bit (1.1 GB) on a computer (DECISIONS, *Phase 4*).
#[cfg(any(target_os = "ios", target_os = "android"))]
pub const EMBEDDING_MODEL: bmlib::embed::ModelFile = bmlib::embed::ARCTIC_EMBED_L_V2_Q8_0;

/// Whether providers that run on the same computer as the app (Ollama, oMLX)
/// are offered: not on a phone or tablet, which cannot run them (design
/// 2027-01-01, §6; a server of the user's own needs an address setting, later).
pub const LOCAL_MODELS: bool = !cfg!(any(target_os = "ios", target_os = "android"));

/// How long a question about the network's cost waits for the system's first
/// word on it, at launch (design 2027-01-01, §6). With none by then the
/// network counts as mobile data: a large download asks or waits.
pub const NETWORK_ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a file iOS copied into the app may lie in its inbox before a
/// launch deletes it (design 2027-01-01, §5). Long enough that a file being
/// opened at launch is never taken for one left behind.
pub const LEFT_OVER_COPY_AGE: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// The folder under app storage the embedding model is kept in.
pub const EMBEDDER_SUBDIR: &str = "models";

/// The window a prompt is checked against when the model's window is unknown
/// and the user set none: room for a retrieval prompt of about 4096 estimated
/// tokens plus [`MIN_REPLY_TOKENS`], and the window a PICO run's budget is sized
/// from (about 9 000 characters of paper). The maintainer's call is retrieval
/// mode, not refusal, while the window is unknown. It is never sent as
/// `num_ctx` and never taken as the model's maximum.
pub const UNKNOWN_WINDOW_FIT_TOKENS: u64 = 8192;

/// The temperature of a PICO run: 0, as an Interrogator answer (per-model
/// parameters are #49's).
pub const PICO_TEMPERATURE: f64 = 0.0;

/// The smallest share of the window, in characters, a PICO run gives the
/// paper: bmlib's own default batch. A smaller budget only buys many
/// condensation calls that end in failure, so the run is refused instead.
pub const PICO_MIN_BUDGET_CHARS: usize = bmlib::context_processor::DEFAULT_MAX_CONTEXT_CHARS;

/// The temperature of a PRISMA 2020 run: PICO's.
pub const PRISMA_TEMPERATURE: f64 = PICO_TEMPERATURE;

/// The smallest share of the window, in characters, a PRISMA 2020 run gives
/// the paper: PICO's, for the same reason.
pub const PRISMA_MIN_BUDGET_CHARS: usize = PICO_MIN_BUDGET_CHARS;

/// The temperature of an evidence weight run: PICO's.
pub const EVIDENCE_TEMPERATURE: f64 = PICO_TEMPERATURE;

/// The smallest share of the window, in characters, an evidence weight run
/// gives the paper: PICO's, for the same reason.
pub const EVIDENCE_MIN_BUDGET_CHARS: usize = PICO_MIN_BUDGET_CHARS;

/// The temperature of a transparency run: PICO's.
pub const TRANSPARENCY_TEMPERATURE: f64 = PICO_TEMPERATURE;

/// The smallest share of the window, in characters, a transparency run gives
/// the paper: PICO's, for the same reason.
pub const TRANSPARENCY_MIN_BUDGET_CHARS: usize = PICO_MIN_BUDGET_CHARS;

/// The headings that open a paper's reference list, lower case: registry IDs
/// found there are other studies' and never listed as *found in the text*
/// (transparency design §4.3). A heading matches after trimming, lower-casing
/// and dropping a leading section number.
pub const REFERENCE_HEADINGS: [&str; 5] = [
    "references",
    "reference list",
    "bibliography",
    "literature cited",
    "works cited",
];

/// The longest note a reader may keep on one RoB 2 domain of their own
/// appraisal, in characters. A longer one is refused, never cut.
pub const APPRAISAL_NOTE_MAX_CHARS: usize = 20_000;

/// The setting holding the chosen `provider:model`.
pub const LLM_MODEL_KEY: &str = "llm_model";

/// The setting holding the user's context-window limit, in tokens.
pub const CONTEXT_TOKENS_KEY: &str = "context_tokens";

/// The OS keychain service the API keys are filed under (bmlib's
/// `KeyBundle::keyring`, item `API_KEYS_ACCOUNT`).
pub const KEYCHAIN_SERVICE: &str = "com.bmlibrarian.studyanalyzer";

/// The expertise levels a reviewer can declare, lowest first.
pub const EXPERTISE_LEVELS: [&str; 4] = ["student", "trainee", "specialist", "methodologist"];

/// The most characters a reviewer's name may have, after trimming. A longer
/// name is refused, never cut.
pub const REVIEWER_NAME_MAX_CHARS: usize = 80;

/// The settings key holding the id of the reviewer now appraising.
pub const CURRENT_REVIEWER_KEY: &str = "current_reviewer";

/// The `settings` row kept while an answer is being written (`running_work`):
/// left behind, it tells the next launch what was cut off.
pub const RUNNING_ANSWER_KEY: &str = "running_answer";

/// The `settings` row kept while a PICO extraction runs (`running_work`).
pub const RUNNING_PICO_KEY: &str = "running_pico";

/// What the reader is told when the Evidence weight tab needs a reviewer
/// chosen first.
pub const CHOOSE_REVIEWER_FIRST: &str = "Choose who is appraising first.";

/// The version of [`CONSENT_TEXT`]. A change to the text bumps it, and every
/// reviewer is then asked again before their next export.
pub const CONSENT_VERSION: u32 = 1;

/// What a reviewer agrees to before their appraisals are exported (design
/// 2026-12-04, §5).
pub const CONSENT_TEXT: &str = "Your appraisals, and the machine's runs paired with them, are \
written to a file you choose and send yourself. They are used to compare human and machine \
judgements of trial quality, and to improve the method. The file names you by a random ID, not \
your name, unless you tick below. It holds no paper text, only identifiers, your answers and \
short quotes. You can stop exporting at any time; files already sent cannot be recalled by this \
app.";

/// What an export is refused with while its reviewer has not agreed to the
/// current [`CONSENT_TEXT`].
pub const CONSENT_FIRST: &str = "Agree to the consent text before exporting.";

/// What the suggested name of an exported file starts with; the export's
/// date and time (`YYYY-MM-DDTHHMMSSZ`) and [`EXPORT_FILE_EXTENSION`]
/// follow. Never the reviewer's name.
pub const EXPORT_FILE_PREFIX: &str = "studyanalyzer-appraisals-";

/// The extension of an exported appraisal file (plain JSON).
pub const EXPORT_FILE_EXTENSION: &str = "json";

/// The title of the dialog that asks where an exported file goes.
pub const EXPORT_DIALOG_TITLE: &str = "Export my appraisals";

/// The title of the dialog that asks which appraisal files to import.
pub const IMPORT_DIALOG_TITLE: &str = "Import appraisal files";

/// The workspace manifest, which pins bmlib by git revision.
const WORKSPACE_MANIFEST: &str = include_str!("../../../Cargo.toml");

/// The git revision bmlib is pinned to, as the root `Cargo.toml` names it:
/// what an exported file gives as the producer's bmlib version, since a
/// pinned bmlib has no release number of its own. Empty if the manifest
/// stops naming one (`the_pinned_bmlib_is_named` fails first).
pub fn bmlib_rev() -> &'static str {
    WORKSPACE_MANIFEST
        .lines()
        .find(|line| line.starts_with("bmlib = "))
        .and_then(|line| line.split("rev = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default()
}

/// The ladder reasons that count as imprecision on the Overview's precision
/// axis (Overview design §4.2): `sample_size_unknown` costs nothing.
pub const PRECISION_REASONS: [&str; 3] = ["crosses_no_effect", "small_trial", "no_interval"];

/// The most levels the precision axis draws (Overview design §4.2): a larger
/// loss is drawn at the worst position and keeps its own value.
pub const PRECISION_WORST_LOSS: u8 = 2;

/// The credit a `partly_reported` judgement earns in an Overview share: a
/// PRISMA section's (Overview design §4.2) and the transparency axis's
/// (transparency design §6); `reported` earns 1 and `not_reported` 0.
pub const PARTLY_REPORTED_CREDIT: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialog offers every extension the formats name, PDF and plain text included.
    #[test]
    fn paper_file_extensions_hold_every_format() {
        let all = JATS_EXTENSIONS
            .iter()
            .chain(&HTML_EXTENSIONS)
            .chain(&MARKDOWN_EXTENSIONS)
            .chain(&[PDF_EXTENSION, PLAIN_TEXT_EXTENSION]);
        for ext in all {
            assert!(PAPER_FILE_EXTENSIONS.contains(ext), "{ext}");
        }
    }

    /// The manifest names the pinned bmlib by a git revision.
    #[test]
    fn the_pinned_bmlib_is_named() {
        let rev = bmlib_rev();
        assert!(rev.len() >= 8, "{rev:?}");
        assert!(rev.chars().all(|c| c.is_ascii_hexdigit()), "{rev:?}");
    }

    /// The product name is the one the bundle and the UI use.
    #[test]
    fn app_name_is_studyanalyzer() {
        assert_eq!(APP_NAME, "StudyAnalyzer");
    }

    /// Settings shows the switch under the label error messages quote.
    #[test]
    fn settings_shows_the_keep_mismatched_label() {
        let settings = include_str!("../../../src/components/Settings.svelte");
        assert!(settings.contains(KEEP_MISMATCHED_LABEL));
    }
}
