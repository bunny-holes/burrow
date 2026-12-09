//! Window chrome GPUI does not expose. On macOS every GPUI window gets a titled frame, even without a title bar, and
//! AppKit draws that frame with rounded corners and a hairline. Burrow's windows want their own chamfered edge instead.
use gpui::Window;

#[cfg(target_os = "macos")]
const MINIATURIZABLE: usize = 1 << 2;
#[cfg(target_os = "macos")]
const RESIZABLE: usize = 1 << 3;
#[cfg(target_os = "macos")]
const NON_ACTIVATING_PANEL: usize = 1 << 7;

/// Strips the system frame from a popup window, keeping its shadow, so the plate drawn inside is the whole shape.
pub fn borderless(window: &Window) {
    #[cfg(target_os = "macos")]
    set_style(window, NON_ACTIVATING_PANEL);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// The same for the main window, which still minimises and resizes.
pub fn frameless(window: &Window) {
    #[cfg(target_os = "macos")]
    set_style(window, MINIATURIZABLE | RESIZABLE);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Sets the style mask without the titled bit (borderless is 0), and keeps the shadow, which follows the drawn shape.
#[cfg(target_os = "macos")]
fn set_style(window: &Window, mask: usize) {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    let view = appkit.ns_view.as_ptr() as *mut AnyObject;
    unsafe {
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let _: () = msg_send![ns_window, setStyleMask: mask];
        let _: () = msg_send![ns_window, setHasShadow: Bool::YES];
    }
}
