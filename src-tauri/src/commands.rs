//! The Tauri commands: thin wrappers that run core functions on a blocking
//! thread and map their errors to [`CommandError`].

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bmlib::fulltext::mupdf_backend::MupdfExtractor;
use bmlib::llm::{LlmClient, ModelLimits};
use serde::Serialize;
use studyanalyzer_core::config::{
    BYTES_PER_MB, CONTACT_EMAIL_KEY, EMBEDDING_MODEL, KEEP_MISMATCHED_KEY, MAX_PDF_BYTES,
    NO_FULL_TEXT_YET, PAPER_FILE_EXTENSIONS, RETRIEVAL_ATTEMPTS, RETRY_BASE_DELAY,
};
use studyanalyzer_core::conversations;
use studyanalyzer_core::embedder::EmbedderError;
use studyanalyzer_core::evidence_store::clear_too_long;
use studyanalyzer_core::handoff_store::{self, HandoffSummary};
use studyanalyzer_core::interrogate::{self, AnswerEvent, Asker};
use studyanalyzer_core::library::read_source;
use studyanalyzer_core::library_clear::{self, Listing};
use studyanalyzer_core::library_setting::{self, Changed, LibraryStatus, SettingError};
use studyanalyzer_core::limit::Limit;
use studyanalyzer_core::llm_settings::{self, LlmSettings};
use studyanalyzer_core::open::{self, OpenContext, OpenError, OpenOutcome, OpenRequest};
use studyanalyzer_core::pico::{self, PicoContext, PicoEvent};
use studyanalyzer_core::prisma::{self, PrismaContext, PrismaEvent};
use studyanalyzer_core::prisma_store;
use studyanalyzer_core::prisma_view::{self, PrismaRunView, PrismaView};
use studyanalyzer_core::prompt::{reply_tokens, running_window};
use studyanalyzer_core::retrieval::build_service;
use studyanalyzer_core::reviewers::{self, ReviewerId};
use studyanalyzer_core::running_work::{self, Interrupted, Work};
use studyanalyzer_core::store::{self, PaperId, PaperSummary, StoreError};
use studyanalyzer_core::view::{
    self, ConversationView, InterrogatorView, PaperView, PicoRunView, PicoView,
};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::DialogExt;

use crate::error::{check_contact_email, CommandError, ErrorKind};
use crate::grants::GrantedFile;
use crate::state::{lock, AppState, Claim, EndLookup, Release, StopSlot};
use crate::{LibrarySettled, SettleInbox};

/// Runs `work` on a blocking thread with the managed state; `internal` when
/// the state is missing (a failed startup). The device is kept awake from
/// now until the work ends (`phone::keep_awake`), so every command that
/// takes a while is covered here.
pub(crate) async fn blocking<R: Runtime, T, F>(
    app: AppHandle<R>,
    work: F,
) -> Result<T, CommandError>
where
    T: Send + 'static,
    F: FnOnce(&AppState) -> Result<T, CommandError> + Send + 'static,
{
    let awake = crate::phone::keep_awake(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let _awake = awake;
        match app.try_state::<AppState>() {
            Some(state) => work(&state),
            None => Err(CommandError::internal("the app did not start")),
        }
    })
    .await
    .map_err(|e| CommandError::internal(format!("background task failed: {e}")))?
}

/// The stored paper with the id the frontend sent, or `invalid_input`.
pub(crate) fn known_paper(db: &mut dyn bmlib::db::Db, id: &str) -> Result<PaperId, CommandError> {
    store::paper_by_id(db, id)?
        .ok_or_else(|| CommandError::from(OpenError::UnknownPaper(id.to_string())))
}

/// The reviewer appraising now (`reviewers::appraising` with the one chosen
/// this launch, [`AppState::confirmed_reviewer`]): their id, or
/// `invalid_input` with `CHOOSE_REVIEWER_FIRST` when no reviewer is current,
/// or when there are several and the current one was not chosen this launch.
pub(crate) fn appraising(
    s: &AppState,
    db: &mut dyn bmlib::db::Db,
) -> Result<ReviewerId, CommandError> {
    let confirmed = *lock(&s.confirmed_reviewer);
    reviewers::appraising(db, confirmed).map_err(|e| {
        log::info!("no reviewer is chosen to appraise: {e}");
        CommandError::from(e)
    })
}

/// Reads a file the user chose (or a hand-off file): refuses a folder,
/// anything else that is not a regular file, and anything over `cap` bytes, before reading and (for a file that grew
/// meanwhile) while reading, and returns the file name only (never the
/// path) with the bytes. A file that is gone is `invalid_input` (the user can
/// choose again); any other read failure (permission, disk) is `internal`.
pub(crate) fn read_chosen_file(
    path: impl AsRef<Path>,
    cap: usize,
) -> Result<(Option<String>, Vec<u8>), CommandError> {
    let path = path.as_ref();
    let io = |e: std::io::Error| {
        let message = format!("The file could not be read: {e}");
        match e.kind() {
            std::io::ErrorKind::NotFound => CommandError::invalid_input(message),
            _ => CommandError::internal(message),
        }
    };
    let meta = std::fs::metadata(path).map_err(io)?;
    if meta.is_dir() {
        return Err(CommandError::invalid_input(
            "That is a folder: choose a file in it instead.",
        ));
    }
    // A pipe or device could block the reading thread forever, and any
    // program can name one on the command line.
    if !meta.is_file() {
        return Err(CommandError::invalid_input(
            "That is not a regular file (a pipe, device or socket), so it was not read.",
        ));
    }
    // Not yet read, so the format is unknown: the message names none.
    let too_large = |size: String| {
        CommandError::new(
            ErrorKind::TooLarge,
            format!(
                "This file is {size}; the largest file StudyAnalyzer opens is {:.1} MB.",
                cap as f64 / BYTES_PER_MB
            ),
        )
    };
    if meta.len() > cap as u64 {
        return Err(too_large(format!(
            "{:.1} MB",
            meta.len() as f64 / BYTES_PER_MB
        )));
    }
    // A file that grew since `metadata` is refused here, not read whole.
    let bytes = std::fs::File::open(path)
        .and_then(|f| read_capped(f, cap))
        .map_err(io)?
        .ok_or_else(|| too_large("larger than that now (it grew while being read)".into()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    Ok((name, bytes))
}

/// Reads `reader` to its end, or `None` once it holds more than `cap` bytes
/// (it reads at most one byte past the cap).
fn read_capped(reader: impl Read, cap: usize) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() <= cap).then_some(bytes))
}

/// Reads a chosen file as an open request.
fn read_for_open(path: &Path) -> Result<OpenRequest, CommandError> {
    let (name, bytes) = read_chosen_file(path, MAX_PDF_BYTES)?;
    Ok(OpenRequest::File { name, bytes })
}

/// Runs an open-family operation with a full [`OpenContext`]. `lookup` is the
/// contact email and time limit of a lookup by identifier; commands that make
/// no network request pass `None`.
fn with_context<T>(
    state: &AppState,
    lookup: Option<(&str, &Limit)>,
    f: impl FnOnce(&mut OpenContext) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let unused;
    let (email, limit) = match lookup {
        Some(lookup) => lookup,
        None => {
            // These commands never reach `resolve` or `retrieve`; a spent limit makes a
            // stray request fail at once rather than run uncancellable.
            unused = Limit::new(Duration::ZERO);
            ("", &unused)
        }
    };
    // Held for the whole open: the library read here is the one its sources
    // settle into, so a change of the setting (which takes the same lock)
    // waits for the open, and an open waits for a change. Opens wait for each
    // other too, and a lookup holds it through its fetch and retries.
    let _op = state.library_op();
    let mut db = state.connect()?;
    let library = state.library(&mut db)?;
    let service = build_service(state.fulltext_dir(), email, limit.clone(), &library);
    let pdf = MupdfExtractor::new();
    let scratch = state.scratch_dir();
    let keep_mismatched = store::get_flag(&mut db, KEEP_MISMATCHED_KEY)?;
    let mut ctx = OpenContext {
        db: &mut db,
        source: &service,
        pdf: &pdf,
        scratch_dir: &scratch,
        attempts: RETRIEVAL_ATTEMPTS,
        base_delay: RETRY_BASE_DELAY,
        limit,
        keep_mismatched,
        library: &library,
    };
    f(&mut ctx)
}

/// The path behind `grant`, spent by this call; `invalid_input` when it is
/// unknown, already used or replaced by a later pick or drop.
fn granted_path(s: &AppState, grant: u64) -> Result<PathBuf, CommandError> {
    s.grants.take(grant).ok_or_else(|| {
        log::warn!("file grant {grant} is unknown, used or replaced");
        CommandError::invalid_input("This file is no longer available; choose or drop it again.")
    })
}

/// Shows the system file dialog (in Rust, so the webview chooses no path) and
/// grants the chosen file; `None` when the user cancels.
#[tauri::command]
pub async fn pick_file<R: Runtime>(app: AppHandle<R>) -> Result<Option<GrantedFile>, CommandError> {
    let handle = app.clone();
    blocking(app, move |s| {
        let Some(chosen) = handle
            .dialog()
            .file()
            .add_filter("Papers", &PAPER_FILE_EXTENSIONS)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = chosen.into_path().map_err(|e| {
            log::error!("the chosen file has no usable path: {e}");
            CommandError::internal(format!("The chosen file could not be located: {e}"))
        })?;
        Ok(s.grants.replace(vec![path]).pop())
    })
    .await
}

/// Reads the file behind `grant` as an open request, spending the grant
/// ([`granted_path`]). A copy iOS made of the file is deleted once it is
/// read, and also when it cannot be read: the grant is spent either way, and
/// the request holds the bytes.
fn granted_request(s: &AppState, grant: u64) -> Result<OpenRequest, CommandError> {
    let path = granted_path(s, grant)?;
    let request = read_for_open(&path);
    crate::copies::delete_copy(&path, &s.inboxes);
    request
}

/// Opens a file the user chose or dropped, by its grant.
#[tauri::command]
pub async fn open_file<R: Runtime>(
    app: AppHandle<R>,
    grant: u64,
) -> Result<OpenOutcome, CommandError> {
    blocking(app, move |s| {
        let req = granted_request(s, grant)?;
        with_context(s, None, |ctx| Ok(open::open(ctx, req)?))
    })
    .await
}

/// Opens pasted text.
#[tauri::command]
pub async fn open_paste<R: Runtime>(
    app: AppHandle<R>,
    text: String,
) -> Result<OpenOutcome, CommandError> {
    blocking(app, move |s| {
        with_context(s, None, |ctx| {
            Ok(open::open(ctx, OpenRequest::Paste { text })?)
        })
    })
    .await
}

