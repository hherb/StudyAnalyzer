//! The Retraction Watch database and a paper's retraction check (design
//! 2026-12-08, §5): the index held in memory this launch, refreshed off the
//! main thread at launch and when the Overview asks for it, the webview told
//! by [`RETRACTION_WATCH_EVENT`]; and the commands the Overview tab calls.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bmlib::http::UreqClient;
use bmlib::publications::fetchers::registry::HttpClient;
use serde::Serialize;
use studyanalyzer_core::config::{
    CONTACT_EMAIL_KEY, RETRACTION_WATCH_MAX_AGE_DAYS, RETRACTION_WATCH_RETRY_HOURS,
    RETRIEVAL_ATTEMPTS, RETRIEVAL_DEADLINE, RETRY_BASE_DELAY,
};
use studyanalyzer_core::library::{installation, Configured};
use studyanalyzer_core::limit::Limit;
use studyanalyzer_core::retraction::{check_paper, IndexState, LoadedExport};
use studyanalyzer_core::retraction_watch::{days_between, export_client, places, refresh};
use studyanalyzer_core::retrieval::build_service;
use studyanalyzer_core::store::get_setting;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{blocking, known_paper};
use crate::error::{CommandError, ErrorKind};
use crate::state::{lock, AppState};

/// Emitted, with no payload, whenever the index or the status changes: the
/// Overview and the status line read them again.
pub const RETRACTION_WATCH_EVENT: &str = "retraction-watch";

/// Why there is no index while a first download is held back on mobile data.
const WAITING_FOR_NETWORK: &str = "waiting for a network other than mobile data";

/// Seconds in an hour, to give a wait in hours as a [`Duration`].
const SECONDS_PER_HOUR: f64 = 3600.0;

/// How long a stale or unusable index waits before it is refreshed again
/// ([`RETRACTION_WATCH_RETRY_HOURS`]).
fn retry_wait() -> Duration {
    Duration::from_secs_f64(RETRACTION_WATCH_RETRY_HOURS * SECONDS_PER_HOUR)
}

/// What the last refresh could not do, for the status line.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RetractionWatchStatus {
    /// Why the download failed or was refused, or the earlier failure it
    /// waits on; or why the refresh itself stopped (a database failure, a
    /// defect).
    pub error: Option<String>,
    /// Lesser things: a copy skipped, a removal that failed, notice kinds
    /// not known.
    pub problems: Vec<String>,
}

/// The Retraction Watch index this launch, and its refresh.
pub struct RetractionSlot {
    /// The index as built (or why there is none).
    pub index: Mutex<IndexState>,
    /// Set while a refresh runs: one at a time.
    pub running: AtomicBool,
    /// When a stale or unusable index may next be refreshed, so it is not
    /// on every Overview open: `retry_wait` after the last refresh
    /// started, or sooner when a failure stored before held the download
    /// back (the end of that failure's own wait, #189).
    pub retry_at: Mutex<Option<Instant>>,
    /// What the last refresh could not do.
    pub status: Mutex<RetractionWatchStatus>,
    /// Whether the last refresh kept a stale copy for want of a contact
    /// email, so one is downloaded as soon as an email is set.
    pub waits_on_email: AtomicBool,
    /// Whether the last refresh held a download back because the device was
    /// on mobile data, so the next Overview opened off mobile data makes it
    /// (nothing watches the network).
    pub waits_on_network: AtomicBool,
}

impl Default for RetractionSlot {
    /// Nothing built yet: the launch's refresh builds it.
    fn default() -> Self {
        RetractionSlot {
            index: Mutex::new(IndexState::Waiting),
            running: AtomicBool::new(false),
            retry_at: Mutex::new(None),
            status: Mutex::new(RetractionWatchStatus::default()),
            waits_on_email: AtomicBool::new(false),
            waits_on_network: AtomicBool::new(false),
        }
    }
}

