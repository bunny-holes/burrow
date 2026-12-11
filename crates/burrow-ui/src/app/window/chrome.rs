//! The window frame GPUI does not let go of. On macOS every GPUI window gets a titled frame, even without a title bar, and
//! `AppKit` draws that frame with rounded corners and a hairline. Burrow draws its own cut-corner edge instead, on the
//! desk window and on the debug window.
//!
//! The frame comes off only once GPUI has finished opening the window. A new style mask makes `AppKit` resize GPUI's view
//! on the spot, and the view tells GPUI by borrowing its `App`, which GPUI still holds while `open_window` builds the
//! window: the borrow failed, GPUI logged an error and never heard of the resize. So on macOS a window opens hidden, its
//! frame comes off in a task of its own, when GPUI holds nothing, and then it is shown. GPUI defers its own `AppKit` calls
//! that call back the same way (`resize`, `activate`).

use gpui::{App, Window};

/// Whether GPUI shows a window as it opens. On macOS the window is shown here instead, once its frame is off, so it is
/// never seen with the system's frame.
pub(super) const SHOWN_AS_IT_OPENS: bool = cfg!(not(target_os = "macos"));

/// Takes the system frame off the window, which still minimises and resizes, and keeps its shadow, which follows the
/// shape the app draws; then shows it with the keyboard focus. Only macOS has a frame to take off; elsewhere the window
/// options already say so.
///
/// Called while the window is built, it does its work once GPUI has finished opening the window.
pub(super) fn frameless(window: &Window, cx: &mut App) {
    #[cfg(target_os = "macos")]
    macos::restyle_once_open(
        window,
        cx,
        macos::Style {
            mask: macos::MINIATURIZABLE | macos::RESIZABLE,
            when_app_leaves: macos::WhenAppLeaves::Default,
            shown: macos::Shown::WithFocus,
        },
    );
    #[cfg(not(target_os = "macos"))]
    let _ = (window, cx);
}

/// Takes the system frame off a small window that floats over the others, which neither minimises nor resizes, and
/// keeps its shadow; then shows it, leaving the keyboard focus where it was. GPUI makes it a panel, and a panel hides
/// while another app is in front; this one stays, since it is there to be read beside that app.
///
/// Called while the window is built, it does its work once GPUI has finished opening the window.
pub(super) fn floating(window: &Window, cx: &mut App) {
    #[cfg(target_os = "macos")]
    macos::restyle_once_open(
        window,
        cx,
        macos::Style {
            mask: 0,
            when_app_leaves: macos::WhenAppLeaves::Stays,
            shown: macos::Shown::LeavingFocus,
        },
    );
    #[cfg(not(target_os = "macos"))]
    let _ = (window, cx);
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "AppKit has no safe way to change a window's style mask"
)]
mod macos {
    use std::ptr;

    use gpui::{App, AppContext as _, AsyncApp, Window};
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// `NSWindowStyleMask` bits. The titled bit is left out on purpose: that is what takes the system frame off.
    pub(super) const MINIATURIZABLE: usize = 1 << 2;
    pub(super) const RESIZABLE: usize = 1 << 3;

    /// What a window does when the app is no longer the one in front.
    #[derive(Clone, Copy)]
    pub(super) enum WhenAppLeaves {
        /// `AppKit`'s own choice for the window, which GPUI leaves alone.
        Default,
        /// The window stays where it is.
        Stays,
    }

    /// How the window comes forward once its frame is off: what GPUI would have done with `show` and `focus`.
    #[derive(Clone, Copy)]
    pub(super) enum Shown {
        WithFocus,
        LeavingFocus,
    }

    #[derive(Clone, Copy)]
    pub(super) struct Style {
        pub(super) mask: usize,
        pub(super) when_app_leaves: WhenAppLeaves,
        pub(super) shown: Shown,
    }

    /// Restyles the window in a task of its own: the update that builds the window holds GPUI's `App` until it is over,
    /// and the task runs after it.
    pub(super) fn restyle_once_open(window: &Window, cx: &mut App, style: Style) {
        let window = window.window_handle();
        cx.spawn(async move |cx: &mut AsyncApp| {
            // The window may have closed before the task ran; then there is nothing to show.
            if let Ok(Some(native)) = cx.update_window(window, |_, window, _| Native::of(window)) {
                native.restyle(style);
            }
        })
        .detach();
    }

    /// The `AppKit` window behind a GPUI window and GPUI's view in it, kept so they can be changed outside GPUI's update.
    struct Native {
        window: Retained<AnyObject>,
        view: Retained<AnyObject>,
    }

    impl Native {
        fn of(window: &Window) -> Option<Self> {
            let handle = HasWindowHandle::window_handle(window).ok()?;
            // The test platform's windows have no AppKit view.
            let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
                return None;
            };
            // SAFETY: GPUI gives the NSView of a live window through the handle, and `handle` borrows `window`, so the
            // view is alive here; retaining it keeps it alive for as long as `Native` is.
            let view = unsafe { Retained::retain(appkit.ns_view.cast::<AnyObject>().as_ptr()) }?;
            // SAFETY: `window` is a message every NSView answers with its NSWindow, or nil, and GPUI runs the code that
            // updates a window on the main thread, which AppKit needs.
            let window: Option<Retained<AnyObject>> = unsafe { msg_send![&*view, window] };
            Some(Self {
                window: window?,
                view,
            })
        }

        /// Called outside GPUI's update: `AppKit` tells GPUI of the resize the new style mask makes before `setStyleMask:`
        /// returns, and of the focus before `makeKeyAndOrderFront:` does.
        fn restyle(&self, style: Style) {
            let window = &*self.window;
            let view = &*self.view;
            // SAFETY: `window` is the NSWindow of `view`, and both are kept alive by their `Retained`. `setStyleMask:`
            // takes an NSUInteger (`usize`), `setHasShadow:`, `setHidesOnDeactivate:` and `setNeedsDisplay:` a BOOL,
            // `makeFirstResponder:` an NSResponder, which every NSView is, and `makeKeyAndOrderFront:` and `orderFront:`
            // a sender, which may be nil; these are the types sent. GPUI's foreground tasks run on the main thread, which
            // AppKit needs.
            unsafe {
                let _: () = msg_send![window, setStyleMask: style.mask];
                let _: () = msg_send![window, setHasShadow: Bool::YES];
                if matches!(style.when_app_leaves, WhenAppLeaves::Stays) {
                    let _: () = msg_send![window, setHidesOnDeactivate: Bool::NO];
                }
                // The new style mask gives the window a new frame view, and AppKit makes the window its own first
                // responder. Then a key press reaches GPUI only as a key equivalent and its release not at all, so Enter
                // and Space on a focused element do nothing. GPUI's view takes the keys back.
                let _: Bool = msg_send![window, makeFirstResponder: view];
                // As GPUI does when it brings a hidden window forward: the view draws as the window appears.
                let _: () = msg_send![view, setNeedsDisplay: Bool::YES];
                match style.shown {
                    Shown::WithFocus => {
                        let _: () =
                            msg_send![window, makeKeyAndOrderFront: ptr::null_mut::<AnyObject>()];
                    }
                    Shown::LeavingFocus => {
                        let _: () = msg_send![window, orderFront: ptr::null_mut::<AnyObject>()];
                    }
                }
            }
        }
    }
}