/// Opens a PMID, DOI or PMC ID; needs the stored contact email, even when the
/// paper is already stored and would reopen offline. The lookup gives up after
/// [`RETRIEVAL_DEADLINE`](studyanalyzer_core::config::RETRIEVAL_DEADLINE)
/// and stops early on [`cancel_lookup`] (`cancelled`).
#[tauri::command]
pub async fn open_identifier<R: Runtime>(
    app: AppHandle<R>,
    input: String,
) -> Result<OpenOutcome, CommandError> {
    // Registered before the blocking task is queued, so a Cancel pressed at once is not lost.
    let limit = app.try_state::<AppState>().map(|s| s.begin_lookup());
    blocking(app, move |s| {
        let limit = limit.ok_or_else(|| CommandError::internal("the app did not start"))?;
        let end = EndLookup::new(s, limit);
        let email = store::get_setting(&mut s.connect()?, CONTACT_EMAIL_KEY)?
            .ok_or_else(CommandError::needs_email)?;
        with_context(s, Some((&email, end.limit())), |ctx| {
            Ok(open::open(ctx, OpenRequest::Identifier { input })?)
        })
    })
    .await
}

/// Cancels the running lookup by identifier, if there is one. It ends with a
/// `cancelled` error once its current request (or backoff wait) is over,
/// unless it was reopening a stored paper or already saving the result. A
/// missing app state (a failed startup) is logged and `internal`.
///
/// Returns whether a lookup was cancelled: false when none is registered (not
/// yet, as Tauri may handle this before [`open_identifier`] has begun, #61, or
/// no longer), so the frontend sends it again while that lookup is pending.
#[tauri::command]
pub fn cancel_lookup<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    let Some(s) = app.try_state::<AppState>() else {
        log::error!("cancel pressed but the app state is missing");
        return Err(CommandError::internal("the app did not start"));
    };
    let cancelled = s.cancel_lookup();
    if !cancelled {
        log::info!("cancel pressed with no lookup running");
    }
    Ok(cancelled)
}

/// The hand-offs waiting to be opened (refusals included), newest first.
#[tauri::command]
pub async fn pending_handoffs<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<HandoffSummary>, CommandError> {
    blocking(app, |s| {
        Ok(handoff_store::pending_handoffs(&mut s.connect()?)?)
    })
    .await
}

/// Whether a hand-off stays waiting after its open failed with `e`: on a
/// missing contact email (saving one re-runs the open) and on the app's own
/// faults (the row waits for *Open* or the next launch). A contradiction of a
/// stored paper (`OpenError::Mismatch`) also keeps it, decided by
/// [`open_handoff_with`] before the error becomes `invalid_input`: its message
/// points to *Keep mismatched*, after which *Open* stores it. Every other
/// failure would repeat on a retry (the document's fault, a hand-off
/// contradicting its own identifiers, a cancel), so the row goes.
fn keeps_row(e: &CommandError) -> bool {
    match e.kind {
        // No open gives `Unreadable` today; were one to, the row is not at fault.
        ErrorKind::NeedsEmail
        | ErrorKind::Storage
        | ErrorKind::Unreadable
        | ErrorKind::Internal => true,
        ErrorKind::InvalidInput
        | ErrorKind::TooLarge
        | ErrorKind::UnsupportedFormat
        | ErrorKind::Undecodable
        | ErrorKind::NeedsModel
        | ErrorKind::NeedsApiKey
        | ErrorKind::NeedsEmbedder
        | ErrorKind::NotFullText
        | ErrorKind::Llm
        | ErrorKind::Cancelled => false,
    }
}

/// Opens the stored hand-off `id` and removes it unless it failed with an
/// `OpenError::Mismatch` or [`keeps_row`] holds. With full text it converts
/// as a file; without, it is a lookup by its identifiers under `limit`, which
/// needs the contact email. A failure's message ends with the hand-off's own
/// notices (an identifier it dropped), which would otherwise be lost with the
/// row.
fn open_handoff_with(s: &AppState, id: i64, limit: &Limit) -> Result<OpenOutcome, CommandError> {
    let h = handoff_store::load_handoff(&mut s.connect()?, id)?.ok_or_else(|| {
        log::warn!("hand-off {id} is unknown or a refusal");
        CommandError::invalid_input("This hand-off is no longer waiting to be opened.")
    })?;
    let has_text = h.document.is_some();
    let notices = h.notices.clone();
    // Read off the `OpenError`, which the `CommandError` no longer tells apart.
    let mut mismatched = false;
    let run = |ctx: &mut OpenContext| {
        open::open(ctx, OpenRequest::Handoff(h)).map_err(|e| {
            mismatched = matches!(e, OpenError::Mismatch { .. });
            // Both mismatches end with the notices already (#68).
            let carried = mismatched || matches!(e, OpenError::HandoffMismatch { .. });
            let mut e = CommandError::from(e);
            if !carried {
                e.message = std::iter::once(e.message)
                    .chain(notices)
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            e
        })
    };
    let opened = if has_text {
        with_context(s, None, run)
    } else {
        store::get_setting(&mut s.connect()?, CONTACT_EMAIL_KEY)?
            .ok_or_else(CommandError::needs_email)
            .and_then(|email| with_context(s, Some((&email, limit)), run))
    };
    if mismatched || opened.as_ref().is_err_and(keeps_row) {
        log::info!("hand-off {id} stays waiting");
    } else {
        // A failure here must not hide how the open ended.
        match s
            .connect()
            .and_then(|mut db| Ok(handoff_store::delete_handoff(&mut db, id)?))
        {
            Ok(_) => log::info!("hand-off {id} removed"),
            Err(e) => log::error!("hand-off {id} could not be removed: {}", e.message),
        }
    }
    opened
}

/// Opens a waiting hand-off. It registers a lookup as [`open_identifier`]
/// does, so [`cancel_lookup`] works, and needs the contact email only when
/// the hand-off carries no full text. The hand-off is removed once the open
/// ends, except on `needs_email`, `storage`, `internal` and a contradiction
/// of a stored paper (see [`keeps_row`]).
#[tauri::command]
pub async fn open_handoff<R: Runtime>(
    app: AppHandle<R>,
    id: i64,
) -> Result<OpenOutcome, CommandError> {
    // Registered before the blocking task is queued, so a Cancel pressed at once is not lost.
    let limit = app.try_state::<AppState>().map(|s| s.begin_lookup());
    blocking(app, move |s| {
        let limit = limit.ok_or_else(|| CommandError::internal("the app did not start"))?;
        let end = EndLookup::new(s, limit);
        open_handoff_with(s, id, end.limit())
    })
    .await
}

/// Removes a waiting hand-off (the user discarded it, or its refusal was
/// shown). One already gone is not an error.
#[tauri::command]
pub async fn discard_handoff<R: Runtime>(app: AppHandle<R>, id: i64) -> Result<(), CommandError> {
    blocking(app, move |s| {
        if !handoff_store::delete_handoff(&mut s.connect()?, id)? {
            log::info!("hand-off {id} was already gone when discarded");
        }
        Ok(())
    })
    .await
}

/// Adds a file the user chose to an existing paper.
#[tauri::command]
pub async fn attach_file<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    grant: u64,
) -> Result<OpenOutcome, CommandError> {
    blocking(app, move |s| {
        let req = granted_request(s, grant)?;
        with_context(s, None, |ctx| Ok(open::attach(ctx, &paper_id, req)?))
    })
    .await
}

/// Adds pasted text to an existing paper.
#[tauri::command]
pub async fn attach_paste<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    text: String,
) -> Result<OpenOutcome, CommandError> {
    blocking(app, move |s| {
        let req = OpenRequest::Paste { text };
        with_context(s, None, |ctx| Ok(open::attach(ctx, &paper_id, req)?))
    })
    .await
}

/// Reopens a stored paper (offline).
#[tauri::command]
pub async fn reopen_paper<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<OpenOutcome, CommandError> {
    blocking(app, move |s| {
        with_context(s, None, |ctx| Ok(open::reopen(ctx, &paper_id)?))
    })
    .await
}

/// The papers opened so far, most recent first.
#[tauri::command]
pub async fn recent_papers<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<PaperSummary>, CommandError> {
    blocking(app, |s| Ok(store::recent_papers(&mut s.connect()?)?)).await
}

/// The paper's canonical text as the frontend renders it.
#[tauri::command]
pub async fn paper_view<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<PaperView, CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let id = known_paper(&mut db, &paper_id)?;
        let canonical_id = store::latest_canonical_id(&mut db, &id)?.ok_or_else(|| {
            CommandError::invalid_input("This paper has no full text to show yet.")
        })?;
        // Through the store, so a PDF kept beside a JATS text shows the Original tab.
        Ok(view::stored_paper_view(&mut db, &id, canonical_id)?)
    })
    .await
}

/// The PDF for the Original tab, as raw bytes (not a JSON array): the one the
/// paper's text was derived from, or the one kept beside its JATS (#739),
/// read from the shared library when it is kept there (digest checked; a
/// library that cannot give it is a `storage` error saying why).
#[tauri::command]
pub async fn original_pdf<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<Response, CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let id = known_paper(&mut db, &paper_id)?;
        let source = store::original_pdf_source(&mut db, &id)?.ok_or_else(|| {
            CommandError::invalid_input("This paper has no PDF to show: its text was not derived from one, and none was kept beside it.")
        })?;
        let library = s.library(&mut db)?;
        Ok(Response::new(read_source(&mut db, &library, &source)?))
    })
    .await
}

/// Records that the user confirmed the text they saw (`canonical_id`, from
/// its `PaperView`) is the whole paper. A text a re-derive stored since stays
/// unconfirmed, so its banner shows again. A `canonical_id` that is not one
/// of this paper's texts (a stale view) is `invalid_input`; the frontend then reloads the view.
#[tauri::command]
pub async fn confirm_full_text<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    canonical_id: i64,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let id = known_paper(&mut db, &paper_id)?;
        store::confirm_full_text(&mut db, &id, canonical_id).map_err(|e| match e {
            store::StoreError::NotFound(what) => {
                log::warn!("confirm of {what} refused: the view is stale");
                CommandError::invalid_input(
                    "The text shown had changed since it was loaded. Check the text now shown and confirm again.",
                )
            }
            e => e.into(),
        })
    })
    .await
}

/// The stored contact email, if any.
#[tauri::command]
pub async fn get_contact_email<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Option<String>, CommandError> {
    blocking(app, |s| {
        Ok(store::get_setting(&mut s.connect()?, CONTACT_EMAIL_KEY)?)
    })
    .await
}

/// What the Library setting shows: the folder, whether it can be used, the
/// sources by place and those still waiting.
#[tauri::command]
pub async fn library_status<R: Runtime>(app: AppHandle<R>) -> Result<LibraryStatus, CommandError> {
    blocking(app, |s| {
        let note = s.launch_note();
        Ok(library_setting::status(
            &mut s.connect()?,
            &s.library_label,
            note.as_deref(),
        )?)
    })
    .await
}

/// Says the webview now listens for `library-settled`; returns what settles
/// told before it did (usually the launch's), once, or `None`.
#[tauri::command]
pub fn library_settle_listening<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Option<LibrarySettled>, CommandError> {
    let Some(inbox) = app.try_state::<SettleInbox>() else {
        log::error!("the webview listens for settles but the app has no inbox for them");
        return Err(CommandError::internal(
            "the app has no inbox for what settles did",
        ));
    };
    Ok(inbox.listening())
}

