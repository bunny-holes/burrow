//! The debug window: a second, small window over the others, which the footer's button opens and closes.

use std::rc::Rc;

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, Pixels, PlatformDisplay, Render,
    Size, Subscription, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations,
    WindowHandle, WindowKind, WindowOptions, point, px,
};

use super::chrome;
use crate::pages::debug::DebugScreen;

/// How far the window stands from the bottom right corner of the screen's usable area, as the draft's `right-6
/// bottom-6`.
const MARGIN: f32 = 24.;

/// The debug window's root view: the screen, which the desk window's root keeps up to date whether this window is open or
/// not.
pub(crate) struct DebugWindow {
    screen: Entity<DebugScreen>,
    /// The window is as tall as its computers need, so it follows the screen when the desk gains or loses one.
    _resized: Subscription,
}

impl DebugWindow {
    fn new(screen: Entity<DebugScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The screen tells of every snapshot, and most leave the computers as they were.
        let mut size = screen.read(cx).window_size();
        let resized = cx.observe_in(&screen, window, move |_, screen, window, cx| {
            let wanted = screen.read(cx).window_size();
            if wanted != size {
                size = wanted;
                window.resize(wanted);
            }
        });
        Self {
            screen,
            _resized: resized,
        }
    }
}

impl Render for DebugWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.screen.clone()
    }
}

/// The window has no system frame, like the desk window, and floats over the others without taking the keyboard focus:
/// the footer's button, which opened it, keeps it. It starts at the bottom right of `display`.
fn debug_window_options(
    display: Option<Rc<dyn PlatformDisplay>>,
    size: Size<Pixels>,
    cx: &App,
) -> WindowOptions {
    let bounds = match display {
        Some(display) => bottom_right(display.visible_bounds(), size),
        None => Bounds::centered(None, size, cx),
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: chrome::SHOWN_AS_IT_OPENS,
        kind: WindowKind::Floating,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // The window's head calls `start_window_move` from its own handle, so the system must not claim the drag.
        app_owns_titlebar_drag: true,
        window_decorations: Some(WindowDecorations::Client),
        ..WindowOptions::default()
    }
}

/// Where a window of `size` stands in the bottom right corner of `area`, `MARGIN` from its edges.
fn bottom_right(area: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    Bounds {
        origin: point(
            area.right() - size.width - px(MARGIN),
            area.bottom() - size.height - px(MARGIN),
        ),
        size,
    }
}

/// Opens the debug window on `display`, which is where the desk window is, showing `screen`. The task ends when the window
/// is open; dropping it before then cancels the opening.
pub(crate) fn open_debug(
    display: Option<Rc<dyn PlatformDisplay>>,
    screen: Entity<DebugScreen>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DebugWindow>>> {
    let options = debug_window_options(display, screen.read(cx).window_size(), cx);
    cx.open_window(options, |window, cx| {
        chrome::floating(window, cx);
        cx.new(|cx| DebugWindow::new(screen, window, cx))
    })
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn the_window_stands_24px_inside_the_bottom_right() {
        let area = Bounds {
            origin: point(px(0.), px(25.)),
            size: size(px(1440.), px(875.)),
        };

        let window = bottom_right(area, size(px(320.), px(243.)));

        assert_eq!(window.origin, point(px(1096.), px(633.)));
        assert_eq!(window.size, size(px(320.), px(243.)));
    }
}
