//! The window frame GPUI does not let go of. On macOS every GPUI window gets a titled frame, even without a title bar, and
//! `AppKit` draws that frame with rounded corners and a hairline. Burrow draws its own cut-corner edge instead, on the
//! desk window and on the debug window.

use gpui::Window;

/// `NSWindowStyleMask` bits. The titled bit is left out on purpose: that is what takes the system frame off.
#[cfg(target_os = "macos")]
const MINIATURIZABLE: usize = 1 << 2;
#[cfg(target_os = "macos")]
const RESIZABLE: usize = 1 << 3;

/// What a window does when the app is no longer the one in front.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
enum WhenAppLeaves {
    /// `AppKit`'s own choice for the window, which GPUI leaves alone.
    Default,
    /// The window stays where it is.
    Stays,
}

/// Takes the system frame off the window, which still minimises and resizes, and keeps its shadow, which follows the
/// shape the app draws. Only macOS has a frame to take off; elsewhere the window options already say so.
pub(super) fn frameless(window: &Window) {
    #[cfg(target_os = "macos")]
    set_style(window, MINIATURIZABLE | RESIZABLE, WhenAppLeaves::Default);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Takes the system frame off a small window that floats over the others, which neither minimises nor resizes, and
/// keeps its shadow. GPUI makes it a panel, and a panel hides while another app is in front; this one stays, since it
/// is there to be read beside that app.
pub(super) fn floating(window: &Window) {
    #[cfg(target_os = "macos")]
    set_style(window, 0, WhenAppLeaves::Stays);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "AppKit has no safe way to change a window's style mask"
)]
fn set_style(window: &Window, mask: usize, when_app_leaves: WhenAppLeaves) {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        // The test platform's windows have no AppKit view.
        return;
    };
    // SAFETY: GPUI gives the NSView of a live window through the handle, and `handle` borrows `window`, so the view
    // outlives this function. `window` is a message every NSView answers, and GPUI calls the code that opens a window
    // on the main thread, which AppKit needs for the calls below.
    let ns_window: Option<Retained<AnyObject>> =
        unsafe { msg_send![appkit.ns_view.cast::<AnyObject>().as_ptr(), window] };
    let Some(ns_window) = ns_window else {
        return;
    };
    let gpui_view = appkit.ns_view.cast::<AnyObject>().as_ptr();
    // SAFETY: `ns_window` is the NSWindow of that view, kept alive by the `Retained`. `setStyleMask:` takes an
    // NSUInteger (`usize`), `setHasShadow:` and `setHidesOnDeactivate:` a BOOL and `makeFirstResponder:` an
    // NSResponder, which every NSView is; these are the types sent, and all are sent from the main thread.
    unsafe {
        let _: () = msg_send![&*ns_window, setStyleMask: mask];
        let _: () = msg_send![&*ns_window, setHasShadow: Bool::YES];
        if matches!(when_app_leaves, WhenAppLeaves::Stays) {
            let _: () = msg_send![&*ns_window, setHidesOnDeactivate: Bool::NO];
        }
        // The new style mask gives the window a new frame view, and AppKit makes the window its own first responder.
        // Then a key press reaches GPUI only as a key equivalent and its release not at all, so Enter and Space on a
        // focused element do nothing. GPUI's view takes the keys back.
        let _: Bool = msg_send![&*ns_window, makeFirstResponder: gpui_view];
    }
}