/// Shows the folder dialog (in Rust: the webview never holds the path) and
/// makes the folder chosen the library, bringing this installation's papers
/// along when `bring` is set (design 2026-11-13, §4.7). `None` when the
/// dialog is cancelled.
#[tauri::command]
pub async fn choose_library<R: Runtime>(
    app: AppHandle<R>,
    bring: bool,
) -> Result<Option<Changed>, CommandError> {
    let handle = app.clone();
    blocking(app, move |s| {
        let Some(path) = pick_folder(&handle)? else {
            return Ok(None);
        };
        let _op = s.library_op();
        let note = s.launch_note();
        let changed = library_setting::choose(
            &mut s.connect()?,
            &s.library_label,
            note.as_deref(),
            &path,
            bring,
        );
        forget_launch_note(s, &changed);
        let changed = changed?;
        log_changed("choosing the library", &changed);
        Ok(Some(changed))
    })
    .await
}

/// Shows the folder dialog; the folder chosen, or `None` when cancelled.
#[cfg(desktop)]
fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, CommandError> {
    let Some(chosen) = app
        .dialog()
        .file()
        .set_title(studyanalyzer_core::config::LIBRARY_DIALOG_TITLE)
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    chosen.into_path().map(Some).map_err(|e| {
        log::error!("the chosen library folder has no usable path: {e}");
        CommandError::internal(format!("The chosen folder could not be located: {e}"))
    })
}

/// Always refuses with `InvalidInput`: the dialog plugin has no folder
/// picker on phones (phase 4 brings the platforms' own: a Files bookmark,
/// Android's folder grant).
#[cfg(not(desktop))]
fn pick_folder<R: Runtime>(_app: &AppHandle<R>) -> Result<Option<PathBuf>, CommandError> {
    log::warn!("a library folder cannot be chosen on this device yet");
    Err(CommandError::invalid_input(
        "A paper library folder cannot be chosen on this device yet.",
    ))
}

/// Sets no library; with `bring`, this installation's files in the old one
/// are copied back into the app first.
#[tauri::command]
pub async fn clear_library<R: Runtime>(
    app: AppHandle<R>,
    bring: bool,
) -> Result<Changed, CommandError> {
    blocking(app, move |s| {
        let _op = s.library_op();
        let note = s.launch_note();
        let changed =
            library_setting::clear(&mut s.connect()?, &s.library_label, note.as_deref(), bring);
        forget_launch_note(s, &changed);
        let changed = changed?;
        log_changed("setting no library", &changed);
        Ok(changed)
    })
    .await
}

/// Moves every source kept in the app into the library set.
#[tauri::command]
pub async fn move_into_library<R: Runtime>(app: AppHandle<R>) -> Result<Changed, CommandError> {
    blocking(app, |s| {
        let _op = s.library_op();
        let note = s.launch_note();
        let changed =
            library_setting::move_in(&mut s.connect()?, &s.library_label, note.as_deref())?;
        log_changed("moving papers into the library", &changed);
        Ok(changed)
    })
    .await
}

/// The library's papers for the manual clear (design 2026-11-13, §4.8):
/// each folder's files with their sizes and the installations using them.
#[tauri::command]
pub async fn library_papers<R: Runtime>(app: AppHandle<R>) -> Result<Listing, CommandError> {
    blocking(app, |s| {
        let _op = s.library_op();
        let note = s.launch_note();
        Ok(library_clear::list(
            &mut s.connect()?,
            &s.library_label,
            note.as_deref(),
        )?)
    })
    .await
}

/// Deletes the paper folder `folder` from the library, records and all (the
/// manual clear; the webview confirms first). Refused when a fresh scan no
/// longer lists it.
#[tauri::command]
pub async fn remove_library_paper<R: Runtime>(
    app: AppHandle<R>,
    folder: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        let _op = s.library_op();
        let note = s.launch_note();
        Ok(library_clear::remove(
            &mut s.connect()?,
            &s.library_label,
            note.as_deref(),
            &folder,
            None,
        )?)
    })
    .await
}

/// Deletes the file `name` of the paper folder `folder` from the library (the
/// manual clear; the webview confirms first). Refused when a fresh scan no
/// longer lists it.
#[tauri::command]
pub async fn remove_library_file<R: Runtime>(
    app: AppHandle<R>,
    folder: String,
    name: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        let _op = s.library_op();
        let note = s.launch_note();
        Ok(library_clear::remove(
            &mut s.connect()?,
            &s.library_label,
            note.as_deref(),
            &folder,
            Some(&name),
        )?)
    })
    .await
}

/// Forgets what the launch could not keep or reach of the library folder
/// once the setting has changed (also when it failed after the switch): the
/// note was about the folder set before; choosing makes its bookmark afresh
/// and clearing removes it.
fn forget_launch_note<T>(s: &AppState, result: &Result<T, SettingError>) {
    if matches!(result, Ok(_) | Err(SettingError::Switched { .. })) {
        *lock(&s.library_launch_note) = None;
    }
}

/// Logs what a change of the library setting did (each failure is logged
/// where it happened, too).
fn log_changed(what: &str, c: &Changed) {
    log::info!(
        "{what}: {} file(s) copied, {} moved, {} not",
        c.copied,
        c.moved,
        c.failed.len()
    );
}

/// Stores the contact email after checking its shape.
#[tauri::command]
pub async fn set_contact_email<R: Runtime>(
    app: AppHandle<R>,
    email: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        let email = check_contact_email(&email)?;
        Ok(store::set_setting(
            &mut s.connect()?,
            CONTACT_EMAIL_KEY,
            &email,
        )?)
    })
    .await
}

/// Whether a mismatching document opens as a paper of its own (a debugging setting).
#[tauri::command]
pub async fn get_keep_mismatched<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    blocking(app, |s| {
        Ok(store::get_flag(&mut s.connect()?, KEEP_MISMATCHED_KEY)?)
    })
    .await
}

/// Turns the debugging setting [`get_keep_mismatched`] reads on or off.
#[tauri::command]
pub async fn set_keep_mismatched<R: Runtime>(
    app: AppHandle<R>,
    keep: bool,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        Ok(store::set_flag(
            &mut s.connect()?,
            KEEP_MISMATCHED_KEY,
            keep,
        )?)
    })
    .await
}

/// A `NotFound` from the store as `invalid_input` with `message` (the
/// frontend sent an id that names nothing, or a stale one); other failures as they are.
pub(crate) fn not_found_is_input(e: StoreError, message: &str) -> CommandError {
    match e {
        StoreError::NotFound(what) => {
            log::warn!("{what} not found");
            CommandError::invalid_input(message)
        }
        e => e.into(),
    }
}

/// `model`'s context window and output limit as its provider states them
/// (either field `None` when the provider does not state it), asked once per launch and then remembered. A
/// failure is an error, never a guess, and is asked again next time.
fn cached_limits(
    s: &AppState,
    client: &LlmClient,
    model: &str,
) -> Result<ModelLimits, CommandError> {
    if let Some(limits) = lock(&s.limits).get(model) {
        return Ok(*limits);
    }
    // Not locked while the provider is asked: a slow one must not block others.
    let limits = client
        .model_limits(model)
        .map_err(|e| CommandError::from_window(e, model))?;
    lock(&s.limits).insert(model.to_string(), limits);
    Ok(limits)
}

/// The window a run uses (the user's setting or the model's, the smaller) and
/// the room for each reply, for `model` of `provider`.
pub(crate) fn run_room(
    s: &AppState,
    db: &mut dyn bmlib::db::Db,
    client: &LlmClient,
    provider: &str,
    model: &str,
) -> Result<(Option<u64>, u64), CommandError> {
    let limits = cached_limits(s, client, model)?;
    let window = running_window(llm_settings::context_tokens(db)?, limits.window);
    let reply = reply_tokens(provider, window, limits.max_output);
    // While developing: an unstated output limit keeps the reply at the least room.
    log::info!(
        "{model}: window {window:?} (model's {:?}), reply room {reply} tokens \
         (model's output limit {:?})",
        limits.window,
        limits.max_output
    );
    Ok((window, reply))
}

/// Runs `run` as `work`, on record while it runs (core's `running_work`), so
/// that the next launch can name it if the app is ended meanwhile. The record
/// goes when `run` returns, whatever it returns, and when it panics (a
/// defect: the app was not ended; the panic goes on to the caller). A failure
/// to remove it is logged, and the next launch then names work that did end.
fn recorded<T>(
    db: &mut dyn bmlib::db::Db,
    work: &Work,
    run: impl FnOnce(&mut dyn bmlib::db::Db) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    running_work::began(db, work)?;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut *db)));
    if let Err(e) = running_work::ended(db, work) {
        log::error!("the record of running work could not be removed: {e}");
    }
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The work that was running when the app was last ended, once: later calls
/// give nothing.
fn take_interrupted_with(s: &AppState) -> Vec<Interrupted> {
    std::mem::take(&mut *lock(&s.interrupted))
}

/// What was running when the app was last ended (an answer, a PICO
/// extraction), for the page to name at launch. Given once: the page loaded
/// again while the app runs is not told twice.
#[tauri::command]
pub async fn take_interrupted<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<Interrupted>, CommandError> {
    blocking(app, |s| Ok(take_interrupted_with(s))).await
}

/// Whether the system ended the web page since this was last asked (the page
/// was then loaded again, `page_ended` in lib.rs), told once: `None` when it
/// did not, else whether an answer is still being written, which the new
/// page cannot see.
fn take_page_reloaded_with(s: &AppState) -> Option<bool> {
    s.page_ended
        .swap(false, Ordering::SeqCst)
        .then(|| s.answer_stop.busy())
}

/// Whether the system ended the web page and loaded it again (`null` when it
/// did not), with whether an answer is still being written, for the new page
/// to say at its start. Given once.
#[tauri::command]
pub async fn take_page_reloaded<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Option<bool>, CommandError> {
    blocking(app, |s| Ok(take_page_reloaded_with(s))).await
}

/// Asks `question` of the paper `paper_id` with the chosen model, streaming
/// events to `on_event`; returns the conversation the turn went into. The
/// model and the paper's text are checked before the provider is reached, so
/// a paper without full text is refused as such even offline or keyless.
/// While the answer is written it is on record ([`recorded`]).
fn ask_with(
    s: &AppState,
    paper_id: &str,
    question: &str,
    stop: &AtomicBool,
    on_event: &Channel<AnswerEvent>,
) -> Result<ConversationView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    // Never a chat error, so no provider to name.
    let model =
        interrogate::ready_to_ask(&mut db, &paper).map_err(|e| CommandError::from_ask(e, ""))?;
    let (provider, client) = llm_settings::llm_client(&model, s.secrets.as_ref())?;
    let (window, reply_tokens) = run_room(s, &mut db, &client, &provider, &model)?;
    let mut send = |event: AnswerEvent| {
        if let Err(e) = on_event.send(event) {
            log::warn!("an answer event could not reach the window: {e}");
        }
    };
    let work = Work::Answer {
        paper_id: paper_id.to_string(),
        question: question.to_string(),
    };
    let id = recorded(&mut db, &work, |db| {
        let mut asker = Asker {
            db,
            llm: &client,
            embedder: &s.embedder,
            model,
            window,
            reply_tokens,
        };
        interrogate::ask_loading_embedder(&mut asker, &paper, question, stop, &mut send)
            .map_err(|e| CommandError::from_ask(e, &provider))
    })?;
    Ok(view::conversation_view(&mut db, id)?)
}

