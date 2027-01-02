//! The Retraction Watch export (design 2026-12-08, §4–§5.2, §5.4): which
//! folder holds it, choosing and accepting a copy, the download, and the
//! refresh that keeps a current copy in use. The CSV is kept exactly as
//! downloaded, once per machine in the shared paper library when one is set,
//! else in the app's own storage; each app builds its own index from it.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bmlib::db::Db;
use bmlib::http::UreqClient;
use bmlib::library::{
    export_name, sha256_hex, ExportCopy, ExportStore, Installation, DIGEST_PREFIX_HEX,
    RETRACTION_WATCH_DIR,
};
use bmlib::publications::fetchers::registry::HttpClient;
use bmlib::publications::retraction_status::RetractionIndex;

use crate::config::{
    HTTP_RETRYABLE_CLIENT_ERRORS, HTTP_SERVER_ERROR_MIN, RETRACTION_WATCH_IDLE_SECONDS,
    RETRACTION_WATCH_MAX_AGE_DAYS, RETRACTION_WATCH_MIN_KEEP_RATIO, RETRACTION_WATCH_URL,
};
use crate::library::{Configured, LibraryAt};
use crate::retraction_store::{
    clear_failure, export_in_use, recent_failure, set_export_in_use, set_failure, today, InUse,
};
use crate::retry::with_backoff;
use crate::store::StoreError;

/// Where the export is kept and read from.
#[derive(Debug, Clone)]
pub struct Places {
    /// Where a downloaded copy is saved and this installation's record
    /// written: the library's folder when it is usable, else the app's own.
    pub write: ExportStore,
    /// The app's own folder, read too while the library is usable: a copy
    /// kept there before the library was set is used until the library
    /// holds one (§5.4).
    pub read_also: Option<ExportStore>,
    /// Whether `write` is the library's.
    pub in_library: bool,
    /// This installation, as its records name it.
    pub who: Installation,
}

/// The folders for the library as the settings leave it: the library's
/// `retraction-watch/` when it is usable, else `retraction-watch/` in
/// `data_dir`, the app's own storage (§5.1: an unreachable library uses the
/// app's own; §5.4).
pub fn places(configured: &Configured, data_dir: &Path, who: Installation) -> Places {
    let own = ExportStore::at(&data_dir.join(RETRACTION_WATCH_DIR));
    match configured {
        Configured::Ready(LibraryAt { library, .. }) => {
            let write = library.retraction_watch();
            // A library set to the app data folder itself: its folder is ours, never removed.
            let read_also = (write.dir() != own.dir()).then_some(own);
            Places {
                write,
                read_also,
                in_library: true,
                who,
            }
        }
        Configured::None | Configured::Unreachable(_) => Places {
            write: own,
            read_also: None,
            in_library: false,
            who,
        },
    }
}

/// A copy of the export built into its index, ready to answer lookups.
#[derive(Debug)]
pub struct LoadedExport {
    /// The index, its `data_as_of` the copy's download day.
    pub index: RetractionIndex,
    /// The copy it was built from.
    pub copy: ExportCopy,
    /// The copy's full SHA-256.
    pub sha256: String,
    /// Whether the copy is the library's (else the app's own).
    pub from_library: bool,
}

/// What a [`refresh`] left.
#[derive(Debug, Default)]
pub struct Refreshed {
    /// The copy loaded for this launch, if any is usable: not necessarily
    /// recorded in use (a stale copy, or a download that could not be
    /// saved; see [`refresh`]).
    pub loaded: Option<Arc<LoadedExport>>,
    /// No contact email is set, so nothing could be downloaded.
    pub no_email: bool,
    /// A download was due and was held back, because the device is on
    /// mobile data (the caller's `hold`).
    pub held: bool,
    /// Why the download failed or was refused, or the earlier failure that
    /// keeps it from being tried again yet; already logged and stored.
    pub error: Option<String>,
    /// How long the earlier failure in `error` still keeps the download
    /// back, when it was not tried for that.
    pub retry_in: Option<Duration>,
    /// Lesser things the user is told: a copy skipped, a removal that
    /// failed, notice kinds bmlib does not know. Already logged.
    pub problems: Vec<String>,
}

/// Whole days from `earlier` to `later`, two `YYYY-MM-DD` dates; `None` for
/// anything else.
pub fn days_between(earlier: &str, later: &str) -> Option<i64> {
    Some(day_number(later)? - day_number(earlier)?)
}

