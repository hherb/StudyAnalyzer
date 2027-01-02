//! The calls into iOS (UIKit and Foundation through `objc2`; Network.framework
//! and libdispatch declared by hand), for [`super`].

use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr};
use std::path::Path;
use std::ptr::NonNull;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, MainThreadMarker};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNumber, NSString, NSURLIsExcludedFromBackupKey, NSURL,
};
use objc2_ui_kit::{
    UIApplication, UIApplicationDidReceiveMemoryWarningNotification, UIBackgroundTaskIdentifier,
    UIBackgroundTaskInvalid, UIScrollView, UIScrollViewContentInsetAdjustmentBehavior,
};
use tauri::{AppHandle, Manager, Runtime};

use super::{Awake, NETWORK_COST};
use crate::state::AppState;
use crate::MAIN_WINDOW;

/// What iOS calls the time it gives to finish work, in its own logs.
const BACKGROUND_TASK_NAME: &str = "StudyAnalyzer: finishing the running work";

/// The name of the queue iOS reports network changes on, in its own tools.
const NETWORK_QUEUE: &CStr = c"com.bmlibrarian.studyanalyzer.network";

// Network.framework's path monitor, declared by hand: no crate in the
// dependency tree binds it. The static library cannot ask for the framework
// itself, so the Xcode project names it too (`project.yml`).
#[link(name = "Network", kind = "framework")]
extern "C" {
    /// A monitor of the device's route to the internet (`nw_path_monitor_t`).
    fn nw_path_monitor_create() -> *mut c_void;
    /// The queue the monitor calls its handler on; needed before it starts.
    fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
    /// The handler, copied by the monitor, called with each new route
    /// (`nw_path_t`), the first soon after the start.
    fn nw_path_monitor_set_update_handler(
        monitor: *mut c_void,
        handler: &DynBlock<dyn Fn(*mut c_void)>,
    );
    /// Starts the monitor.
    fn nw_path_monitor_start(monitor: *mut c_void);
    /// Whether the route uses mobile data or a personal hotspot.
    fn nw_path_is_expensive(path: *mut c_void) -> bool;
}

extern "C" {
    /// A new serial queue (libdispatch, part of the system library); `attr`
    /// null is serial.
    fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> *mut c_void;
}

thread_local! {
    /// The time iOS gave to finish work after the app left the front, while
    /// it lasts. Only the main thread uses it.
    static BACKGROUND_TASK: Cell<Option<UIBackgroundTaskIdentifier>> = const { Cell::new(None) };
}

/// Runs `work` on the main thread, where UIKit must be called. `failure`
/// says in the log what was not done, should that not be possible.
fn on_main<R: Runtime>(
    app: &AppHandle<R>,
    failure: &'static str,
    work: impl FnOnce(MainThreadMarker) + Send + 'static,
) {
    let sent = app.run_on_main_thread(move || match MainThreadMarker::new() {
        Some(main) => work(main),
        None => log::error!("{failure}: not on the main thread"),
    });
    if let Err(e) = sent {
        log::error!("{failure}: {e}");
    }
}

/// Whether any work that must not be cut off is running.
fn working<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<Awake>()
        .is_some_and(|awake| awake.working())
}

/// Keeps the screen on while work runs and lets it sleep after
/// ([`super::keep_awake`]); work that ended needs iOS's extra time no more.
pub fn awake_changed<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    on_main(app, "the screen's sleep timer was not set", move |main| {
        // Read now, not when the change was sent: two changes may arrive in
        // the other order.
        let working = working(&handle);
        // Not logged: every command passes here, twice.
        UIApplication::sharedApplication(main).setIdleTimerDisabled(working);
        if !working {
            end_background_task(main, "the work ended");
        }
    });
}

/// Asks iOS for time to finish running work when the app leaves the front,
/// and gives it back when the app returns ([`super::focus_changed`]).
pub fn focus_changed<R: Runtime>(app: &AppHandle<R>, focused: bool) {
    let handle = app.clone();
    on_main(
        app,
        "iOS was not asked for time to finish the running work",
        move |main| {
            if focused {
                end_background_task(main, "the app came back to the front");
            } else if working(&handle) {
                begin_background_task(main);
            }
        },
    );
}

/// Asks iOS for time to finish the running work, unless it gave some
/// already. iOS says when that time runs out, and the work is then cut off.
fn begin_background_task(main: MainThreadMarker) {
    if BACKGROUND_TASK.get().is_some() {
        return;
    }
    // iOS calls this on the main thread, shortly before the time is up.
    let expired = RcBlock::new(|| match MainThreadMarker::new() {
        Some(main) => end_background_task(main, "it ran out, and the work is cut off"),
        None => log::error!("iOS's time to finish the work ran out off the main thread"),
    });
    let id = UIApplication::sharedApplication(main).beginBackgroundTaskWithName_expirationHandler(
        Some(&NSString::from_str(BACKGROUND_TASK_NAME)),
        Some(&*expired),
    );
    // SAFETY: a constant of UIKit, never written.
    if id == unsafe { UIBackgroundTaskInvalid } {
        return log::warn!(
            "the app left the front with work running, and iOS gives no time to finish it"
        );
    }
    BACKGROUND_TASK.set(Some(id));
    log::info!("the app left the front with work running; iOS gives time to finish it");
}