/// Asks a question of the paper with the model chosen in Settings. The paper
/// id is checked first, then that a model is chosen (none: `needs_model`),
/// then that the paper has full text. Indexing progress and the answer's text
/// stream to `on_event`; [`stop_answer`] stops it (a stopped answer is kept as
/// a `stopped` turn; a stop before any text stores nothing and is
/// `cancelled`). Returns the conversation with the new turn.
#[tauri::command]
pub async fn ask<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    question: String,
    on_event: Channel<AnswerEvent>,
) -> Result<ConversationView, CommandError> {
    // Registered before the blocking task is queued, so a Stop pressed at once is not lost.
    let stop = app.try_state::<AppState>().map(|s| s.answer_stop.begin());
    blocking(app, move |s| {
        let claim = stop.ok_or_else(|| CommandError::internal("the app did not start"))?;
        let release = Release::new(&s.answer_stop, claim);
        ask_with(s, &paper_id, &question, release.flag(), &on_event)
    })
    .await
}

/// Stops the running answer, if there is one; a missing app state (a failed
/// startup) is logged and `internal`.
///
/// Returns whether a run was stopped: false when none is registered (not yet,
/// as Tauri may handle this before the async command it is meant for has
/// begun, #61, or no longer), so the frontend sends it again while that
/// command is pending.
#[tauri::command]
pub fn stop_answer<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    let Some(s) = app.try_state::<AppState>() else {
        log::error!("stop pressed but the app state is missing");
        return Err(CommandError::internal("the app did not start"));
    };
    let stopped = s.answer_stop.stop();
    if !stopped {
        log::info!("stop pressed with no answer running");
    }
    Ok(stopped)
}

/// Starts a new conversation on the paper's latest text (or returns the
/// current one if it has no turns yet).
#[tauri::command]
pub async fn new_conversation<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<ConversationView, CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let paper = known_paper(&mut db, &paper_id)?;
        let canonical = store::latest_canonical(&mut db, &paper)?
            .ok_or_else(|| CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into()))?;
        let id = match conversations::current_conversation(&mut db, &paper, canonical.id)? {
            Some(id) if conversations::turns(&mut db, id)?.is_empty() => id,
            _ => conversations::create_conversation(&mut db, &paper, canonical.id)?,
        };
        Ok(view::conversation_view(&mut db, id)?)
    })
    .await
}

/// What the Interrogator tab opens with; `not_full_text` for a paper with no text.
#[tauri::command]
pub async fn interrogator<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<InterrogatorView, CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let paper = known_paper(&mut db, &paper_id)?;
        view::interrogator_view(&mut db, &paper).map_err(|e| match e {
            StoreError::NotFound(_) => {
                CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into())
            }
            e => e.into(),
        })
    })
    .await
}

/// One conversation with its turns (an earlier one, from the Interrogator's list).
#[tauri::command]
pub async fn conversation<R: Runtime>(
    app: AppHandle<R>,
    conversation_id: i64,
) -> Result<ConversationView, CommandError> {
    blocking(app, move |s| {
        view::conversation_view(&mut s.connect()?, conversation_id)
            .map_err(|e| not_found_is_input(e, "That conversation is not stored."))
    })
    .await
}

/// The paper view of one of the paper's texts, not necessarily its latest
/// (an earlier conversation's, from `ConversationView.canonical_id`).
#[tauri::command]
pub async fn paper_view_at<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    canonical_id: i64,
) -> Result<PaperView, CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        let paper = known_paper(&mut db, &paper_id)?;
        view::stored_paper_view(&mut db, &paper, canonical_id)
            .map_err(|e| not_found_is_input(e, "That text is not one of this paper's."))
    })
    .await
}

/// Where a run's events go: `channel`, each send that cannot reach the
/// window logged as a warning naming `what` (`"PICO"`, `"PRISMA"`,
/// `"transparency"`, `"evidence weight"`).
pub(crate) fn event_sink<E: tauri::ipc::IpcResponse + Send + Sync + 'static>(
    channel: &Channel<E>,
    what: &'static str,
) -> Arc<dyn Fn(E) + Send + Sync> {
    let channel = channel.clone();
    Arc::new(move |event| {
        if let Err(e) = channel.send(event) {
            log::warn!("a {what} event could not reach the window: {e}");
        }
    })
}

/// The tab's view after a `what` run (`"PICO"`, `"PRISMA"`, `"transparency"`,
/// `"evidence weight"`) was stored: a failure to read it says the run is
/// stored, or the user would pay for it again.
pub(crate) fn stored_view<T>(what: &str, view: Result<T, StoreError>) -> Result<T, CommandError> {
    view.map_err(|e| {
        CommandError::new(
            ErrorKind::Storage,
            format!("The {what} run was stored but could not be shown: {e}"),
        )
    })
}

/// Stops the `what` run (`"PICO"`, `"PRISMA"`, `"transparency"`,
/// `"evidence weight"`) held by `slot` of the app state, if there is one; a
/// missing app state (a failed startup) is logged and `internal`.
///
/// Returns whether a run was stopped: false when none is registered (not yet,
/// as Tauri may handle this before the async command it is meant for has
/// begun, #61, or no longer), so the frontend sends it again while that
/// command is pending.
pub(crate) fn stop_slot<R: Runtime>(
    app: &AppHandle<R>,
    what: &str,
    slot: fn(&AppState) -> &StopSlot,
) -> Result<bool, CommandError> {
    let Some(s) = app.try_state::<AppState>() else {
        log::error!("{what} stop pressed but the app state is missing");
        return Err(CommandError::internal("the app did not start"));
    };
    let stopped = slot(&s).stop();
    if !stopped {
        log::info!("stop pressed with no {what} run");
    }
    Ok(stopped)
}

/// What the PICO tab of paper `paper_id` opens with; `not_full_text` for a
/// paper with no text.
fn pico_with(s: &AppState, paper_id: &str) -> Result<PicoView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    view::pico_view(&mut db, &paper).map_err(|e| match e {
        StoreError::NotFound(_) => {
            CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into())
        }
        e => e.into(),
    })
}

/// What the PICO tab opens with (never runs anything); `not_full_text` for a
/// paper with no text.
#[tauri::command]
pub async fn pico<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<PicoView, CommandError> {
    blocking(app, move |s| pico_with(s, &paper_id)).await
}

/// The stored PICO run `run_id`, or `invalid_input` when there is none.
fn pico_run_with(s: &AppState, run_id: i64) -> Result<PicoRunView, CommandError> {
    view::pico_run_view(&mut s.connect()?, run_id)
        .map_err(|e| not_found_is_input(e, "That PICO run is not stored."))
}

/// One stored PICO run (an earlier one, from the PICO tab's list).
#[tauri::command]
pub async fn pico_run<R: Runtime>(
    app: AppHandle<R>,
    run_id: i64,
) -> Result<PicoRunView, CommandError> {
    blocking(app, move |s| pico_run_with(s, run_id)).await
}

/// Runs PICO on the paper `paper_id` with the chosen model and returns the
/// tab's view. The model, the paper's text and the provider's key are checked
/// before the provider is reached. A long paper's condensation reports to
/// `on_event`. While the run goes it is on record ([`recorded`]).
fn run_pico_with(
    s: &AppState,
    paper_id: &str,
    force: bool,
    stop: &AtomicBool,
    on_event: &Channel<PicoEvent>,
) -> Result<PicoView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    // Never a chat error, so no provider to name.
    let model =
        interrogate::ready_to_ask(&mut db, &paper).map_err(|e| CommandError::from_ask(e, ""))?;
    let (provider, client) = llm_settings::llm_client(&model, s.secrets.as_ref())?;
    // bmlib would report a missing key as a failed request, after the paper was read.
    if let Some(env_var) = llm_settings::missing_key(&provider, &client) {
        return Err(CommandError::needs_api_key(&provider, env_var));
    }
    let (window, reply_tokens) = run_room(s, &mut db, &client, &provider, &model)?;
    let mut chat = pico::pico_chat(&client, &model, window, stop);
    let condenser = pico::pico_condenser_model(&client, &model, window, stop);
    let work = Work::Pico {
        paper_id: paper_id.to_string(),
    };
    recorded(&mut db, &work, |db| {
        let mut ctx = PicoContext {
            db,
            chat: &mut chat,
            condenser_model: &condenser,
            model,
            window,
            reply_tokens,
            retry_delay: RETRY_BASE_DELAY,
            on_event: event_sink(on_event, "PICO"),
        };
        pico::run_pico(&mut ctx, &paper, force, stop)
            .map_err(|e| CommandError::from_pico(e, &provider))
    })?;
    stored_view("PICO", view::pico_view(&mut db, &paper))
}

/// What a second PICO run is refused with while one goes.
const PICO_RUNNING: &str = "A PICO extraction is already running.";

/// What a second PRISMA run is refused with while one goes.
const PRISMA_RUNNING: &str = "A PRISMA assessment is already running.";

/// Runs `run` with the stop flag of `claim` on `slot`, freeing the slot on
/// every path out, a panic included, or no later run could start; `None`
/// (another run held the slot) is `invalid_input` saying `busy`.
pub(crate) fn with_claim<T>(
    slot: &StopSlot,
    claim: Option<Claim>,
    busy: &str,
    run: impl FnOnce(&AtomicBool) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let claim = claim.ok_or_else(|| CommandError::invalid_input(busy))?;
    let release = Release::new(slot, claim);
    run(release.flag())
}

/// Runs PICO on the paper with the model chosen in Settings: the suitability
/// check, then the extraction (`force` skips the check). One run at a time: a
/// second is `invalid_input`. [`stop_pico`] stops it before its next model
/// call; a stopped or failed run stores nothing. A long paper's condensation
/// reports each part to `on_event`. Returns the tab's view.
#[tauri::command]
pub async fn run_pico<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    force: bool,
    on_event: Channel<PicoEvent>,
) -> Result<PicoView, CommandError> {
    // Claimed before the blocking task is queued, so a Stop pressed at once is not lost.
    let stop = app.try_state::<AppState>().map(|s| s.pico_stop.try_begin());
    blocking(app, move |s| {
        let claim = stop.ok_or_else(|| CommandError::internal("the app did not start"))?;
        with_claim(&s.pico_stop, claim, PICO_RUNNING, |flag| {
            run_pico_with(s, &paper_id, force, flag, &on_event)
        })
    })
    .await
}

