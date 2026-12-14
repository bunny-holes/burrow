//! What saseon's `window::open` does not do yet for the debug and pointer windows: keep them shown while another app is
//! in front. GPUI makes a floating or pop-up window an `AppKit` panel, and a panel hides when its app is no longer the
//! one in front; the debug window is there to be read beside that app, and the pointer window is on the computer the
//! pointer went to, where another app is always in front. When saseon's `window::open` can keep such a window shown,
//! this file goes.

use gpui::{App, Window};

/// Keeps the window shown when the app is no longer the one in front. Only macOS hides a floating window then.
///
/// Called while the window is built, it does its work once GPUI has finished opening the window.
pub(super) fn stays_when_app_leaves(window: &Window, cx: &mut App) {
    #[cfg(target_os = "macos")]
    macos::stays_once_open(window, cx);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, cx);
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "AppKit has no safe way to keep a panel shown when its app leaves"
)]
mod macos {
    use gpui::{App, AppContext as _, AsyncApp, Window};
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// Changes the window in a task of its own, outside the update that builds it, as saseon changes its frame.
    pub(super) fn stays_once_open(window: &Window, cx: &mut App) {
        let window = window.window_handle();
        cx.spawn(async move |cx: &mut AsyncApp| {
            // The window may have closed before the task ran, and the test platform's windows have no AppKit view.
            if let Ok(Some(native)) = cx.update_window(window, |_, window, _| native_window(window))
            {
                // SAFETY: `native` is a live NSWindow, kept alive by its `Retained`, and `setHidesOnDeactivate:` takes
                // a BOOL, which is what is sent. GPUI's foreground tasks run on the main thread, which AppKit needs.
                unsafe {
                    let _: () = msg_send![&*native, setHidesOnDeactivate: Bool::NO];
                }
            }
        })
        .detach();
    }

    /// The `AppKit` window behind a GPUI window.
    fn native_window(window: &Window) -> Option<Retained<AnyObject>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return None;
        };
        // SAFETY: GPUI gives the NSView of a live window through the handle, and `handle` borrows `window`, so the
        // view is alive here; retaining it keeps it alive while its window is asked for.
        let view = unsafe { Retained::retain(appkit.ns_view.cast::<AnyObject>().as_ptr()) }?;
        // SAFETY: `window` is a message every NSView answers with its NSWindow, or nil, and GPUI runs the code that
        // updates a window on the main thread, which AppKit needs.
        unsafe { msg_send![&*view, window] }
    }
}