/// Whether the Overview should start a refresh (none runs): while nothing is
/// built; with no email before, once `email_set`; and when the index is
/// unusable, or its copy older than [`RETRACTION_WATCH_MAX_AGE_DAYS`] on
/// `today`, once the slot's `retry_at` has come (a stored failure keeps
/// the download itself back for [`RETRACTION_WATCH_RETRY_HOURS`] too), or
/// at once for a stale copy kept for want of an email, once `email_set`.
/// A refresh held back on mobile data waits for the network alone: not
/// wanted while the network is `expensive`, wanted the moment it is not.
pub fn wants_refresh(slot: &RetractionSlot, email_set: bool, expensive: bool, today: &str) -> bool {
    if slot.running.load(Ordering::SeqCst) {
        return false;
    }
    if slot.waits_on_network.load(Ordering::SeqCst) {
        return !expensive;
    }
    let waited = lock(&slot.retry_at).is_none_or(|at| Instant::now() >= at);
    match &*lock(&slot.index) {
        IndexState::Waiting => true,
        IndexState::NoEmail => email_set,
        IndexState::Unusable(_) => waited,
        IndexState::Ready(l) => {
            (waited || (email_set && slot.waits_on_email.load(Ordering::SeqCst)))
                && days_between(&l.copy.downloaded_on, today)
                    .is_none_or(|days| days > RETRACTION_WATCH_MAX_AGE_DAYS)
        }
    }
}

/// Frees the slot when a refresh ends, however it ends.
struct Running<'a>(&'a AtomicBool);

impl Drop for Running<'_> {
    /// Marks the slot free.
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Refreshes the index off the main thread, unless a refresh runs
/// ([`refresh_with`]), telling the webview by [`RETRACTION_WATCH_EVENT`]. The
/// device is kept awake meanwhile: a download cut off by the screen locking
/// would count as a failed refresh, and the next one waits a day.
pub fn refresh_retraction_watch<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let awake = crate::phone::keep_awake(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let _awake = awake;
        let Some(state) = app.try_state::<AppState>() else {
            log::error!("no app state; the Retraction Watch database is not refreshed");
            return;
        };
        let tell = || {
            if let Err(e) = app.emit(RETRACTION_WATCH_EVENT, ()) {
                log::error!("the webview was not told of the Retraction Watch database: {e}");
            }
        };
        let hold = crate::phone::network_is_expensive();
        refresh_with(&state, &export_client(), hold, &tell);
    });
}

/// One refresh of `s`'s index over `http` (core's `refresh`; `hold`: the
/// device is on mobile data, so nothing is downloaded), unless one runs: a
/// copy loaded is put in the slot at once, and at the end the slot
/// holds the copy loaded for this launch or why there is none, and the
/// status what could not be done. A database failure keeps an index already
/// built. `changed` is called after each change. A database failure is
/// logged and is the status's error; so is a panic in the refresh (a
/// defect), which would otherwise leave the index waiting and be met again
/// at every Overview open (#189). After either, the next refresh waits for
/// the slot's `retry_at` even if this one was started for a new email:
/// `changed` reloads the Overview, which would else start it over at once.
pub fn refresh_with(s: &AppState, http: &dyn HttpClient, hold: bool, changed: &dyn Fn()) {
    if s.retraction.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let _running = Running(&s.retraction.running);
    *lock(&s.retraction.retry_at) = Some(Instant::now() + retry_wait());
    let mut on_loaded = |l: Arc<LoadedExport>| {
        *lock(&s.retraction.index) = IndexState::Ready(l);
        changed();
    };
    let work = AssertUnwindSafe(|| -> Result<_, CommandError> {
        let mut db = s.connect()?;
        let configured = s.library(&mut db)?;
        let who = match &configured {
            Configured::Ready(at) => at.who.clone(),
            Configured::None | Configured::Unreachable(_) => {
                installation(&mut db, &s.library_label)?
            }
        };
        let email = get_setting(&mut db, CONTACT_EMAIL_KEY)?;
        let places = places(&configured, &s.data_dir, who);
        Ok(refresh(
            &mut db,
            &places,
            http,
            email.as_deref(),
            hold,
            RETRIEVAL_ATTEMPTS,
            RETRY_BASE_DELAY,
            &mut on_loaded,
        )?)
    });
    let result = catch_unwind(work).unwrap_or_else(|panic| {
        Err(CommandError::internal(format!(
            "the refresh stopped on a defect: {}",
            panic_message(panic.as_ref())
        )))
    });
    let status = match result {
        Ok(r) => {
            // A failure stored before held the download back: its wait ends sooner than one from now.
            if let Some(left) = r.retry_in {
                *lock(&s.retraction.retry_at) = Some(Instant::now() + left);
            }
            s.retraction
                .waits_on_email
                .store(r.no_email, Ordering::SeqCst);
            s.retraction
                .waits_on_network
                .store(r.held, Ordering::SeqCst);
            *lock(&s.retraction.index) = match (r.loaded, r.no_email, &r.error) {
                (Some(l), _, _) => IndexState::Ready(l),
                (None, true, _) => IndexState::NoEmail,
                (None, false, _) if r.held => IndexState::Unusable(WAITING_FOR_NETWORK.into()),
                (None, false, Some(why)) => IndexState::Unusable(why.clone()),
                (None, false, None) => IndexState::Unusable("no copy could be used".into()),
            };
            RetractionWatchStatus {
                error: r.error,
                problems: r.problems,
            }
        }
        Err(e) => {
            log::error!(
                "the Retraction Watch database could not be refreshed: {}",
                e.message
            );
            // From here the wait decides the next try, whatever the index held: a refresh
            // started for a new email would else be started over by its own event.
            s.retraction.waits_on_email.store(false, Ordering::SeqCst);
            s.retraction.waits_on_network.store(false, Ordering::SeqCst);
            let mut index = lock(&s.retraction.index);
            if matches!(*index, IndexState::Waiting | IndexState::NoEmail) {
                *index = IndexState::Unusable(e.message.clone());
            }
            RetractionWatchStatus {
                error: Some(e.message),
                problems: vec![],
            }
        }
    };
    *lock(&s.retraction.status) = status;
    changed();
}