/// Stops the running PICO extraction, if there is one ([`stop_slot`]).
#[tauri::command]
pub fn stop_pico<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    stop_slot(&app, "PICO", |s| &s.pico_stop)
}

/// What the PRISMA tab of paper `paper_id` opens with; `not_full_text` for a
/// paper with no text.
fn prisma_with(s: &AppState, paper_id: &str) -> Result<PrismaView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    prisma_view::prisma_view(&mut db, &paper).map_err(|e| match e {
        StoreError::NotFound(_) => {
            CommandError::new(ErrorKind::NotFullText, NO_FULL_TEXT_YET.into())
        }
        e => e.into(),
    })
}

/// What the PRISMA tab opens with (never runs anything); `not_full_text` for
/// a paper with no text.
#[tauri::command]
pub async fn prisma<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<PrismaView, CommandError> {
    blocking(app, move |s| prisma_with(s, &paper_id)).await
}

/// The stored PRISMA run `run_id`, or `invalid_input` when there is none.
fn prisma_run_with(s: &AppState, run_id: i64) -> Result<PrismaRunView, CommandError> {
    prisma_view::prisma_run_view(&mut s.connect()?, run_id)
        .map_err(|e| not_found_is_input(e, PRISMA_RUN_NOT_STORED))
}

/// One stored PRISMA run (an earlier one, from the PRISMA tab's list).
#[tauri::command]
pub async fn prisma_run<R: Runtime>(
    app: AppHandle<R>,
    run_id: i64,
) -> Result<PrismaRunView, CommandError> {
    blocking(app, move |s| prisma_run_with(s, run_id)).await
}

/// What a request for a PRISMA run that is not stored (or not this paper's)
/// is refused with.
const PRISMA_RUN_NOT_STORED: &str = "That PRISMA run is not stored.";

/// The `provider:model` a PRISMA call on `paper` uses (spec §7). A fresh run
/// (`continue_run` `None`) takes the model chosen in Settings, checked as an
/// ask is: none is `needs_model`, then a paper without full text is refused.
/// Continue takes run `continue_run`'s own model, whatever is chosen now, and
/// its own text, so neither check applies; a run that is not the paper's is
/// `invalid_input`.
fn prisma_model(
    db: &mut dyn bmlib::db::Db,
    paper: &PaperId,
    continue_run: Option<i64>,
) -> Result<String, CommandError> {
    let Some(run_id) = continue_run else {
        // Never a chat error, so no provider to name.
        return interrogate::ready_to_ask(db, paper).map_err(|e| CommandError::from_ask(e, ""));
    };
    match prisma_store::runs(db, paper)?
        .into_iter()
        .find(|r| r.id == run_id)
    {
        Some(r) => Ok(r.model),
        None => {
            log::warn!(
                "PRISMA run {run_id} is not one of paper {}'s",
                paper.as_str()
            );
            Err(CommandError::invalid_input(PRISMA_RUN_NOT_STORED))
        }
    }
}

/// Runs PRISMA 2020 on the paper `paper_id` and returns the tab's view: a new
/// run (`continue_run` `None`, `force` skipping the check) with the chosen
/// model, or the rest of run `continue_run` with its own model
/// ([`prisma_model`]). The model (and, for a new run, the paper's text) and
/// the provider's key are checked before the provider is reached. Parts and condensations report to
/// `on_event`.
fn run_prisma_with(
    s: &AppState,
    paper_id: &str,
    force: bool,
    continue_run: Option<i64>,
    stop: &AtomicBool,
    on_event: &Channel<PrismaEvent>,
) -> Result<PrismaView, CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    let model = prisma_model(&mut db, &paper, continue_run)?;
    let (provider, client) = llm_settings::llm_client(&model, s.secrets.as_ref())?;
    // bmlib would report a missing key as a failed request, after the paper was read.
    if let Some(env_var) = llm_settings::missing_key(&provider, &client) {
        return Err(CommandError::needs_api_key(&provider, env_var));
    }
    let (window, reply_tokens) = run_room(s, &mut db, &client, &provider, &model)?;
    // PICO's builders: the chat and the condenser share the run's stop.
    let mut chat = pico::pico_chat(&client, &model, window, stop);
    let condenser = pico::pico_condenser_model(&client, &model, window, stop);
    let mut ctx = PrismaContext {
        db: &mut db,
        chat: &mut chat,
        condenser_model: &condenser,
        model,
        window,
        reply_tokens,
        retry_delay: RETRY_BASE_DELAY,
        on_event: event_sink(on_event, "PRISMA"),
    };
    match continue_run {
        Some(run_id) => prisma::continue_prisma(&mut ctx, run_id, stop),
        None => prisma::run_prisma(&mut ctx, &paper, force, stop),
    }
    .map_err(|e| CommandError::from_prisma(e, &provider))?;
    stored_view("PRISMA", prisma_view::prisma_view(&mut db, &paper))
}

/// Runs PRISMA 2020 on the paper: with `continue_run` `None`, a new run with
/// the model chosen in Settings (the suitability check, then the checklist
/// part by part; `force` skips the check); with a run's id, the parts that
/// run has left, on its own model and text. One run at a time: a second is
/// `invalid_input`. [`stop_prisma`] stops it before its next model call; the
/// parts finished so far are kept, and the run is left for Continue
/// (complete, if the reply kept at the stop was its last part). Parts and
/// condensations report to `on_event`. Returns the tab's view.
#[tauri::command]
pub async fn run_prisma<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
    force: bool,
    continue_run: Option<i64>,
    on_event: Channel<PrismaEvent>,
) -> Result<PrismaView, CommandError> {
    // Claimed before the blocking task is queued, so a Stop pressed at once is not lost.
    let stop = app
        .try_state::<AppState>()
        .map(|s| s.prisma_stop.try_begin());
    blocking(app, move |s| {
        let claim = stop.ok_or_else(|| CommandError::internal("the app did not start"))?;
        with_claim(&s.prisma_stop, claim, PRISMA_RUNNING, |flag| {
            run_prisma_with(s, &paper_id, force, continue_run, flag, &on_event)
        })
    })
    .await
}

/// Stops the running PRISMA assessment, if there is one ([`stop_slot`]).
#[tauri::command]
pub fn stop_prisma<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    stop_slot(&app, "PRISMA", |s| &s.prisma_stop)
}

/// The model, the context-window limit and each provider's key status (never a key).
#[tauri::command]
pub async fn llm_settings<R: Runtime>(app: AppHandle<R>) -> Result<LlmSettings, CommandError> {
    blocking(app, |s| {
        Ok(llm_settings::llm_settings(
            &mut s.connect()?,
            s.secrets.as_ref(),
        )?)
    })
    .await
}

/// Chooses the `provider:model` that answers.
#[tauri::command]
pub async fn set_model<R: Runtime>(app: AppHandle<R>, model: String) -> Result<(), CommandError> {
    blocking(app, move |s| {
        Ok(llm_settings::set_model(&mut s.connect()?, &model)?)
    })
    .await
}

/// Limits the context window to `tokens`. The window changed, so no
/// evidence run is held as too long for it any more ([`clear_too_long`]).
#[tauri::command]
pub async fn set_context_tokens<R: Runtime>(
    app: AppHandle<R>,
    tokens: u64,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        let mut db = s.connect()?;
        llm_settings::set_context_tokens(&mut db, tokens)?;
        Ok(clear_too_long(&mut db)?)
    })
    .await
}

/// Removes the context-window limit (the model's own maximum applies), and
/// clears the evidence runs' too-long marks as [`set_context_tokens`] does.
#[tauri::command]
pub async fn clear_context_tokens<R: Runtime>(app: AppHandle<R>) -> Result<(), CommandError> {
    blocking(app, |s| {
        let mut db = s.connect()?;
        llm_settings::clear_context_tokens(&mut db)?;
        Ok(clear_too_long(&mut db)?)
    })
    .await
}

/// Saves `provider`'s API key in the keychain. The key is never logged or returned.
#[tauri::command]
pub async fn set_api_key<R: Runtime>(
    app: AppHandle<R>,
    provider: String,
    key: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        Ok(llm_settings::save_api_key(
            s.secrets.as_ref(),
            &provider,
            &key,
        )?)
    })
    .await
}

/// Removes `provider`'s API key from the keychain (absent is fine).
#[tauri::command]
pub async fn delete_api_key<R: Runtime>(
    app: AppHandle<R>,
    provider: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| {
        Ok(llm_settings::remove_api_key(s.secrets.as_ref(), &provider)?)
    })
    .await
}

/// `model`'s context window as its provider states it, `null` when it states
/// none. A model the provider lacks is `invalid_input` naming it.
#[tauri::command]
pub async fn model_window<R: Runtime>(
    app: AppHandle<R>,
    model: String,
) -> Result<Option<u64>, CommandError> {
    blocking(app, move |s| {
        let model = model.trim();
        let (_, client) = llm_settings::llm_client(model, s.secrets.as_ref())?;
        Ok(cached_limits(s, &client, model)?.window)
    })
    .await
}

/// The models `provider` offers, sorted (bmlib reads every page and filters
/// nothing), for Settings' model menu (a name can still be typed). A blank, colon-bearing
/// or unknown provider is `invalid_input`; a missing or refused key
/// `needs_api_key`; any other failure `llm`.
#[tauri::command]
pub async fn list_models<R: Runtime>(
    app: AppHandle<R>,
    provider: String,
) -> Result<Vec<String>, CommandError> {
    blocking(app, move |s| {
        let provider = provider.trim();
        // A colon would split the provider when read as a model string below.
        if provider.is_empty() || provider.contains(':') {
            return Err(CommandError::invalid_input(format!(
                "{provider:?} is not a provider's name"
            )));
        }
        let (name, client) = llm_settings::llm_client(&format!("{provider}:"), s.secrets.as_ref())?;
        let models = client
            .list_models(&name)
            .map_err(|e| CommandError::from_list_models(e, &name))?;
        if models.is_empty() {
            log::info!("{name} listed no models");
        }
        Ok(models)
    })
    .await
}

/// Whether the search model is on this device, and how large its download is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EmbedderStatus {
    /// True when it is loaded, or its file is on disk with the pinned size
    /// (the checksum is checked when it is first needed).
    pub downloaded: bool,
    /// The download's size in bytes.
    pub size_bytes: u64,
    /// Whether the device is on mobile data (a network iOS calls expensive),
    /// where the download asks once more. Always false off iOS.
    pub expensive_network: bool,
}

/// How far the search-model download has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DownloadProgress {
    /// Bytes received so far.
    pub done: u64,
    /// Bytes in all.
    pub total: u64,
}

/// Whether the search model is downloaded (it neither hashes nor loads it),
/// its size, and whether the device is on mobile data (on iOS this can wait
/// up to `NETWORK_ANSWER_WAIT` for iOS's first word).
#[tauri::command]
pub async fn embedder_status<R: Runtime>(
    app: AppHandle<R>,
) -> Result<EmbedderStatus, CommandError> {
    blocking(app, |s| {
        Ok(EmbedderStatus {
            downloaded: s.embedder.downloaded(),
            size_bytes: EMBEDDING_MODEL.size,
            expensive_network: crate::phone::network_is_expensive(),
        })
    })
    .await
}

