//! Reduced motion: the only place that reads the system's setting, since GPUI does not.

use gpui::{Context, Window};

/// Sets GPUI's reduced motion from the system's setting now, and reads it again each time the window becomes active:
/// the setting is changed in another app, so coming back to this one is when it may have changed.
pub(crate) fn follow_reduced_motion<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    // A test sets reduced motion itself: the developer's own setting would change what it sees.
    if cfg!(not(test)) {
        follow(window, cx, system_reduces_motion);
    }
}

fn follow<V: 'static>(window: &mut Window, cx: &mut Context<V>, read: impl Fn() -> bool + 'static) {
    cx.set_reduce_motion(read());
    cx.observe_window_activation(window, move |_, window, cx| {
        if window.is_window_active() {
            cx.set_reduce_motion(read());
        }
    })
    .detach();
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "AppKit's setting has no safe binding in a crate this app already depends on"
)]
fn system_reduces_motion() -> bool {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};

    // SAFETY: `NSWorkspace` is an AppKit class, which GPUI has loaded, and `sharedWorkspace` takes no arguments and
    // returns the shared instance.
    let workspace: Retained<AnyObject> =
        unsafe { msg_send![objc2::class!(NSWorkspace), sharedWorkspace] };
    // SAFETY: `accessibilityDisplayShouldReduceMotion` takes no arguments and returns a `BOOL`, which `Bool` is.
    let reduces: Bool = unsafe { msg_send![&*workspace, accessibilityDisplayShouldReduceMotion] };
    reduces.as_bool()
}

#[cfg(target_os = "windows")]
#[expect(
    unsafe_code,
    reason = "the Win32 call has no safe wrapper that takes an output pointer"
)]
fn system_reduces_motion() -> bool {
    use std::ptr;

    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::BOOL;

    let mut animations = BOOL(1);
    // SAFETY: `SPI_GETCLIENTAREAANIMATION` writes one `BOOL` through the pointer, which is to `animations`, alive and
    // writable for the whole call; `uiparam` is unused by this action and the flags ask for no update.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(ptr::from_mut(&mut animations).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    // When the OS cannot say, the motion stays as it is.
    read.is_ok() && !animations.as_bool()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn system_reduces_motion() -> bool {
    // Not read here yet, so the motion stays as it is.
    false
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{
        AppContext, IntoElement, Render, TestAppContext, VisualTestContext, WindowOptions, div,
    };

    use super::*;

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// A window that follows a setting the test holds, and counts the times it is read.
    struct Setting {
        reduces: Rc<Cell<bool>>,
        reads: Rc<Cell<u32>>,
    }

    impl Setting {
        fn new(reduces: bool) -> Self {
            Self {
                reduces: Rc::new(Cell::new(reduces)),
                reads: Rc::new(Cell::new(0)),
            }
        }

        fn open_window(&self, cx: &mut TestAppContext) -> VisualTestContext {
            let reduces = Rc::clone(&self.reduces);
            let reads = Rc::clone(&self.reads);
            cx.update(|cx| {
                cx.open_window(WindowOptions::default(), |window, cx| {
                    cx.new(|cx| {
                        follow(window, cx, move || {
                            reads.set(reads.get() + 1);
                            reduces.get()
                        });
                        Blank
                    })
                })
                .detach();
            });
            cx.run_until_parked();
            let handle = cx.windows()[0]
                .downcast::<Blank>()
                .expect("the window shows the blank view");
            VisualTestContext::from_window(handle.into(), cx)
        }
    }

    #[gpui::test]
    fn the_setting_is_read_when_the_window_opens(cx: &mut TestAppContext) {
        let setting = Setting::new(true);
        let _window = setting.open_window(cx);
        assert!(cx.update(|cx| cx.reduce_motion()));
    }

    #[gpui::test]
    fn it_is_read_again_when_the_window_becomes_active(cx: &mut TestAppContext) {
        let setting = Setting::new(false);
        let mut window = setting.open_window(cx);
        assert!(!cx.update(|cx| cx.reduce_motion()));

        window.deactivate_window();
        setting.reduces.set(true);
        window.update(|window, _| window.activate_window());
        cx.run_until_parked();

        assert!(cx.update(|cx| cx.reduce_motion()));
    }

    #[gpui::test]
    fn going_inactive_does_not_read_it(cx: &mut TestAppContext) {
        let setting = Setting::new(false);
        let mut window = setting.open_window(cx);
        assert_eq!(setting.reads.get(), 1, "read once, on opening");

        window.deactivate_window();

        assert_eq!(setting.reads.get(), 1);
    }

    #[test]
    #[ignore = "asks the OS"]
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn the_system_setting_can_be_read() {
        let _ = system_reduces_motion();
    }
}