/// Gives iOS's time to finish work back, once; `why` is for the log.
fn end_background_task(main: MainThreadMarker, why: &str) {
    if let Some(id) = BACKGROUND_TASK.take() {
        UIApplication::sharedApplication(main).endBackgroundTask(id);
        log::info!("iOS's time to finish the work is given back: {why}");
    }
}

/// Keeps [`NETWORK_COST`] current for as long as the app runs: iOS says on a
/// queue of its own what the network costs, soon after this and at each
/// change. A change is logged.
fn watch_network() {
    let changed = RcBlock::new(|path: *mut c_void| {
        // SAFETY: iOS hands the handler a route that lives for this call.
        let expensive = unsafe { nw_path_is_expensive(path) };
        if NETWORK_COST.set(expensive) {
            log::info!(
                "the network is {} now",
                if expensive {
                    "mobile data or a hotspot, so large downloads ask or wait"
                } else {
                    "not mobile data"
                }
            );
        }
    });
    // SAFETY: the calls are made as Network.framework documents them: queue
    // and handler set before the start. The monitor and its queue are never
    // released, as they are used until the app ends; the monitor keeps its
    // own copy of the handler.
    unsafe {
        let monitor = nw_path_monitor_create();
        let queue = dispatch_queue_create(NETWORK_QUEUE.as_ptr(), std::ptr::null());
        if monitor.is_null() || queue.is_null() {
            // Said here, as iOS never will: downloads ask or wait, and no
            // one waits for its first word.
            NETWORK_COST.set(true);
            return log::error!(
                "iOS gave no way to watch the network; it is taken for mobile data"
            );
        }
        nw_path_monitor_set_queue(monitor, queue);
        nw_path_monitor_set_update_handler(monitor, &changed);
        nw_path_monitor_start(monitor);
    }
}

/// Listens for iOS's memory warning and watches the network's cost for as
/// long as the app runs ([`super::start`]). The model is dropped on a thread
/// of its own, so the main thread does not wait for the memory to be freed.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    watch_network();
    let handle = app.clone();
    let warned = RcBlock::new(move |_: NonNull<NSNotification>| {
        let handle = handle.clone();
        tauri::async_runtime::spawn_blocking(move || give_memory_back(&handle));
    });
    // SAFETY: the name is UIKit's constant, and the block takes the
    // notification it is given and nothing else from the caller.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(UIApplicationDidReceiveMemoryWarningNotification),
            None,
            None,
            &warned,
        )
    };
    // Never removed: the app listens until it ends.
    std::mem::forget(observer);
}

/// Unloads the search model unless it is in use, and logs which.
fn give_memory_back<R: Runtime>(app: &AppHandle<R>) {
    match app.try_state::<AppState>() {
        Some(state) if state.embedder.unload_if_idle() => log::warn!(
            "iOS is short of memory: the search model was unloaded, to be loaded again when next needed"
        ),
        Some(_) => log::warn!(
            "iOS is short of memory: the search model is in use or not loaded, so nothing was unloaded"
        ),
        None => log::warn!("iOS is short of memory, and the app has not started"),
    }
}

/// Makes `dir` and marks it as not to be backed up
/// ([`super::keep_out_of_backup`]).
pub fn keep_out_of_backup(dir: &Path) {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return log::error!(
            "could not make {}, so it is not kept out of backups: {e}",
            dir.display()
        );
    }
    let Some(path) = dir.to_str() else {
        return log::error!(
            "{} is not kept out of backups: its name is not text",
            dir.display()
        );
    };
    let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(path), true);
    let yes = NSNumber::new_bool(true);
    let value: &AnyObject = &yes;
    // SAFETY: the key is Foundation's constant, and a boolean number is the
    // value it takes.
    let marked =
        unsafe { url.setResourceValue_forKey_error(Some(value), NSURLIsExcludedFromBackupKey) };
    if let Err(e) = marked {
        log::error!(
            "{} is not kept out of backups: {}",
            dir.display(),
            e.localizedDescription()
        );
    }
}

/// Tells the web view's scroll view not to keep clear of the notch and the
/// home bar itself ([`super::fill_screen`]).
pub fn fill_screen<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        log::error!("no main window; the page is not made to fill the screen");
        return;
    };
    let done = window.with_webview(|webview| {
        // SAFETY: on iOS `inner` is the window's `WKWebView`, alive while
        // this closure runs (on the main thread), and `scrollView` is the
        // `UIScrollView` it owns.
        let scroll: Retained<UIScrollView> = unsafe {
            let view: &AnyObject = &*webview.inner().cast();
            msg_send![view, scrollView]
        };
        scroll.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
    });
    if let Err(e) = done {
        log::error!("the page could not be made to fill the screen: {e}");
    }
}