/// What the user reads when the search-model download stops because the
/// device moved to mobile data, which they were not asked about.
const STOPPED_ON_MOBILE_DATA: &str = "This device is now on mobile data, so the download was \
    stopped. Download again to be asked about mobile data, or wait for another network.";

/// Stops a search-model download that finds itself on mobile data the user
/// has not `agreed` to (design 2027-01-01, §6): one begun on another network
/// is tried again when its connection breaks, and would else fetch the whole
/// model over mobile data unasked. True when it stops the download, by
/// setting `stop`, which ends it as a cancel ([`download_result`]).
fn held_off_mobile_data(agreed: bool, expensive: impl Fn() -> bool, stop: &AtomicBool) -> bool {
    let held = !agreed && expensive();
    if held {
        stop.store(true, Ordering::SeqCst);
    }
    held
}

/// A download's result for the page: one that [`held_off_mobile_data`]
/// stopped (`held`) says so, and is not the user's cancel, which would
/// close the offer without a word.
fn download_result(result: Result<(), EmbedderError>, held: bool) -> Result<(), CommandError> {
    match result {
        Err(EmbedderError::Cancelled) if held => {
            Err(CommandError::internal(STOPPED_ON_MOBILE_DATA))
        }
        other => Ok(other?),
    }
}

/// Downloads the search model (once; 1.1 GB, 0.6 GB on a phone or tablet)
/// into app storage and loads it, reporting progress to `on_progress`.
/// [`cancel_download`] stops it (`cancelled`, nothing kept). Without
/// `mobile_data_agreed` (the user's yes to the second question) it stops
/// itself once the device is on mobile data, and says so.
#[tauri::command]
pub async fn download_embedder<R: Runtime>(
    app: AppHandle<R>,
    on_progress: Channel<DownloadProgress>,
    mobile_data_agreed: bool,
) -> Result<(), CommandError> {
    // Registered before the blocking task is queued, so a Cancel pressed at once is not lost.
    let stop = app.try_state::<AppState>().map(|s| s.download_stop.begin());
    blocking(app, move |s| {
        let claim = stop.ok_or_else(|| CommandError::internal("the app did not start"))?;
        let release = Release::new(&s.download_stop, claim);
        let held = std::cell::Cell::new(false);
        let mut progress = |done, total| {
            let expensive = crate::phone::network_is_expensive;
            if !held.get() && held_off_mobile_data(mobile_data_agreed, expensive, release.flag()) {
                log::warn!("the device moved to mobile data: the model download is stopped");
                held.set(true);
            }
            if let Err(e) = on_progress.send(DownloadProgress { done, total }) {
                log::warn!("download progress could not reach the window: {e}");
            }
        };
        let url = s.embedder.model().url();
        let result = s.embedder.download(
            &url,
            release.flag(),
            RETRIEVAL_ATTEMPTS,
            RETRY_BASE_DELAY,
            &mut progress,
        );
        download_result(result, held.get())
    })
    .await
}

