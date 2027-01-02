//! What a phone or tablet needs beyond the desktop app (design 2027-01-01,
//! §6). What decides something is a plain function, tested on any platform;
//! the calls into iOS are in `ios`, compiled only there.

#[cfg(target_os = "ios")]
mod ios;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use studyanalyzer_core::config::NETWORK_ANSWER_WAIT;
use tauri::{AppHandle, Manager, Runtime};

use crate::state::lock;

/// Counts the commands that are running (an answer, a PICO, a download, and
/// every other one that takes a while): while there is any, the screen stays
/// on, and work still running when the app leaves the front is given iOS's
/// extra time to finish.
#[derive(Default)]
pub struct Awake(AtomicUsize);

impl Awake {
    /// Counts one more piece of work; true when it is the first.
    pub fn enter(&self) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst) == 0
    }

    /// Counts one piece of work less; true when it was the last. Never
    /// counts below none.
    pub fn leave(&self) -> bool {
        let mut count = self.0.load(Ordering::SeqCst);
        loop {
            if count == 0 {
                return false;
            }
            let less = count - 1;
            match self
                .0
                .compare_exchange_weak(count, less, Ordering::SeqCst, Ordering::SeqCst)
            {
                Ok(_) => return less == 0,
                Err(now) => count = now,
            }
        }
    }

    /// Whether any work is running. Only iOS asks.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    pub fn working(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

/// One piece of work counted in [`Awake`] until this is dropped, also when
/// the work panics.
#[must_use = "the device is kept awake only while this is held"]
pub struct AwakeGuard<R: Runtime> {
    /// The app whose counter this work is counted in.
    app: AppHandle<R>,
    /// Whether it was counted (not in a test's app without the counter).
    entered: bool,
}

/// Keeps the device awake until the guard is dropped: hold it for as long as
/// the work runs. Off iOS it only counts.
pub fn keep_awake<R: Runtime>(app: &AppHandle<R>) -> AwakeGuard<R> {
    let entered = match app.try_state::<Awake>() {
        Some(awake) => {
            if awake.enter() {
                awake_changed(app);
            }
            true
        }
        None => false,
    };
    AwakeGuard {
        app: app.clone(),
        entered,
    }
}

impl<R: Runtime> Drop for AwakeGuard<R> {
    /// Counts the work as ended.
    fn drop(&mut self) {
        if !self.entered {
            return;
        }
        if let Some(awake) = self.app.try_state::<Awake>() {
            if awake.leave() {
                awake_changed(&self.app);
            }
        }
    }
}

/// Tells iOS that work began or all of it ended. Does nothing off iOS.
fn awake_changed<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "ios")]
    ios::awake_changed(app);
    #[cfg(not(target_os = "ios"))]
    let _ = app;
}

/// What the network costs, once iOS has said: whether it is one iOS calls
/// expensive (mobile data, a personal hotspot).
pub struct NetworkCost {
    /// What iOS said last; none until it has.
    known: Mutex<Option<bool>>,
    /// Wakes those waiting for the first word.
    said: Condvar,
}

impl NetworkCost {
    /// Nothing known yet.
    pub const fn new() -> Self {
        NetworkCost {
            known: Mutex::new(None),
            said: Condvar::new(),
        }
    }

    /// Keeps what iOS says now; true when that is news. Only iOS says.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    pub fn set(&self, expensive: bool) -> bool {
        let news = lock(&self.known).replace(expensive) != Some(expensive);
        self.said.notify_all();
        news
    }

    /// Whether the network is expensive, waiting up to `wait` for iOS's
    /// first word. Still unknown then: true, the careful answer, and logged.
    pub fn expensive(&self, wait: Duration) -> bool {
        let (known, _) = self
            .said
            .wait_timeout_while(lock(&self.known), wait, |known| known.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        known.unwrap_or_else(|| {
            log::warn!("iOS has not said what the network costs; it is taken for mobile data");
            true
        })
    }
}

/// The cost of this device's network, kept current by iOS ([`start`]).
static NETWORK_COST: NetworkCost = NetworkCost::new();

/// Whether the device is on a network iOS calls expensive (mobile data, a
/// personal hotspot), on which a large download asks first or waits (design
/// 2027-01-01, §6). Always false off iOS. Just after launch it waits up to
/// [`NETWORK_ANSWER_WAIT`] for iOS's first word, so it is not for the main
/// thread.
pub fn network_is_expensive() -> bool {
    cfg!(target_os = "ios") && NETWORK_COST.expensive(NETWORK_ANSWER_WAIT)
}

