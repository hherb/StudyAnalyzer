//! What a phone or tablet needs beyond the desktop app (design 2027-01-01,
//! §6). What decides something is a plain function, tested on any platform;
//! the calls into iOS are in `ios`, compiled only there.

#[cfg(target_os = "ios")]
mod ios;

use tauri::{AppHandle, Runtime};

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