/// Cancels the running search-model download, if there is one; a missing app
/// state (a failed startup) is logged and `internal`.
///
/// Returns whether a run was stopped: false when none is registered (not yet,
/// as Tauri may handle this before the async command it is meant for has
/// begun, #61, or no longer), so the frontend sends it again while that
/// command is pending.
#[tauri::command]
pub fn cancel_download<R: Runtime>(app: AppHandle<R>) -> Result<bool, CommandError> {
    let Some(s) = app.try_state::<AppState>() else {
        log::error!("cancel pressed but the app state is missing");
        return Err(CommandError::internal("the app did not start"));
    };
    let stopped = s.download_stop.stop();
    if !stopped {
        log::info!("cancel pressed with no download running");
    }
    Ok(stopped)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use studyanalyzer_core::handoff::{HandedDocument, Handoff};
    use studyanalyzer_core::intake::SourceKind;

    /// A state over a fresh temporary directory; returns it and the directory.
    pub(crate) fn temp_state() -> (AppState, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("sa-state-{}", uuid::Uuid::new_v4()));
        (AppState::for_tests(dir.clone()), dir)
    }

    /// Makes reviewer `id` current and the one confirmed this launch, as
    /// choosing them in the app does.
    pub(crate) fn choose(s: &AppState, db: &mut dyn bmlib::db::Db, id: ReviewerId) {
        reviewers::choose_reviewer(db, id).unwrap();
        *lock(&s.confirmed_reviewer) = Some(id);
    }

    /// A reviewer id no row has, as the webview would send it, for refusals.
    pub(crate) fn not_stored() -> i64 {
        99
    }

    /// The first reviewer's id, adding Ada (a trainee) when there is none:
    /// with one reviewer, the gate (`appraising`) passes with none confirmed.
    pub(crate) fn reviewer(db: &mut dyn bmlib::db::Db) -> ReviewerId {
        match reviewers::reviewers(db).unwrap().first() {
            Some(r) => r.id,
            None => reviewers::add_reviewer(db, "Ada", "trainee").unwrap(),
        }
    }

    /// A grant nobody made is refused as the user's input, through the real
    /// commands, before any file is read.
    #[test]
    fn unknown_grant_is_refused() {
        let (s, _) = temp_state();
        let app = tauri::test::mock_builder()
            .manage(s)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let h = app.handle().clone();
        let e = tauri::async_runtime::block_on(open_file(h.clone(), 999)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(e.message.contains("no longer available"));
        let e = tauri::async_runtime::block_on(attach_file(h, "p".into(), 999)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
    }

    /// The launch note is forgotten once the setting changed (also when it
    /// failed after the switch), and kept when a change failed before it.
    #[test]
    fn launch_note_is_forgotten_once_the_setting_changed() {
        let (s, _) = temp_state();
        let note = |s: &AppState| lock(&s.library_launch_note).clone();
        let set = |s: &AppState| *lock(&s.library_launch_note) = Some("unsaved".into());
        set(&s);
        forget_launch_note(&s, &Err::<(), _>(SettingError::Refused("no".into())));
        assert_eq!(note(&s).as_deref(), Some("unsaved"));
        forget_launch_note(&s, &Ok(()));
        assert_eq!(note(&s), None);
        set(&s);
        let switched = SettingError::Switched {
            path: "/P".into(),
            changed: Changed::default(),
            error: studyanalyzer_core::store::StoreError::Corrupt("x".into()),
        };
        forget_launch_note(&s, &Err::<(), _>(switched));
        assert_eq!(note(&s), None);
    }

    /// A command counts as work that keeps the device awake for as long as
    /// it runs, and no longer, also one that fails.
    #[test]
    fn a_command_keeps_the_device_awake_while_it_runs() {
        use crate::phone::Awake;
        let (s, _dir) = temp_state();
        let (app, h) = mock_app(s);
        app.manage(Awake::default());
        let inner = h.clone();
        let during = tauri::async_runtime::block_on(blocking(h.clone(), move |_| {
            Ok(inner.state::<Awake>().working())
        }));
        assert!(during.unwrap());
        assert!(!app.state::<Awake>().working());
        let failed = tauri::async_runtime::block_on(blocking(h, |_| {
            Err::<(), _>(CommandError::internal("x"))
        }));
        assert!(failed.is_err());
        assert!(!app.state::<Awake>().working());
    }

    /// A mock app managing `s`, and its handle.
    pub(crate) fn mock_app(
        s: AppState,
    ) -> (
        tauri::App<tauri::test::MockRuntime>,
        AppHandle<tauri::test::MockRuntime>,
    ) {
        let app = tauri::test::mock_builder()
            .manage(s)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let h = app.handle().clone();
        (app, h)
    }

    /// A hand-off saved in `s`'s database; returns its row id.
    fn saved_handoff(s: &AppState, document: Option<HandedDocument>) -> i64 {
        let h = Handoff {
            sender: Some("MFC".into()),
            title: None,
            identifiers: studyanalyzer_core::identifiers::Identifiers {
                pmid: Some("123".into()),
                ..Default::default()
            },
            notices: Vec::new(),
            document,
        };
        handoff_store::save_handoff(&mut s.connect().unwrap(), &h).unwrap()
    }

    /// A hand-off that opens to an outcome is no longer pending.
    #[test]
    fn open_handoff_deletes_on_outcome() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let doc = HandedDocument {
            kind: SourceKind::Markdown,
            file_name: None,
            source: None,
            bytes: b"# A trial\n\nBody text.\n".to_vec(),
        };
        let id = saved_handoff(&s, Some(doc));
        let (_app, h) = mock_app(s);
        let outcome = tauri::async_runtime::block_on(open_handoff(h.clone(), id)).unwrap();
        assert!(matches!(outcome, OpenOutcome::Ready { .. }), "{outcome:?}");
        let left = tauri::async_runtime::block_on(pending_handoffs(h.clone())).unwrap();
        assert!(left.is_empty(), "{left:?}");
        // Gone, so a second open is the user's (stale) input.
        let e = tauri::async_runtime::block_on(open_handoff(h, id)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A lookup that needs the contact email keeps its hand-off for the retry.
    #[test]
    fn open_handoff_keeps_on_needs_email() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let id = saved_handoff(&s, None);
        let (_app, h) = mock_app(s);
        let e = tauri::async_runtime::block_on(open_handoff(h.clone(), id)).unwrap_err();
        assert_eq!(e.kind, ErrorKind::NeedsEmail);
        let left = tauri::async_runtime::block_on(pending_handoffs(h)).unwrap();
        assert_eq!(left.iter().map(|r| r.id).collect::<Vec<_>>(), [id]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A hand-off refused for its document says which identifier it dropped:
    /// the row goes, so the message is the notice's last chance.
    #[test]
    fn open_handoff_refusal_keeps_its_notices() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let h = Handoff {
            sender: Some("MFC".into()),
            title: None,
            identifiers: studyanalyzer_core::identifiers::Identifiers {
                pmid: Some("123".into()),
                ..Default::default()
            },
            notices: vec!["Invalid DOI dropped.".into()],
            document: Some(HandedDocument {
                kind: SourceKind::Pdf,
                file_name: Some("a.pdf".into()),
                source: None,
                bytes: b"not a pdf".to_vec(),
            }),
        };
        let id = handoff_store::save_handoff(&mut s.connect().unwrap(), &h).unwrap();
        let (_app, h) = mock_app(s);
        let e = tauri::async_runtime::block_on(open_handoff(h.clone(), id)).unwrap_err();
        assert!(
            e.message.ends_with(" Invalid DOI dropped."),
            "{}",
            e.message
        );
        assert!(tauri::async_runtime::block_on(pending_handoffs(h))
            .unwrap()
            .is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A full text contradicting a stored paper keeps its hand-off: the
    /// message sends the user to *Keep mismatched*, then *Open* again.
    #[test]
    fn open_handoff_keeps_on_mismatch() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let stored = studyanalyzer_core::identifiers::Identifiers {
            pmid: Some("123".into()),
            doi: Some("10.1/a".into()),
            ..Default::default()
        };
        store::create_paper(&mut s.connect().unwrap(), &stored, Some("Paper A")).unwrap();
        let h = Handoff {
            sender: Some("MFC".into()),
            title: None,
            identifiers: studyanalyzer_core::identifiers::Identifiers {
                pmid: Some("123".into()),
                doi: Some("10.1/b".into()),
                ..Default::default()
            },
            notices: Vec::new(),
            document: Some(HandedDocument {
                kind: SourceKind::Markdown,
                file_name: None,
                source: None,
                bytes: b"# A trial\n\nBody text.\n".to_vec(),
            }),
        };
        let id = handoff_store::save_handoff(&mut s.connect().unwrap(), &h).unwrap();
        let (_app, h) = mock_app(s);
        let e = tauri::async_runtime::block_on(open_handoff(h.clone(), id)).unwrap_err();
        assert!(e.message.contains("Settings"), "{}", e.message);
        let left = tauri::async_runtime::block_on(pending_handoffs(h)).unwrap();
        assert_eq!(left.iter().map(|r| r.id).collect::<Vec<_>>(), [id]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Discarding removes the hand-off; discarding it again is harmless.
    #[test]
    fn discard_removes() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let id = saved_handoff(&s, None);
        let (_app, h) = mock_app(s);
        tauri::async_runtime::block_on(discard_handoff(h.clone(), id)).unwrap();
        tauri::async_runtime::block_on(discard_handoff(h.clone(), id)).unwrap();
        assert!(tauri::async_runtime::block_on(pending_handoffs(h))
            .unwrap()
            .is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The row stays for a missing email and the app's own faults; every
    /// other kind (the document's fault, a hand-off contradicting its own
    /// identifiers, a cancel) removes it. A stored paper's `Mismatch` is
    /// decided before this, in `open_handoff_with`.
    #[test]
    fn keeps_row_only_for_email_and_our_faults() {
        let kept = |kind| {
            keeps_row(&CommandError {
                kind,
                message: String::new(),
            })
        };
        assert!(kept(ErrorKind::NeedsEmail));
        assert!(kept(ErrorKind::Storage));
        assert!(kept(ErrorKind::Internal));
        for kind in [
            ErrorKind::InvalidInput,
            ErrorKind::TooLarge,
            ErrorKind::UnsupportedFormat,
            ErrorKind::Undecodable,
            ErrorKind::Cancelled,
        ] {
            assert!(!kept(kind), "{kind:?}");
        }
        let mismatch = CommandError::from(OpenError::HandoffMismatch {
            sender: "MFC".into(),
            why: "w".into(),
            notices: vec![],
        });
        assert!(!keeps_row(&mismatch));
    }

    /// Limits learnt this launch are answered without asking the provider
    /// (the client here could reach no server).
    #[test]
    fn cached_limits_answer_from_the_cache() {
        let (s, _) = temp_state();
        let (_, client) = llm_settings::llm_client("ollama:m", s.secrets.as_ref()).unwrap();
        let known = ModelLimits {
            window: Some(4096),
            max_output: Some(1024),
        };
        lock(&s.limits).insert("ollama:m".into(), known);
        lock(&s.limits).insert("ollama:none".into(), ModelLimits::default());
        assert_eq!(cached_limits(&s, &client, "ollama:m").unwrap(), known);
        assert_eq!(
            cached_limits(&s, &client, "ollama:none").unwrap(),
            ModelLimits::default()
        );
    }

    /// The run's room is the smaller window and a reply sized from it, under
    /// the model's own output limit.
    #[test]
    fn run_room_sizes_the_reply() {
        let (s, _) = temp_state();
        let mut db = s.connect().unwrap();
        let (_, client) = llm_settings::llm_client("deepseek:m", s.secrets.as_ref()).unwrap();
        let limits = ModelLimits {
            window: Some(1_048_576),
            max_output: Some(8192),
        };
        lock(&s.limits).insert("deepseek:m".into(), limits);
        assert_eq!(
            run_room(&s, &mut db, &client, "deepseek", "deepseek:m").unwrap(),
            (Some(1_048_576), 8192)
        );
        // Ollama states no output limit: the reply is sized from the window.
        let (_, ollama) = llm_settings::llm_client("ollama:m", s.secrets.as_ref()).unwrap();
        let unstated = ModelLimits {
            window: Some(131_072),
            max_output: None,
        };
        lock(&s.limits).insert("ollama:m".into(), unstated);
        assert_eq!(
            run_room(&s, &mut db, &ollama, "ollama", "ollama:m").unwrap(),
            (Some(131_072), 32_768)
        );
        // The user's smaller window sizes the reply, not the model's.
        llm_settings::set_context_tokens(&mut db, 40_000).unwrap();
        let roomy = ModelLimits {
            window: Some(1_048_576),
            max_output: Some(393_216),
        };
        lock(&s.limits).insert("deepseek:m".into(), roomy);
        assert_eq!(
            run_room(&s, &mut db, &client, "deepseek", "deepseek:m").unwrap(),
            (Some(40_000), 10_000)
        );
    }

    /// A `NotFound` becomes `invalid_input` with the given message; other failures keep their kind.
    #[test]
    fn not_found_is_the_users_input() {
        let e = not_found_is_input(StoreError::NotFound("conversation 9".into()), "gone");
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, "gone")
        );
        let e = not_found_is_input(StoreError::Corrupt("x".into()), "gone");
        assert_eq!(e.kind, ErrorKind::Storage);
    }

    /// A held slot refuses a second run; a run that fails (or panics) frees
    /// the slot for the next, and a stop reaches the running one's flag.
    #[test]
    fn with_claim_one_run_at_a_time() {
        let slot = StopSlot::default();
        let e = with_claim(&slot, slot.try_begin(), PICO_RUNNING, |_| {
            let second = with_claim(&slot, slot.try_begin(), PICO_RUNNING, |_| Ok(()));
            let e = second.unwrap_err();
            assert_eq!(
                (e.kind, e.message.as_str()),
                (
                    ErrorKind::InvalidInput,
                    "A PICO extraction is already running."
                )
            );
            Err::<(), _>(CommandError::internal("the run failed"))
        })
        .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Internal);
        let stopped = with_claim(&slot, slot.try_begin(), PICO_RUNNING, |flag| {
            assert!(slot.stop());
            Ok(flag.load(std::sync::atomic::Ordering::SeqCst))
        });
        assert!(stopped.unwrap());
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_claim(
                &slot,
                slot.try_begin(),
                PICO_RUNNING,
                |_| -> Result<(), CommandError> { panic!("a run crashed") },
            )
        }));
        assert!(unwound.is_err());
        assert!(with_claim(&slot, slot.try_begin(), PICO_RUNNING, |_| Ok(())).is_ok());
    }

    /// A granted file that is a copy iOS made is deleted once it is read, and
    /// also when it cannot be read: its grant is spent either way. The
    /// user's own file (no inboxes, as off iOS) is left where it is.
    #[test]
    fn a_granted_copy_is_deleted_once_read() {
        let (mut s, dir) = temp_state();
        let inbox = dir.join("Inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        let (copy, large) = (inbox.join("paper.pdf"), inbox.join("large.pdf"));
        std::fs::write(&copy, b"%PDF-1.4").unwrap();
        std::fs::File::create(&large)
            .unwrap()
            .set_len(MAX_PDF_BYTES as u64 + 1)
            .unwrap();
        let grant = |s: &AppState, path: &Path| s.grants.replace(vec![path.to_path_buf()])[0].id;

        let own = grant(&s, &copy);
        assert!(granted_request(&s, own).is_ok());
        assert!(copy.exists(), "no inboxes: the user's own file");

        s.inboxes = vec![inbox.clone()];
        let id = grant(&s, &copy);
        assert!(matches!(
            granted_request(&s, id),
            Ok(OpenRequest::File { name: Some(name), bytes }) if name == "paper.pdf" && bytes == b"%PDF-1.4"
        ));
        assert!(!copy.exists());
        let id = grant(&s, &large);
        assert_eq!(
            granted_request(&s, id).unwrap_err().kind,
            ErrorKind::TooLarge
        );
        assert!(!large.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Work is on record while it runs and no longer once it ends, whether
    /// it finished, failed or was stopped: only work cut off with the app
    /// is named at the next launch.
    #[test]
    fn work_is_on_record_only_while_it_runs() {
        use studyanalyzer_core::config::RUNNING_ANSWER_KEY;
        use studyanalyzer_core::running_work::{interrupted, Work};
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), Some("T")).unwrap();
        let work = Work::Answer {
            paper_id: p.as_str().into(),
            question: "q".into(),
        };
        let ends: [fn() -> Result<(), CommandError>; 3] = [
            || Ok(()),
            || Err(CommandError::internal("the provider failed")),
            || Err(CommandError::new(ErrorKind::Cancelled, "stopped".into())),
        ];
        for end in ends {
            let result = recorded(&mut db, &work, |db| {
                assert!(store::get_setting(db, RUNNING_ANSWER_KEY)
                    .unwrap()
                    .is_some());
                end()
            });
            assert_eq!(result.is_ok(), end().is_ok(), "the run's own result");
            assert!(interrupted(&mut db).unwrap().is_empty());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A run that panics (a defect) is off the record too: the app was not
    /// ended, so the next launch must not say it was. The panic goes on to
    /// the caller.
    #[test]
    fn a_run_that_panics_is_off_the_record() {
        use studyanalyzer_core::running_work::{interrupted, Work};
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), Some("T")).unwrap();
        let work = Work::Pico {
            paper_id: p.as_str().into(),
        };
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            recorded(&mut db, &work, |_| -> Result<(), CommandError> {
                panic!("a run crashed")
            })
        }));
        assert!(unwound.is_err(), "the panic reaches the caller");
        assert!(interrupted(&mut db).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The page is told once that the system ended and reloaded it, with
    /// whether an answer is still being written.
    #[test]
    fn a_reloaded_page_is_told_once() {
        let (s, _dir) = temp_state();
        assert_eq!(take_page_reloaded_with(&s), None);
        s.page_ended.store(true, Ordering::SeqCst);
        assert_eq!(take_page_reloaded_with(&s), Some(false));
        assert_eq!(take_page_reloaded_with(&s), None);
        let _answering = s.answer_stop.begin();
        s.page_ended.store(true, Ordering::SeqCst);
        assert_eq!(take_page_reloaded_with(&s), Some(true));
    }

    /// A download stops itself on mobile data the user did not agree to, and
    /// only then; the page is told why, not that the user cancelled.
    #[test]
    fn a_download_stops_on_mobile_data_not_agreed_to() {
        let stop = AtomicBool::new(false);
        assert!(!held_off_mobile_data(false, || false, &stop));
        assert!(!held_off_mobile_data(true, || true, &stop));
        assert!(!stop.load(Ordering::SeqCst));
        assert!(held_off_mobile_data(false, || true, &stop));
        assert!(stop.load(Ordering::SeqCst));
        let stopped = download_result(Err(EmbedderError::Cancelled), true).unwrap_err();
        assert_eq!(
            (stopped.kind, stopped.message.as_str()),
            (ErrorKind::Internal, STOPPED_ON_MOBILE_DATA)
        );
        assert_eq!(
            download_result(Err(EmbedderError::Cancelled), false)
                .unwrap_err()
                .kind,
            ErrorKind::Cancelled
        );
        assert!(download_result(Ok(()), false).is_ok());
    }

    /// What was interrupted is given once: the page, loaded again while the
    /// app runs, is not told twice, nor of an answer that is running now.
    #[test]
    fn interrupted_work_is_given_once() {
        use studyanalyzer_core::running_work::{began, Interrupted, Work, WorkKind};
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        *lock(&s.interrupted) = vec![Interrupted {
            kind: WorkKind::Pico,
            paper_id: "p".into(),
            title: "T".into(),
            question: None,
        }];
        assert_eq!(take_interrupted_with(&s).len(), 1);
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), Some("T")).unwrap();
        let running = Work::Answer {
            paper_id: p.as_str().into(),
            question: "q".into(),
        };
        began(&mut db, &running).unwrap();
        assert!(take_interrupted_with(&s).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A run with no model chosen is refused before the provider is reached,
    /// and stores nothing.
    #[test]
    fn run_pico_needs_a_model() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let events = Channel::new(|_| Ok(()));
        let e = run_pico_with(&s, p.as_str(), false, &AtomicBool::new(false), &events).unwrap_err();
        let runs = studyanalyzer_core::pico_store::runs(&mut db, &p).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NeedsModel);
        assert!(runs.is_empty());
    }

    /// A paper with a full text (confirmed), and an incomplete PRISMA run on it by
    /// `model`; returns the paper and the run's id.
    fn paper_with_prisma_run(db: &mut dyn bmlib::db::Db, model: &str) -> (PaperId, i64) {
        use bmlib::fulltext::canonical::{assess_full_text, canonical_from_markdown};
        use bmlib::quality::PartPlan;
        let p = store::create_paper(db, &Default::default(), None).unwrap();
        let source = store::NewSource {
            kind: SourceKind::PlainText,
            origin: "paste".into(),
            file_name: None,
            bytes: b"# Methods\n\nWe searched.".to_vec(),
            decoded: None,
        };
        let sid = store::save_source(db, &p, source, store::SourcePlace::App).unwrap();
        let text = canonical_from_markdown("# Methods\n\nWe searched.");
        let assessment = assess_full_text(&text).unwrap();
        let cid = store::save_canonical(db, &p, sid, &text, &assessment).unwrap();
        store::confirm_full_text(db, &p, cid).unwrap();
        let plan = [PartPlan {
            item_ids: vec!["1"],
        }];
        let run =
            studyanalyzer_core::prisma_store::create_run(db, &p, cid, model, None, true, &plan)
                .unwrap();
        (p, run)
    }

    /// A fresh PRISMA run with no model chosen is refused before the
    /// provider is reached, and stores nothing.
    #[test]
    fn run_prisma_needs_a_model() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let events = Channel::new(|_| Ok(()));
        let flag = AtomicBool::new(false);
        let e = run_prisma_with(&s, p.as_str(), false, None, &flag, &events).unwrap_err();
        let runs = studyanalyzer_core::prisma_store::runs(&mut db, &p).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NeedsModel);
        assert!(runs.is_empty());
    }

    /// Continue runs on the run's own model, even with another chosen or
    /// none; a fresh run takes the chosen one; a run that is not the
    /// paper's is `invalid_input`.
    #[test]
    fn continue_uses_run_model() {
        let mut db = store::open_memory_store().unwrap();
        let (p, run) = paper_with_prisma_run(&mut db, "anthropic:run-model");
        assert_eq!(
            prisma_model(&mut db, &p, Some(run)).unwrap(),
            "anthropic:run-model"
        );
        llm_settings::set_model(&mut db, "ollama:chosen").unwrap();
        assert_eq!(
            prisma_model(&mut db, &p, Some(run)).unwrap(),
            "anthropic:run-model"
        );
        assert_eq!(prisma_model(&mut db, &p, None).unwrap(), "ollama:chosen");
        let other = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = prisma_model(&mut db, &other, Some(run)).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, "That PRISMA run is not stored.")
        );
    }

    /// Continuing a run whose model has no key is `needs_api_key` for that
    /// model's provider, though the chosen one needs none.
    #[test]
    fn continue_needs_the_run_models_key() {
        // A key in the environment would send the run to the provider.
        if std::env::var_os("ANTHROPIC_API_KEY").is_some() {
            eprintln!("skipped: ANTHROPIC_API_KEY is set");
            return;
        }
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let (p, run) = paper_with_prisma_run(&mut db, "anthropic:run-model");
        llm_settings::set_model(&mut db, "ollama:chosen").unwrap();
        let events = Channel::new(|_| Ok(()));
        let flag = AtomicBool::new(false);
        let e = run_prisma_with(&s, p.as_str(), false, Some(run), &flag, &events).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::NeedsApiKey);
        assert!(e.message.contains("ANTHROPIC_API_KEY"), "{}", e.message);
    }

    /// A stop reaches the run its own slot holds, and no other tab's; with no
    /// run it says so; a view that cannot be read after a run says the run
    /// is stored.
    #[test]
    fn stop_slot_and_stored_view() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let (_app, h) = mock_app(s);
        let state = h.state::<AppState>();
        let held = Release::new(&state.prisma_stop, state.prisma_stop.try_begin().unwrap());
        assert!(!stop_pico(h.clone()).unwrap());
        assert!(stop_prisma(h.clone()).unwrap());
        assert!(held.flag().load(std::sync::atomic::Ordering::SeqCst));
        drop(held);
        assert!(!stop_prisma(h.clone()).unwrap());
        let e = stored_view::<()>("PRISMA", Err(StoreError::Corrupt("x".into()))).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::Storage);
        assert!(e
            .message
            .starts_with("The PRISMA run was stored but could not be shown"));
    }

    /// A second PRISMA run while one holds the slot is refused in PRISMA's words.
    #[test]
    fn second_prisma_run_is_refused() {
        let slot = StopSlot::default();
        let _held = slot.try_begin();
        let e = with_claim(&slot, slot.try_begin(), PRISMA_RUNNING, |_| Ok(())).unwrap_err();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (
                ErrorKind::InvalidInput,
                "A PRISMA assessment is already running."
            )
        );
    }

    /// The PRISMA tab of a paper with no text yet is `not_full_text`, and a
    /// run that is not stored is `invalid_input`.
    #[test]
    fn prisma_without_text_or_run() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = prisma_with(&s, p.as_str()).unwrap_err();
        let missing = prisma_run_with(&s, 7).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::NotFullText, NO_FULL_TEXT_YET)
        );
        assert_eq!(
            (missing.kind, missing.message.as_str()),
            (ErrorKind::InvalidInput, "That PRISMA run is not stored.")
        );
    }

    /// The PICO tab of a paper with no text yet is `not_full_text`.
    #[test]
    fn pico_without_text_is_not_full_text() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = pico_with(&s, p.as_str()).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::NotFullText, NO_FULL_TEXT_YET)
        );
    }

    /// A PICO run that is not stored is `invalid_input`.
    #[test]
    fn pico_run_not_stored_is_input() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let e = pico_run_with(&s, 7).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::InvalidInput, "That PICO run is not stored.")
        );
    }

    /// A known paper id comes back as a `PaperId`; an unknown one is `invalid_input`.
    #[test]
    fn known_paper_checks_the_id() {
        let mut db = store::open_memory_store().unwrap();
        let p = store::create_paper(&mut db, &Default::default(), None).unwrap();
        assert_eq!(known_paper(&mut db, p.as_str()).unwrap(), p);
        let e = known_paper(&mut db, "nope").unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(e.message.contains("nope"));
    }

    /// The name is the file name only; a missing file or a folder is `invalid_input`.
    #[test]
    fn read_chosen_file_name_only_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("sa-cmd-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("paper.txt");
        std::fs::write(&f, b"hello").unwrap();
        let (name, bytes) = read_chosen_file(f.to_str().unwrap(), MAX_PDF_BYTES).unwrap();
        assert_eq!(name.as_deref(), Some("paper.txt"));
        assert_eq!(bytes, b"hello");
        assert_eq!(
            read_chosen_file(dir.join("nope").to_str().unwrap(), MAX_PDF_BYTES)
                .unwrap_err()
                .kind,
            ErrorKind::InvalidInput
        );
        let folder = read_chosen_file(dir.to_str().unwrap(), MAX_PDF_BYTES).unwrap_err();
        assert_eq!(folder.kind, ErrorKind::InvalidInput);
        assert!(folder.message.contains("folder"), "{}", folder.message);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A named pipe is refused before it is opened (reading one would block);
    /// skipped where `mkfifo` is missing.
    #[cfg(unix)]
    #[test]
    fn read_chosen_file_refuses_a_pipe() {
        let dir = std::env::temp_dir().join(format!("sa-cmd-fifo-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("x.studyanalyzer");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        if !made.is_ok_and(|s| s.success()) {
            std::fs::remove_dir_all(&dir).unwrap();
            return eprintln!("mkfifo is missing; skipped");
        }
        let e = read_chosen_file(&fifo, MAX_PDF_BYTES).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(e.message.contains("not a regular file"), "{}", e.message);
    }

    /// `read_capped` keeps a reader up to the cap and refuses one past it.
    #[test]
    fn read_capped_stops_one_past_the_cap() {
        assert_eq!(read_capped(&b"abc"[..], 3).unwrap(), Some(b"abc".to_vec()));
        assert_eq!(read_capped(&b"abcd"[..], 3).unwrap(), None);
    }

    /// A file the app may not read is the app's fault (`internal`), not the user's.
    #[cfg(unix)]
    #[test]
    fn read_chosen_file_unreadable_is_internal() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sa-cmd-perm-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("locked.txt");
        std::fs::write(&f, b"hello").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
        let e = read_chosen_file(f.to_str().unwrap(), MAX_PDF_BYTES).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(e.kind, ErrorKind::Internal, "{}", e.message);
    }

    /// A sparse file over the cap is `too_large` without being read.
    #[test]
    fn read_chosen_file_refuses_oversize() {
        let dir = std::env::temp_dir().join(format!("sa-cmd-big-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("big.pdf");
        std::fs::File::create(&f)
            .unwrap()
            .set_len(MAX_PDF_BYTES as u64 + 1)
            .unwrap();
        let e = read_chosen_file(f.to_str().unwrap(), MAX_PDF_BYTES).unwrap_err();
        assert_eq!(e.kind, ErrorKind::TooLarge);
        assert!(!e.message.contains("PDF"), "{}", e.message);
        assert!(e.message.contains("100.0 MB"), "{}", e.message);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
