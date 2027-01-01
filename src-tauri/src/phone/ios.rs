//! The calls into iOS (UIKit through `objc2`), for [`super`].

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_ui_kit::{UIScrollView, UIScrollViewContentInsetAdjustmentBehavior};
use tauri::{AppHandle, Manager, Runtime};

use crate::MAIN_WINDOW;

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