/// A panic's message when it is text (`panic!`'s `&str` or `String`), else
/// `no message`.
fn panic_message(panic: &(dyn std::any::Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no message")
}

/// [`check_retraction`]'s work: `invalid_input` for an unknown paper or with
/// no contact email set; `internal`, after the rest is stored, when the
/// record sources did not answer for the publication types.
fn check_with(s: &AppState, paper_id: &str) -> Result<(), CommandError> {
    let mut db = s.connect()?;
    let paper = known_paper(&mut db, paper_id)?;
    let Some(email) = get_setting(&mut db, CONTACT_EMAIL_KEY)?.filter(|e| !e.trim().is_empty())
    else {
        return Err(CommandError::new(
            ErrorKind::InvalidInput,
            "Set a contact email in Settings to check retractions.".into(),
        ));
    };
    let configured = s.library(&mut db)?;
    let source = build_service(
        s.fulltext_dir(),
        &email,
        Limit::new(RETRIEVAL_DEADLINE),
        &configured,
    );
    match check_paper(
        &mut db,
        &paper,
        &source,
        &UreqClient::new(),
        &email,
        RETRIEVAL_ATTEMPTS,
        RETRY_BASE_DELAY,
    )? {
        Some(why) => Err(CommandError::new(ErrorKind::Internal, why)),
        None => Ok(()),
    }
}

/// Asks Crossref and the record sources what is due about the paper's
/// retraction status, and stores the answers (core's `check_paper`); a
/// Crossref failure is stored as one, a record lookup's is returned.
#[tauri::command]
pub async fn check_retraction<R: Runtime>(
    app: AppHandle<R>,
    paper_id: String,
) -> Result<(), CommandError> {
    blocking(app, move |s| check_with(s, &paper_id)).await
}

/// What the last refresh of the Retraction Watch database could not do.
#[tauri::command]
pub async fn retraction_watch_status<R: Runtime>(
    app: AppHandle<R>,
) -> Result<RetractionWatchStatus, CommandError> {
    blocking(app, |s| Ok(lock(&s.retraction.status).clone())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::temp_state;
    use bmlib::library::ExportCopy;
    use bmlib::publications::fetchers::registry::{FetchError, HttpResponse, HttpStream};
    use bmlib::publications::retraction_status::RetractionIndex;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use studyanalyzer_core::retraction::LoadedExport;

    /// An index built from a one-notice export downloaded on `day`.
    fn ready(day: &str) -> IndexState {
        let csv = "Record ID,Title,RetractionDate,RetractionDOI,OriginalPaperDOI,OriginalPaperPubMedID,RetractionNature\n1,T,1/1/2020 0:00,10.9/n,10.9/p,1000,Retraction\n";
        IndexState::Ready(Arc::new(LoadedExport {
            index: RetractionIndex::build(csv.as_bytes(), day).unwrap().index,
            copy: ExportCopy {
                name: format!("export-{day}-000000000000.csv"),
                downloaded_on: day.into(),
                digest_prefix: "000000000000".into(),
                size: 1,
                not_downloaded: false,
            },
            sha256: "0".repeat(64),
            from_library: false,
        }))
    }

    /// A slot holding `index`, idle, whose next try may go `retry_in` from
    /// now (or was never held back).
    fn slot(index: IndexState, retry_in: Option<Duration>) -> RetractionSlot {
        let s = RetractionSlot::default();
        *lock(&s.index) = index;
        *lock(&s.retry_at) = retry_in.map(|d| Instant::now() + d);
        s
    }

    /// A wait still on.
    const HOUR: Duration = Duration::from_secs(60 * 60);
    /// A wait that has ended.
    const DUE: Duration = Duration::ZERO;
    /// The slack a test allows a time measured around a refresh.
    const MINUTE: Duration = Duration::from_secs(60);

    /// A refresh is wanted while nothing is built, when an email was set
    /// since, and once the wait has ended when unusable or stale; never
    /// while one runs, nor for a fresh copy.
    #[test]
    fn wants_refresh_follows_the_slot() {
        let today = "2026-12-08";
        assert!(wants_refresh(
            &slot(IndexState::Waiting, None),
            true,
            false,
            today
        ));
        let running = slot(IndexState::Waiting, None);
        running.running.store(true, Ordering::SeqCst);
        assert!(!wants_refresh(&running, true, false, today));
        assert!(!wants_refresh(
            &slot(IndexState::NoEmail, None),
            false,
            false,
            today
        ));
        assert!(wants_refresh(
            &slot(IndexState::NoEmail, Some(HOUR)),
            true,
            false,
            today
        ));
        let unusable = || IndexState::Unusable("x".into());
        assert!(!wants_refresh(
            &slot(unusable(), Some(HOUR)),
            true,
            false,
            today
        ));
        assert!(wants_refresh(
            &slot(unusable(), Some(DUE)),
            true,
            false,
            today
        ));
        assert!(!wants_refresh(
            &slot(ready("2026-12-01"), None),
            true,
            false,
            today
        ));
        assert!(!wants_refresh(
            &slot(ready("2026-10-01"), Some(HOUR)),
            true,
            false,
            today
        ));
        assert!(wants_refresh(
            &slot(ready("2026-10-01"), Some(DUE)),
            true,
            false,
            today
        ));
        assert!(wants_refresh(
            &slot(ready("2026-10-01"), None),
            true,
            false,
            today
        ));
        let kept = slot(ready("2026-10-01"), Some(HOUR));
        kept.waits_on_email.store(true, Ordering::SeqCst);
        assert!(!wants_refresh(&kept, false, false, today));
        assert!(wants_refresh(&kept, true, false, today), "an email was set");
    }

    /// A refresh held back on mobile data is not wanted while the device
    /// is on it, and is wanted the moment it is not, whatever the wait says:
    /// else the Overview would start it over at each of its own events, or
    /// leave it for a day once the network is free.
    #[test]
    fn a_held_refresh_waits_for_the_network_alone() {
        let today = "2026-12-08";
        let held = |index, retry_in| {
            let s = slot(index, retry_in);
            s.waits_on_network.store(true, Ordering::SeqCst);
            s
        };
        let waiting = || IndexState::Unusable(WAITING_FOR_NETWORK.into());
        for retry_in in [Some(HOUR), Some(DUE), None] {
            assert!(!wants_refresh(
                &held(waiting(), retry_in),
                true,
                true,
                today
            ));
            assert!(wants_refresh(
                &held(waiting(), retry_in),
                true,
                false,
                today
            ));
            assert!(!wants_refresh(
                &held(ready("2026-10-01"), retry_in),
                true,
                true,
                today
            ));
            assert!(wants_refresh(
                &held(ready("2026-10-01"), retry_in),
                true,
                false,
                today
            ));
        }
        let running = held(waiting(), None);
        running.running.store(true, Ordering::SeqCst);
        assert!(!wants_refresh(&running, true, false, today));
        // One not held follows the wait as ever, on mobile data too: its
        // refresh is then the one that is held.
        assert!(wants_refresh(
            &slot(IndexState::Waiting, None),
            true,
            true,
            today
        ));
    }

    /// A client that must never be asked.
    struct Never;

    impl HttpClient for Never {
        fn get(&self, url: &str) -> Result<HttpResponse, FetchError> {
            panic!("no request was expected, got GET {url}");
        }
    }

    /// With no contact email and no copy, a refresh asks nothing and leaves
    /// the index waiting for an email, with nothing for the status line; it
    /// tells the webview, and frees the slot.
    #[test]
    fn a_refresh_without_email_waits_for_one() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let told = std::sync::atomic::AtomicUsize::new(0);
        refresh_with(&s, &Never, false, &|| {
            told.fetch_add(1, Ordering::SeqCst);
        });
        assert!(matches!(*lock(&s.retraction.index), IndexState::NoEmail));
        assert_eq!(
            *lock(&s.retraction.status),
            RetractionWatchStatus::default()
        );
        assert!(told.load(Ordering::SeqCst) >= 1);
        assert!(lock(&s.retraction.retry_at).is_some());
        assert!(!s.retraction.running.load(Ordering::SeqCst));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// On mobile data, with an email and no copy, a refresh asks nothing
    /// and leaves the index waiting for another network: no error for the
    /// status line, and the slot held. The next refresh off mobile data
    /// clears that.
    #[test]
    fn a_refresh_on_mobile_data_waits_for_another_network() {
        let (s, dir) = state_with_email();
        refresh_with(&s, &Never, true, &|| {});
        assert!(matches!(
            &*lock(&s.retraction.index),
            IndexState::Unusable(why) if why == WAITING_FOR_NETWORK
        ));
        assert_eq!(
            *lock(&s.retraction.status),
            RetractionWatchStatus::default()
        );
        assert!(s.retraction.waits_on_network.load(Ordering::SeqCst));
        assert!(!wants_refresh(&s.retraction, true, true, "2026-12-10"));
        assert!(wants_refresh(&s.retraction, true, false, "2026-12-10"));
        let mut db = s.connect().unwrap();
        studyanalyzer_core::retraction_store::set_failure(&mut db, "x").unwrap();
        refresh_with(&s, &Never, false, &|| {});
        assert!(!s.retraction.waits_on_network.load(Ordering::SeqCst));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A state with a contact email set, and its data folder.
    fn state_with_email() -> (AppState, std::path::PathBuf) {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        studyanalyzer_core::store::set_setting(&mut db, CONTACT_EMAIL_KEY, "a@b.org").unwrap();
        (s, dir)
    }

    /// A download held back by a failure stored 23 hours ago may go again
    /// when that failure's own wait ends, an hour on, not a day from this
    /// refresh (#189).
    #[test]
    fn a_stored_failure_keeps_its_own_wait() {
        let (s, dir) = state_with_email();
        let mut db = s.connect().unwrap();
        studyanalyzer_core::retraction_store::set_failure(&mut db, "x").unwrap();
        bmlib::db::execute(
            &mut db,
            "UPDATE settings SET value = json_object('at', datetime('now', '-23 hours'), 'reason', 'x')
             WHERE key = ?",
            &[bmlib::db::Value::from(
                studyanalyzer_core::config::RETRACTION_WATCH_FAILED_KEY,
            )],
        )
        .unwrap();
        let before = Instant::now();
        refresh_with(&s, &Never, false, &|| {});
        assert!(matches!(&*lock(&s.retraction.index), IndexState::Unusable(why) if why == "x"));
        let at = lock(&s.retraction.retry_at).expect("a next try is set");
        assert!(at <= Instant::now() + HOUR, "an hour is left, not a day");
        assert!(
            at > before + HOUR - MINUTE,
            "and not less: it is not due yet"
        );
        assert!(!wants_refresh(&s.retraction, true, false, "2026-12-10"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A client whose download panics, as a defect in the refresh would.
    struct Panics;

    impl HttpClient for Panics {
        fn get(&self, url: &str) -> Result<HttpResponse, FetchError> {
            panic!("a plain GET of {url}");
        }

        fn get_with_headers_stream(
            &self,
            _url: &str,
            _headers: &std::collections::BTreeMap<String, String>,
        ) -> Result<HttpStream, FetchError> {
            panic!("a defect in the download");
        }
    }

    /// A refresh that panics leaves the index unusable and the status
    /// naming it, tells the webview and frees the slot; the next try waits
    /// as after any failure (#189).
    #[test]
    fn a_panicking_refresh_is_reported() {
        let (s, dir) = state_with_email();
        let told = std::sync::atomic::AtomicUsize::new(0);
        let before = Instant::now();
        refresh_with(&s, &Panics, false, &|| {
            told.fetch_add(1, Ordering::SeqCst);
        });
        assert!(matches!(
            *lock(&s.retraction.index),
            IndexState::Unusable(_)
        ));
        let error = lock(&s.retraction.status).error.clone().unwrap();
        assert!(
            error.contains("a defect in the download"),
            "the panic's own message is kept: {error}"
        );
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert!(!s.retraction.running.load(Ordering::SeqCst));
        assert!(!wants_refresh(&s.retraction, true, false, "2026-12-10"));
        let at = lock(&s.retraction.retry_at).expect("a next try is set");
        assert!(
            at > before + retry_wait() - MINUTE && at <= Instant::now() + retry_wait(),
            "the whole wait, from when the refresh started"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A refresh started because an email was set since (no copy yet, or a
    /// stale one kept for want of it) and that fails is not wanted again
    /// at once, or its own event would start it over for as long as the
    /// Overview is open; a copy already built is kept.
    #[test]
    fn a_failed_refresh_for_a_new_email_is_not_started_over() {
        for index in [IndexState::NoEmail, ready("2026-10-01")] {
            let built = matches!(index, IndexState::Ready(_));
            let (s, dir) = state_with_email();
            *lock(&s.retraction.index) = index;
            s.retraction.waits_on_email.store(true, Ordering::SeqCst);
            assert!(wants_refresh(&s.retraction, true, false, "2026-12-10"));
            refresh_with(&s, &Panics, false, &|| {});
            assert!(!wants_refresh(&s.retraction, true, false, "2026-12-10"));
            assert_eq!(
                matches!(*lock(&s.retraction.index), IndexState::Ready(_)),
                built
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// A refresh held back on mobile data that fails once the network is
    /// another is not wanted again at once either.
    #[test]
    fn a_failed_refresh_for_a_free_network_is_not_started_over() {
        let (s, dir) = state_with_email();
        s.retraction.waits_on_network.store(true, Ordering::SeqCst);
        assert!(wants_refresh(&s.retraction, true, false, "2026-12-10"));
        refresh_with(&s, &Panics, false, &|| {});
        assert!(!wants_refresh(&s.retraction, true, false, "2026-12-10"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A panic's message is kept whether it was formatted or a literal;
    /// one that carries no words says so.
    #[test]
    fn a_panics_message_is_kept_in_either_form() {
        let message = |f: fn()| {
            let panic = catch_unwind(f).unwrap_err();
            panic_message(panic.as_ref()).to_string()
        };
        assert_eq!(message(|| panic!("n = {}", 1)), "n = 1");
        assert_eq!(message(|| panic!("plain")), "plain");
        assert_eq!(message(|| std::panic::panic_any(7)), "no message");
    }

    /// With no contact email, a stale copy on disk is still used, and the
    /// slot remembers it waits on an email.
    #[test]
    fn a_stale_copy_without_email_is_used() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let csv = "Record ID,Title,RetractionDate,RetractionDOI,OriginalPaperDOI,OriginalPaperPubMedID,RetractionNature\n1,T,1/1/2020 0:00,10.9/n,10.9/p,1000,Retraction\n";
        bmlib::library::ExportStore::at(&dir.join(bmlib::library::RETRACTION_WATCH_DIR))
            .save(csv.as_bytes(), "2000-01-01")
            .unwrap();
        refresh_with(&s, &Never, false, &|| {});
        assert!(matches!(*lock(&s.retraction.index), IndexState::Ready(_)));
        assert!(s.retraction.waits_on_email.load(Ordering::SeqCst));
        assert!(!lock(&s.retraction.status).problems.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// While a refresh runs, another does nothing at all.
    #[test]
    fn a_running_refresh_is_not_doubled() {
        let (s, _dir) = temp_state();
        s.retraction.running.store(true, Ordering::SeqCst);
        refresh_with(&s, &Never, false, &|| panic!("nothing changed"));
        assert!(lock(&s.retraction.retry_at).is_none());
        assert!(matches!(*lock(&s.retraction.index), IndexState::Waiting));
        assert!(s.retraction.running.load(Ordering::SeqCst));
    }

    /// A refresh the database fails keeps the index already built, and the
    /// status names the failure.
    #[test]
    fn a_failed_refresh_keeps_a_built_index() {
        let (s, dir) = temp_state();
        // A file where the data folder should be: the database cannot open.
        std::fs::write(&dir, b"x").unwrap();
        *lock(&s.retraction.index) = ready("2026-12-01");
        refresh_with(&s, &Never, false, &|| {});
        assert!(matches!(*lock(&s.retraction.index), IndexState::Ready(_)));
        assert!(lock(&s.retraction.status).error.is_some());
        assert!(!s.retraction.running.load(Ordering::SeqCst));
        std::fs::remove_file(&dir).unwrap();
    }

    /// Checking a paper needs a contact email.
    #[test]
    fn a_check_without_email_is_refused() {
        let (s, dir) = temp_state();
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = s.connect().unwrap();
        let p =
            studyanalyzer_core::store::create_paper(&mut db, &Default::default(), None).unwrap();
        let e = check_with(&s, p.as_str()).unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
