//! The debug window: a second, small window over the others, which the footer's button opens and closes.

use std::rc::Rc;

use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, Pixels, PlatformDisplay, Render, Size,
    Task, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle,
    WindowKind, WindowOptions, point, px,
};

use super::chrome;
use crate::pages::debug::{DebugActions, DebugState, DebugView, debug_window_size};

/// How far the window stands from the bottom right corner of the screen's usable area, as the draft's `right-6
/// bottom-6`.
const MARGIN: f32 = 24.;

/// The debug window's root view. The core gives it no computers and no facts yet, so it draws its empty state.
pub(crate) struct DebugWindow;

impl Render for DebugWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let actions = DebugActions {
            on_close: Box::new(|_, window, _| window.remove_window()),
        };
        DebugView::new(DebugState::default(), actions)
    }
}

/// The window has no system frame, like the desk window, and floats over the others without taking the keyboard focus:
/// the footer's button, which opened it, keeps it. It starts at the bottom right of `display`.
fn debug_window_options(display: Option<Rc<dyn PlatformDisplay>>, cx: &App) -> WindowOptions {
    let size = debug_window_size(&DebugState::default());
    let bounds = match display {
        Some(display) => bottom_right(display.visible_bounds(), size),
        None => Bounds::centered(None, size, cx),
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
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

/// Opens the debug window on `display`, which is where the desk window is. The task ends when the window is open;
/// dropping it before then cancels the opening.
pub(crate) fn open_debug(
    display: Option<Rc<dyn PlatformDisplay>>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DebugWindow>>> {
    let options = debug_window_options(display, cx);
    cx.open_window(options, |window, cx| {
        chrome::floating(window);
        cx.new(|_| DebugWindow)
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