/// The days from 1970-01-01 to `date` (`YYYY-MM-DD`), by Howard Hinnant's
/// days-from-civil; `None` when it is not such a date.
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let digits = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<i64>().ok())?
    };
    let (y, m, d) = (digits(y)?, digits(m)?, digits(d)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Whether a copy of `notices` notices, SHA-256 `sha256`, may replace the
/// copy `in_use`: refused when it holds fewer than
/// [`RETRACTION_WATCH_MIN_KEEP_RATIO`] of its notices (a truncated or
/// partial download, §5.2), unless it is that same copy.
///
/// # Errors
///
/// Why it is refused, naming both counts.
pub fn accept(notices: usize, in_use: Option<&InUse>, sha256: &str) -> Result<(), String> {
    match in_use {
        Some(used)
            if used.sha256 != sha256
                && (notices as f64) < used.notices as f64 * RETRACTION_WATCH_MIN_KEEP_RATIO =>
        {
            Err(format!(
                "it holds {notices} notices, fewer than {:.0} % of the {} in the copy in use, so it looks cut short",
                RETRACTION_WATCH_MIN_KEEP_RATIO * 100.0,
                used.notices
            ))
        }
        _ => Ok(()),
    }
}

/// The HTTP client the export is downloaded with: each read of its body may
/// wait [`RETRACTION_WATCH_IDLE_SECONDS`], the whole download as long as it
/// keeps coming.
pub fn export_client() -> UreqClient {
    UreqClient {
        timeout_seconds: RETRACTION_WATCH_IDLE_SECONDS,
        ..UreqClient::new()
    }
}

/// Why one HTTP try failed (the export's download, a Crossref request or a
/// record lookup), and whether another try may help.
pub(crate) struct Failed {
    /// Why, in words.
    pub(crate) why: String,
    /// A transport failure, a timeout, a 408, a 429, a server error or a
    /// record source that did not answer.
    pub(crate) retryable: bool,
}

impl std::fmt::Display for Failed {
    /// The reason.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// Downloads the export with `email` as its `mailto`, streamed and read
/// whole (a plain GET is capped at 10 MB), trying up to `attempts` times
/// with backoff from `base_delay` while a try fails with a transport
/// failure, a 408, a 429 or a server error.
///
/// # Errors
///
/// Why the last try failed, in words.
pub fn download(
    http: &dyn HttpClient,
    email: &str,
    attempts: u32,
    base_delay: Duration,
) -> Result<Vec<u8>, String> {
    let mailto: String = url::form_urlencoded::byte_serialize(email.as_bytes()).collect();
    let url = format!("{RETRACTION_WATCH_URL}?mailto={mailto}");
    with_backoff(
        attempts,
        base_delay,
        |f: &Failed| f.retryable,
        || {
            let mut stream = http
                .get_with_headers_stream(&url, &BTreeMap::new())
                .map_err(|e| Failed {
                    why: format!("the server could not be reached ({e})"),
                    retryable: true,
                })?;
            if !stream.is_success() {
                let status = stream.status;
                return Err(Failed {
                    why: format!("the server answered HTTP {status}"),
                    retryable: status >= HTTP_SERVER_ERROR_MIN
                        || HTTP_RETRYABLE_CLIENT_ERRORS.contains(&status),
                });
            }
            let mut bytes = Vec::new();
            stream.body.read_to_end(&mut bytes).map_err(|e| Failed {
                why: format!("the download broke off ({e})"),
                retryable: true,
            })?;
            Ok(bytes)
        },
    )
    .map_err(|f| f.why)
}

/// A copy found in one of the folders.
struct Candidate<'a> {
    /// The folder holding it.
    store: &'a ExportStore,
    /// Whether that folder is the library's.
    in_library: bool,
    /// The copy.
    copy: ExportCopy,
}

/// Keeps the Retraction Watch export current (§5.1–5.2, §5.4). The newest
/// copy in `places` that reads, builds and passes [`accept`] is loaded and
/// handed to `on_loaded` at once, stale or not; each copy skipped is a
/// problem. A fresh one (no older than [`RETRACTION_WATCH_MAX_AGE_DAYS`]) is
/// put in use. Otherwise, with a contact `email` and no failure in the last
/// day, the export is downloaded (`attempts`, `base_delay`: see
/// [`download`]), built, checked against the copy in use, saved to
/// `places.write` and handed to `on_loaded`; once saved it is put in use (one
/// that cannot be saved is used this launch only, see `fetch_new`). A
/// failure is stored and returned as `error`, and the stale copy stays
/// loaded; without an email a stale copy is kept, and a problem says so. A
/// stored failure that cannot be read is removed, with a problem saying so,
/// and the download goes ahead. With `hold` (the device is on mobile data,
/// design 2027-01-01, §6) a download that is due is not made: `held` is
/// set, and a stale copy is kept with a problem saying what it waits for.
///
/// Putting a copy in use writes this installation's record, keeps its
/// notice count, removes the copies no record names (bmlib's
/// `remove_unused`), and, for a copy in the library, removes the app's own
/// folder: it is re-downloadable, so it is never moved (§5.4).
///
/// # Errors
///
/// A database failure. Everything else is in [`Refreshed`].
#[allow(clippy::too_many_arguments)]
pub fn refresh(
    db: &mut dyn Db,
    places: &Places,
    http: &dyn HttpClient,
    email: Option<&str>,
    hold: bool,
    attempts: u32,
    base_delay: Duration,
    on_loaded: &mut dyn FnMut(Arc<LoadedExport>),
) -> Result<Refreshed, StoreError> {
    let today = today(db)?;
    let in_use = export_in_use(db)?;
    let mut out = Refreshed::default();
    let loaded = load_best(places, in_use.as_ref(), &mut out.problems).map(Arc::new);
    if let Some(l) = &loaded {
        on_loaded(l.clone());
        let age = days_between(&l.copy.downloaded_on, &today);
        if age.is_some_and(|days| days <= RETRACTION_WATCH_MAX_AGE_DAYS) {
            put_in_use(db, places, l, &mut out.problems)?;
            out.loaded = loaded;
            return Ok(out);
        }
        log::info!(
            "the Retraction Watch copy {} is stale ({:?} days old)",
            l.copy.name,
            age
        );
    }
    out.loaded = loaded;
    let Some(email) = email.filter(|e| !e.trim().is_empty()) else {
        log::info!("no contact email: the Retraction Watch export is not downloaded");
        if let Some(l) = &out.loaded {
            out.problems.push(said(format!(
                "the copy from {} is out of date; set a contact email in Settings to update it",
                l.copy.downloaded_on
            )));
        }
        out.no_email = true;
        return Ok(out);
    };
    if hold {
        log::info!("on mobile data: the Retraction Watch export is not downloaded");
        if let Some(l) = &out.loaded {
            out.problems.push(said(format!(
                "the copy from {} is out of date; a new one is downloaded once this device is \
                 off mobile data",
                l.copy.downloaded_on
            )));
        }
        out.held = true;
        return Ok(out);
    }
    let recent = match recent_failure(db) {
        // A record of a failure only holds the next download back, so a
        // damaged one is removed and said, never left to fail every refresh
        // until someone edits the database (#189).
        Err(StoreError::Corrupt(why)) => {
            clear_failure(db)?;
            out.problems.push(said(format!(
                "the record of the last failed download could not be read and was removed ({why})"
            )));
            None
        }
        other => other?,
    };
    if let Some(failure) = recent {
        log::info!(
            "the Retraction Watch export failed less than a day ago ({}); not tried again yet",
            failure.reason
        );
        out.error = Some(failure.reason);
        out.retry_in = Some(failure.retry_in);
        return Ok(out);
    }
    let counted = in_use.or_else(|| {
        out.loaded.as_ref().map(|l| InUse {
            sha256: l.sha256.clone(),
            notices: l.index.len(),
        })
    });
    match fetch_new(
        places,
        http,
        email,
        attempts,
        base_delay,
        &today,
        counted.as_ref(),
        &mut out.problems,
    ) {
        Ok((new, saved)) => {
            let new = Arc::new(new);
            on_loaded(new.clone());
            if saved {
                put_in_use(db, places, &new, &mut out.problems)?;
            }
            clear_failure(db)?;
            out.loaded = Some(new);
        }
        Err(why) => {
            log::error!("the Retraction Watch export was not updated: {why}");
            set_failure(db, &why)?;
            out.error = Some(why);
        }
    }
    Ok(out)
}

/// Downloads, builds, checks and saves a new copy (see [`refresh`]); with
/// whether it was saved. One that cannot be saved (a read-only library, a
/// full disk) is still returned, to be used this launch, and the save error
/// is a line in `problems`.
#[allow(clippy::too_many_arguments)]
fn fetch_new(
    places: &Places,
    http: &dyn HttpClient,
    email: &str,
    attempts: u32,
    base_delay: Duration,
    today: &str,
    in_use: Option<&InUse>,
    problems: &mut Vec<String>,
) -> Result<(LoadedExport, bool), String> {
    log::info!("downloading the Retraction Watch export");
    let bytes = download(http, email, attempts, base_delay)
        .map_err(|e| format!("the download failed: {e}"))?;
    let sha256 = sha256_hex(&bytes);
    let built = RetractionIndex::build(&bytes, today)
        .map_err(|e| format!("the downloaded export cannot be read: {e}"))?;
    note_unknown(&built.unknown_natures, problems);
    accept(built.index.len(), in_use, &sha256)
        .map_err(|e| format!("the downloaded export is refused: {e}"))?;
    let (copy, saved) = match places.write.save(&bytes, today) {
        Ok(copy) => {
            log::info!(
                "the Retraction Watch export {} saved ({} notices)",
                copy.name,
                built.index.len()
            );
            (copy, true)
        }
        Err(e) => {
            problems.push(said(format!(
                "the downloaded Retraction Watch export could not be saved in {}, so it is used \
                 only until the app quits: {e}",
                places.write.dir().display()
            )));
            let unsaved = ExportCopy {
                name: export_name(today, &sha256).map_err(|e| e.to_string())?,
                downloaded_on: today.to_string(),
                digest_prefix: sha256.chars().take(DIGEST_PREFIX_HEX).collect(),
                size: bytes.len() as u64,
                not_downloaded: false,
            };
            (unsaved, false)
        }
    };
    Ok((
        LoadedExport {
            index: built.index,
            copy,
            sha256,
            from_library: saved && places.in_library,
        },
        saved,
    ))
}

/// The newest usable copy in `places` (see [`refresh`]); each copy skipped
/// is a line in `problems`.
fn load_best(
    places: &Places,
    in_use: Option<&InUse>,
    problems: &mut Vec<String>,
) -> Option<LoadedExport> {
    let mut found: Vec<Candidate> = Vec::new();
    let stores = std::iter::once((&places.write, places.in_library))
        .chain(places.read_also.iter().map(|s| (s, false)));
    for (store, in_library) in stores {
        match store.list() {
            Ok(listing) => {
                for p in &listing.problems {
                    problems.push(said(format!(
                        "the Retraction Watch folder {}: {}",
                        store.dir().display(),
                        p.describe()
                    )));
                }
                found.extend(
                    listing
                        .copies
                        .into_iter()
                        .filter(|c| !c.not_downloaded)
                        .map(|copy| Candidate {
                            store,
                            in_library,
                            copy,
                        }),
                );
            }
            Err(e) => problems.push(said(format!(
                "the Retraction Watch folder {} cannot be read: {e}",
                store.dir().display()
            ))),
        }
    }
    found.sort_by(|a, b| {
        (&b.copy.downloaded_on, &b.copy.name).cmp(&(&a.copy.downloaded_on, &a.copy.name))
    });
    for c in found {
        match load(&c, in_use) {
            Ok((loaded, unknown)) => {
                note_unknown(&unknown, problems);
                return Some(loaded);
            }
            Err(why) => problems.push(said(format!(
                "the Retraction Watch copy {} in {} is not used: {why}",
                c.copy.name,
                c.store.dir().display()
            ))),
        }
    }
    None
}

/// Reads, builds and checks one copy; the notice kinds bmlib did not know
/// beside it.
fn load(c: &Candidate, in_use: Option<&InUse>) -> Result<(LoadedExport, Vec<String>), String> {
    let read = c.store.read(&c.copy).map_err(|e| e.to_string())?;
    let built = RetractionIndex::build(&read.bytes, &c.copy.downloaded_on)?;
    accept(built.index.len(), in_use, &read.sha256)?;
    Ok((
        LoadedExport {
            index: built.index,
            copy: c.copy.clone(),
            sha256: read.sha256,
            from_library: c.in_library,
        },
        built.unknown_natures,
    ))
}

/// Puts `loaded` in use (see [`refresh`]); what fails beside the database is
/// a problem, never an error.
fn put_in_use(
    db: &mut dyn Db,
    places: &Places,
    loaded: &LoadedExport,
    problems: &mut Vec<String>,
) -> Result<(), StoreError> {
    set_export_in_use(
        db,
        &InUse {
            sha256: loaded.sha256.clone(),
            notices: loaded.index.len(),
        },
    )?;
    let store = match (&places.read_also, loaded.from_library) {
        (Some(own), false) => own,
        _ => &places.write,
    };
    if let Err(e) = store.record_use(&places.who, &loaded.copy, &loaded.sha256) {
        problems.push(said(format!(
            "this app's use of the Retraction Watch copy {} could not be recorded: {e}",
            loaded.copy.name
        )));
        // Without our record, another app's removal could take the copy; ours removes nothing.
        return Ok(());
    }
    match store.remove_unused(&loaded.copy) {
        Ok(removal) => {
            for name in &removal.removed {
                log::info!("the Retraction Watch copy {name} is no longer used and was removed");
            }
            for (name, why) in &removal.failed {
                problems.push(said(format!(
                    "the old Retraction Watch copy {name} could not be removed: {why}"
                )));
            }
            if let Some(why) = removal.withheld {
                problems.push(said(format!("old Retraction Watch copies are kept: {why}")));
            }
        }
        Err(e) => problems.push(said(format!(
            "old Retraction Watch copies could not be listed for removal: {e}"
        ))),
    }
    if let (Some(own), true) = (&places.read_also, loaded.from_library) {
        if own.dir().exists() {
            match std::fs::remove_dir_all(own.dir()) {
                Ok(()) => log::info!(
                    "the app's own Retraction Watch copy was removed: the library holds one"
                ),
                Err(e) => problems.push(said(format!(
                    "the app's own Retraction Watch folder {} could not be removed: {e}",
                    own.dir().display()
                ))),
            }
        }
    }
    Ok(())
}

/// A problem line for the user, logged as a warning first.
fn said(line: String) -> String {
    log::warn!("{line}");
    line
}

/// A problem line for notice kinds bmlib does not know: the copy is used,
/// but bmlib must learn them (§5.2).
fn note_unknown(unknown: &[String], problems: &mut Vec<String>) {
    if !unknown.is_empty() {
        problems.push(said(format!(
            "the Retraction Watch export holds notice kinds this version does not know: {}",
            unknown.join(", ")
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retraction_store::{export_in_use, recent_failure, set_failure, InUse};
    use crate::store::open_memory_store;
    use bmlib::library::{Installation, Library};
    use bmlib::publications::fetchers::registry::{
        FetchError, HttpClient, HttpResponse, HttpStream,
    };
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// The export's columns, as bmlib's index reads them.
    const HEADER: &str = "Record ID,Title,RetractionDate,RetractionDOI,OriginalPaperDOI,OriginalPaperPubMedID,RetractionNature\n";

    /// An export of `n` retractions, each its own paper.
    fn export(n: usize) -> Vec<u8> {
        let mut csv = HEADER.to_string();
        for i in 0..n {
            csv.push_str(&format!(
                "{},T,1/1/2020 0:00,10.9/n{i},10.9/p{i},{},Retraction\n",
                i + 1,
                1000 + i
            ));
        }
        csv.into_bytes()
    }

    /// A new, empty folder under the temp dir.
    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sa-rw-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// This installation, as the tests name it.
    fn who() -> Installation {
        Installation::new("studyanalyzer", "7c1e0b2a", "a test").unwrap()
    }

    /// No library: the app's own folder under `data`.
    fn own_places(data: &Path) -> Places {
        places(&Configured::None, data, who())
    }

    /// A library at `root`, the app's own folder under `data`.
    fn library_places(root: &Path, data: &Path) -> Places {
        let at = LibraryAt {
            library: Library::open(root).unwrap(),
            who: who(),
        };
        places(&Configured::Ready(at), data, who())
    }

    /// A client that answers every GET with `status` and `body`, counting.
    struct Serve {
        status: u16,
        body: Vec<u8>,
        calls: AtomicUsize,
    }

    impl Serve {
        fn new(status: u16, body: Vec<u8>) -> Self {
            Serve {
                status,
                body,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl HttpClient for Serve {
        fn get(&self, url: &str) -> Result<HttpResponse, FetchError> {
            panic!("a plain GET of {url}: the export must be streamed");
        }

        fn get_with_headers_stream(
            &self,
            url: &str,
            _headers: &BTreeMap<String, String>,
        ) -> Result<HttpStream, FetchError> {
            assert!(url.starts_with(RETRACTION_WATCH_URL), "{url}");
            assert!(url.contains("mailto=a%40b.org"), "{url}");
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(HttpStream {
                status: self.status,
                body: Box::new(std::io::Cursor::new(self.body.clone())),
            })
        }
    }

    /// A client that must never be asked.
    struct Never;

    impl HttpClient for Never {
        fn get(&self, url: &str) -> Result<HttpResponse, FetchError> {
            panic!("no request was expected, got GET {url}");
        }
    }

    /// Refreshes with no waits between retries, collecting what was loaded.
    fn run(
        db: &mut dyn bmlib::db::Db,
        p: &Places,
        http: &dyn HttpClient,
        email: Option<&str>,
    ) -> (Refreshed, Vec<String>) {
        run_with(db, p, http, email, false)
    }

    /// [`run`], on mobile data when `hold`.
    fn run_with(
        db: &mut dyn bmlib::db::Db,
        p: &Places,
        http: &dyn HttpClient,
        email: Option<&str>,
        hold: bool,
    ) -> (Refreshed, Vec<String>) {
        let mut seen = Vec::new();
        let r = refresh(
            db,
            p,
            http,
            email,
            hold,
            2,
            Duration::ZERO,
            &mut |l: Arc<LoadedExport>| seen.push(l.copy.name.clone()),
        )
        .unwrap();
        (r, seen)
    }

    /// A date `days` before today, as SQLite tells it.
    fn days_ago(db: &mut dyn bmlib::db::Db, days: i64) -> String {
        let row =
            bmlib::db::fetch_one(db, &format!("SELECT date('now', '-{days} days') AS d"), &[])
                .unwrap()
                .unwrap();
        row.get_str("d").unwrap().to_string()
    }

    /// Whole days between two dates, across a leap day; anything else is `None`.
    #[test]
    fn days_between_counts_days() {
        assert_eq!(days_between("2026-11-03", "2026-12-08"), Some(35));
        assert_eq!(days_between("2028-02-28", "2028-03-01"), Some(2));
        assert_eq!(days_between("2026-12-08", "2026-12-08"), Some(0));
        assert_eq!(days_between("x", "2026-12-08"), None);
        assert_eq!(days_between("2026-13-01", "2026-12-08"), None);
    }

    /// Without a usable library the app's own folder holds the copy; with
    /// one, the library does, and the app's own is read too.
    #[test]
    fn places_follow_the_setting() {
        let data = folder();
        let own = data.join(bmlib::library::RETRACTION_WATCH_DIR);
        let p = own_places(&data);
        assert_eq!(p.write.dir(), own);
        assert!(p.read_also.is_none() && !p.in_library);
        let p = places(&Configured::Unreachable("gone".into()), &data, who());
        assert_eq!(p.write.dir(), own);
        let root = folder();
        let p = library_places(&root, &data);
        assert!(p.write.dir().starts_with(&root) && p.in_library);
        assert_eq!(
            p.read_also.as_ref().map(|s| s.dir().to_path_buf()),
            Some(own)
        );
    }

    /// A copy holding fewer than 95 % of the notices in use is refused,
    /// unless it is the same copy.
    #[test]
    fn accept_refuses_a_shrunk_copy() {
        let used = InUse {
            sha256: "a".into(),
            notices: 100,
        };
        let e = accept(94, Some(&used), "b").unwrap_err();
        assert!(e.contains("94") && e.contains("100"), "{e}");
        assert!(accept(95, Some(&used), "b").is_ok());
        assert!(accept(1, Some(&used), "a").is_ok());
        assert!(accept(1, None, "b").is_ok());
    }

    /// A body past `ureq`'s 10 MB cap is read whole.
    #[test]
    fn a_large_body_is_read_whole() {
        let big = vec![b'x'; 11 * 1024 * 1024];
        let http = Serve::new(200, big.clone());
        assert_eq!(download(&http, "a@b.org", 1, Duration::ZERO).unwrap(), big);
    }

    /// A failed download names the status, after retrying a server error.
    #[test]
    fn a_failed_download_is_retried_and_named() {
        let http = Serve::new(503, b"busy".to_vec());
        let e = download(&http, "a@b.org", 2, Duration::ZERO).unwrap_err();
        assert!(e.contains("503"), "{e}");
        assert_eq!(http.calls.load(Ordering::SeqCst), 2);
        let http = Serve::new(404, vec![]);
        download(&http, "a@b.org", 3, Duration::ZERO).unwrap_err();
        assert_eq!(http.calls.load(Ordering::SeqCst), 1);
    }

    /// A copy another app saved in the library today is used as it is: no
    /// request, this installation records it, the count is kept.
    #[test]
    fn a_fresh_library_copy_is_used_without_download() {
        let mut db = open_memory_store().unwrap();
        let (root, data) = (folder(), folder());
        let p = library_places(&root, &data);
        let today = crate::retraction_store::today(&mut db).unwrap();
        p.write.save(&export(3), &today).unwrap();
        let (r, seen) = run(&mut db, &p, &Never, Some("a@b.org"));
        let loaded = r.loaded.unwrap();
        assert!(loaded.from_library);
        assert_eq!(seen, vec![loaded.copy.name.clone()]);
        let listing = p.write.list().unwrap();
        assert_eq!(listing.records.len(), 1);
        assert_eq!(listing.records[0].name, loaded.copy.name);
        assert_eq!(export_in_use(&mut db).unwrap().unwrap().notices, 3);
        assert!(r.error.is_none() && !r.no_email);
    }

    /// A stale copy is used at once, then replaced by the download, which
    /// is saved and recorded, and the old copy goes.
    #[test]
    fn a_stale_copy_is_used_then_replaced() {
        let mut db = open_memory_store().unwrap();
        let data = folder();
        let p = own_places(&data);
        let old = days_ago(&mut db, 40);
        let stale = p.write.save(&export(3), &old).unwrap();
        let http = Serve::new(200, export(4));
        let (r, seen) = run(&mut db, &p, &http, Some("a@b.org"));
        let loaded = r.loaded.unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], stale.name);
        assert_eq!(seen[1], loaded.copy.name);
        assert_eq!(loaded.index.len(), 4);
        let names: Vec<_> = p
            .write
            .list()
            .unwrap()
            .copies
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, vec![loaded.copy.name.clone()]);
        assert!(r.error.is_none(), "{:?}", r.error);
    }

    /// The newest copy whose bytes changed on disk is skipped, said, and the
    /// next one used.
    #[test]
    fn a_broken_newest_copy_falls_back() {
        let mut db = open_memory_store().unwrap();
        let data = folder();
        let p = own_places(&data);
        let today = crate::retraction_store::today(&mut db).unwrap();
        let yesterday = days_ago(&mut db, 1);
        let older = p.write.save(&export(2), &yesterday).unwrap();
        let newest = p.write.save(&export(3), &today).unwrap();
        std::fs::write(p.write.dir().join(&newest.name), b"changed").unwrap();
        let (r, _) = run(&mut db, &p, &Never, Some("a@b.org"));
        assert_eq!(r.loaded.unwrap().copy.name, older.name);
        assert!(
            r.problems.iter().any(|l| l.contains(&newest.name)),
            "{:?}",
            r.problems
        );
    }

    /// A download holding half the notices in use is refused: the old copy
    /// stays in use, and the failure is kept so it is not tried again soon.
    #[test]
    fn a_refused_download_keeps_the_old_copy() {
        let mut db = open_memory_store().unwrap();
        let data = folder();
        let p = own_places(&data);
        let old = days_ago(&mut db, 40);
        let stale = p.write.save(&export(10), &old).unwrap();
        crate::retraction_store::set_export_in_use(
            &mut db,
            &InUse {
                sha256: bmlib::library::sha256_hex(&export(10)),
                notices: 10,
            },
        )
        .unwrap();
        let http = Serve::new(200, export(5));
        let (r, _) = run(&mut db, &p, &http, Some("a@b.org"));
        assert_eq!(r.loaded.unwrap().copy.name, stale.name);
        let e = r.error.unwrap();
        assert!(e.contains('5') && e.contains("10"), "{e}");
        assert!(recent_failure(&mut db).unwrap().is_some());
        assert_eq!(p.write.list().unwrap().copies.len(), 1);
    }

    /// A download that failed less than a day ago is not tried again.
    #[test]
    fn a_recent_failure_is_not_retried() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        set_failure(&mut db, "x").unwrap();
        let (r, seen) = run(&mut db, &p, &Never, Some("a@b.org"));
        assert_eq!(r.error.as_deref(), Some("x"));
        assert!(r.loaded.is_none() && seen.is_empty());
        assert!(
            r.retry_in.is_some_and(|left| left > Duration::ZERO),
            "the wait left is the failure's own"
        );
    }

    /// A stored failure this code did not write is removed and said, and the
    /// download goes ahead: it does not fail every refresh (#189).
    #[test]
    fn a_damaged_failure_is_dropped_and_said() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        crate::store::set_setting(&mut db, crate::config::RETRACTION_WATCH_FAILED_KEY, "{")
            .unwrap();
        let (r, seen) = run(&mut db, &p, &Serve::new(200, export(3)), Some("a@b.org"));
        assert_eq!(seen.len(), 1, "the download went ahead");
        assert!(r.error.is_none());
        assert!(
            r.problems
                .iter()
                .any(|l| l.contains("could not be read and was removed")),
            "{:?}",
            r.problems
        );
        assert_eq!(recent_failure(&mut db).unwrap(), None);
    }

    /// A download that cannot be saved is still used this launch, and the
    /// save error is shown, not taken for a failed download.
    #[test]
    fn an_unsaved_download_is_used_this_launch() {
        let mut db = open_memory_store().unwrap();
        let data = folder();
        // A file where the folder should be: every save fails.
        std::fs::write(data.join(RETRACTION_WATCH_DIR), b"x").unwrap();
        let p = own_places(&data);
        let http = Serve::new(200, export(3));
        let (r, seen) = run(&mut db, &p, &http, Some("a@b.org"));
        let loaded = r.loaded.expect("the download is used");
        assert_eq!(loaded.index.len(), 3);
        assert_eq!(seen, vec![loaded.copy.name.clone()]);
        assert!(r.error.is_none());
        assert!(
            r.problems.iter().any(|l| l.contains("could not be saved")),
            "{:?}",
            r.problems
        );
        assert!(recent_failure(&mut db).unwrap().is_none());
        assert!(export_in_use(&mut db).unwrap().is_none());
    }

    /// Without a contact email nothing is downloaded; a stale copy is kept
    /// loaded, and a problem says it is out of date.
    #[test]
    fn no_email_downloads_nothing() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        let (r, _) = run(&mut db, &p, &Never, None);
        assert!(r.no_email && r.loaded.is_none() && r.error.is_none());
        assert!(r.problems.is_empty());
        let old = days_ago(&mut db, 40);
        p.write.save(&export(2), &old).unwrap();
        let (r, _) = run(&mut db, &p, &Never, None);
        assert!(r.no_email && r.loaded.is_some());
        assert!(
            r.problems.iter().any(|l| l.contains("out of date")),
            "{:?}",
            r.problems
        );
    }

    /// On mobile data (`hold`) nothing is requested. With no copy the
    /// refresh is held, which is no error, whatever failed before; a stale
    /// copy is kept, and a problem says what it waits for; a fresh copy is
    /// used as ever. No email still reads as no email.
    #[test]
    fn a_held_refresh_downloads_nothing() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        let (r, _) = run_with(&mut db, &p, &Never, Some("a@b.org"), true);
        assert!(r.held && r.loaded.is_none() && r.error.is_none() && !r.no_email);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        set_failure(&mut db, "the download failed").unwrap();
        let (r, _) = run_with(&mut db, &p, &Never, Some("a@b.org"), true);
        assert!(r.held && r.error.is_none() && r.retry_in.is_none());
        clear_failure(&mut db).unwrap();
        let (r, _) = run_with(&mut db, &p, &Never, None, true);
        assert!(r.no_email && !r.held);

        let old = days_ago(&mut db, 40);
        p.write.save(&export(2), &old).unwrap();
        let (r, seen) = run_with(&mut db, &p, &Never, Some("a@b.org"), true);
        assert!(r.held && r.error.is_none());
        assert_eq!(seen.len(), 1, "the stale copy is loaded");
        assert_eq!(
            r.problems,
            vec![format!(
                "the copy from {old} is out of date; a new one is downloaded once this device is \
                 off mobile data"
            )]
        );

        let today = crate::retraction_store::today(&mut db).unwrap();
        p.write.save(&export(3), &today).unwrap();
        let (r, _) = run_with(&mut db, &p, &Never, Some("a@b.org"), true);
        assert!(!r.held);
        assert_eq!(r.loaded.unwrap().index.len(), 3);
    }

    /// With no copy recorded in use, a download is checked against the
    /// stale copy loaded: a shrunk one is refused and the old copy kept.
    #[test]
    fn a_download_is_checked_against_the_loaded_copy() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        let old = days_ago(&mut db, 40);
        let stale = p.write.save(&export(10), &old).unwrap();
        let (r, _) = run(&mut db, &p, &Serve::new(200, export(5)), Some("a@b.org"));
        assert_eq!(r.loaded.unwrap().copy.name, stale.name);
        let e = r.error.unwrap();
        assert!(e.contains('5') && e.contains("10"), "{e}");
        assert!(recent_failure(&mut db).unwrap().is_some());
        assert_eq!(p.write.list().unwrap().copies.len(), 1);
    }

    /// A download that does not build (a captive portal's page) is refused
    /// before it is saved, and the failure stored.
    #[test]
    fn a_download_that_does_not_build_is_not_saved() {
        let mut db = open_memory_store().unwrap();
        let p = own_places(&folder());
        let http = Serve::new(200, b"<html>captive portal</html>".to_vec());
        let (r, seen) = run(&mut db, &p, &http, Some("a@b.org"));
        let e = r.error.unwrap();
        assert!(e.contains("cannot be read"), "{e}");
        assert!(r.loaded.is_none() && seen.is_empty());
        assert!(recent_failure(&mut db).unwrap().is_some());
        assert!(p.write.list().map_or(true, |l| l.copies.is_empty()));
        assert!(export_in_use(&mut db).unwrap().is_none());
    }

    /// A library set to the app data folder itself: its folder is the
    /// app's own, so it is not also read, and never removed.
    #[test]
    fn a_library_in_the_data_folder_is_not_its_own_folder_twice() {
        let data = folder();
        let p = library_places(&data, &data);
        assert!(p.in_library && p.read_also.is_none());
    }

    /// Once the library's copy is in use, the app's own folder goes.
    #[test]
    fn the_own_copy_goes_once_the_library_holds_one() {
        let mut db = open_memory_store().unwrap();
        let (root, data) = (folder(), folder());
        let p = library_places(&root, &data);
        let today = crate::retraction_store::today(&mut db).unwrap();
        let yesterday = days_ago(&mut db, 1);
        p.read_also
            .as_ref()
            .unwrap()
            .save(&export(2), &yesterday)
            .unwrap();
        p.write.save(&export(3), &today).unwrap();
        let (r, _) = run(&mut db, &p, &Never, Some("a@b.org"));
        assert!(r.loaded.unwrap().from_library);
        assert!(!data.join(bmlib::library::RETRACTION_WATCH_DIR).exists());
    }

    /// A fresh copy kept in the app's own folder is still used while the
    /// library holds none, and is not moved.
    #[test]
    fn an_own_copy_is_used_while_the_library_holds_none() {
        let mut db = open_memory_store().unwrap();
        let (root, data) = (folder(), folder());
        let p = library_places(&root, &data);
        let today = crate::retraction_store::today(&mut db).unwrap();
        p.read_also
            .as_ref()
            .unwrap()
            .save(&export(2), &today)
            .unwrap();
        let (r, _) = run(&mut db, &p, &Never, Some("a@b.org"));
        assert!(!r.loaded.unwrap().from_library);
        assert!(p.write.list().unwrap().copies.is_empty());
    }
}