/// Starts what iOS reports by itself: a memory warning unloads the search
/// model unless it is in use (it is loaded again when next needed), and the
/// network's cost is kept for [`network_is_expensive`]. Does nothing off
/// iOS.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "ios")]
    ios::start(app);
    #[cfg(not(target_os = "ios"))]
    let _ = app;
}

/// The app left the front, or came back to it. Leaving with work running
/// asks iOS for time to finish it; coming back gives that time up. Does
/// nothing off iOS.
pub fn focus_changed<R: Runtime>(app: &AppHandle<R>, focused: bool) {
    #[cfg(target_os = "ios")]
    ios::focus_changed(app, focused);
    #[cfg(not(target_os = "ios"))]
    let _ = (app, focused);
}

/// Makes the folder `dir` if it is missing and keeps it out of the device's
/// backups: for what can be downloaded again (the search model), so that it
/// does not fill the user's iCloud. A failure is logged, not fatal. Does
/// nothing off iOS.
pub fn keep_out_of_backup(dir: &Path) {
    #[cfg(target_os = "ios")]
    ios::keep_out_of_backup(dir);
    #[cfg(not(target_os = "ios"))]
    let _ = dir;
}

/// Lets the page fill the whole screen, under the notch and the home bar,
/// which the page then keeps clear of by itself (`app.css`). Without it iOS
/// lays the page out shorter than the screen by both, and leaves a blank
/// strip at the bottom. A failure is logged. Does nothing off iOS.
pub fn fill_screen<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "ios")]
    ios::fill_screen(app);
    #[cfg(not(target_os = "ios"))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::Manager;

    /// Of two pieces of work the first to end leaves the device awake; the
    /// second is the last, and says so.
    #[test]
    fn awake_lasts_until_the_last_work_ends() {
        let awake = Awake::default();
        assert!(!awake.working());
        assert!(awake.enter(), "the first");
        assert!(!awake.enter(), "not the first");
        assert!(!awake.leave(), "one still runs");
        assert!(awake.working());
        assert!(awake.leave(), "the last");
        assert!(!awake.working());
    }

    /// Leaving more often than entering (a bug) does not count below none,
    /// which would keep the device awake for good.
    #[test]
    fn leaving_without_work_counts_nothing() {
        let awake = Awake::default();
        assert!(!awake.leave());
        assert!(!awake.working());
        assert!(awake.enter());
    }

    /// Work counts while its guard lives, and work that panics counts no
    /// longer either.
    #[test]
    fn a_guard_dropped_by_a_panic_leaves_no_work() {
        let app = tauri::test::mock_app();
        app.manage(Awake::default());
        let handle = app.handle().clone();
        let guard = keep_awake(&handle);
        assert!(app.state::<Awake>().working());
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _second = keep_awake(&handle);
            panic!("the work went wrong");
        }));
        assert!(panicked.is_err());
        assert!(app.state::<Awake>().working(), "the first still runs");
        drop(guard);
        assert!(!app.state::<Awake>().working());
    }

    /// What iOS said last is the answer, at once.
    #[test]
    fn network_cost_answers_what_was_said_last() {
        let cost = NetworkCost::new();
        assert!(cost.set(false), "news");
        let asked = std::time::Instant::now();
        assert!(!cost.expensive(Duration::from_secs(600)));
        assert!(
            asked.elapsed() < Duration::from_secs(300),
            "it did not wait"
        );
        assert!(!cost.set(false), "the same again is no news");
        assert!(cost.set(true));
        assert!(cost.expensive(Duration::ZERO));
        assert!(cost.set(false));
        assert!(!cost.expensive(Duration::ZERO));
    }

    /// Until iOS has said, the network counts as expensive, after the wait.
    #[test]
    fn an_unknown_network_counts_as_expensive() {
        let cost = NetworkCost::new();
        assert!(cost.expensive(Duration::from_millis(10)));
    }

    /// An answer that comes during the wait is taken, and ends it.
    #[test]
    fn an_answer_during_the_wait_is_taken() {
        let cost = NetworkCost::new();
        std::thread::scope(|t| {
            t.spawn(|| {
                std::thread::sleep(Duration::from_millis(20));
                cost.set(false);
            });
            let asked = std::time::Instant::now();
            assert!(!cost.expensive(Duration::from_secs(600)));
            assert!(asked.elapsed() < Duration::from_secs(300));
        });
    }

    /// Off iOS no network is expensive.
    #[cfg(not(target_os = "ios"))]
    #[test]
    fn no_network_is_expensive_off_ios() {
        assert!(!network_is_expensive());
    }

    /// Without the counter (a test's bare app) a guard does nothing.
    #[test]
    fn a_guard_without_the_counter_does_nothing() {
        let app = tauri::test::mock_app();
        drop(keep_awake(app.handle()));
    }
}
