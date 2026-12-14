//! The pointer window: a small window over every other, of every app and on every space, while the mouse and keyboard
//! are away from their own computer. The desk window's root opens it when they go and closes it when they come back.

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, Pixels, Render, Size, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions, point, px,
};

use super::chrome;
use crate::pages::pointer::{POINTER_WINDOW_SIZE, PointerScreen};

/// How far the window stands from the top of the screen's usable area: clear of the menu bar and the window titles
/// under it, where it is seen at once.
const MARGIN: f32 = 24.;

/// The pointer window's root view: the screen, which the desk window's root keeps up to date.
pub(crate) struct PointerWindow {
    screen: Entity<PointerScreen>,
}

impl Render for PointerWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.screen.clone()
    }
}

/// Above every window, every app's, as GPUI's pop-up is: the system's own menus are the only thing over it. It has no
/// system frame, takes no keyboard focus as it opens, and stays when another app is in front, which it always is on the
/// computer the pointer went to. It starts at the top middle of the main screen.
fn pointer_window_options(cx: &App) -> WindowOptions {
    let bounds = cx.primary_display().map_or_else(
        || Bounds::centered(None, POINTER_WINDOW_SIZE, cx),
        |display| top_middle(display.visible_bounds(), POINTER_WINDOW_SIZE),
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: chrome::SHOWN_AS_IT_OPENS,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        app_owns_titlebar_drag: true,
        window_decorations: Some(WindowDecorations::Client),
        ..WindowOptions::default()
    }
}

/// Where a window of `size` stands at the top middle of `area`, `MARGIN` below its top.
fn top_middle(area: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    Bounds {
        origin: point(
            area.left() + (area.size.width - size.width) / 2.,
            area.top() + px(MARGIN),
        ),
        size,
    }
}

/// Opens the pointer window showing `screen`. The task ends when the window is open; dropping it before then cancels
/// the opening.
pub(crate) fn open_pointer(
    screen: Entity<PointerScreen>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<PointerWindow>>> {
    let options = pointer_window_options(cx);
    cx.open_window(options, |window, cx| {
        chrome::floating(window, cx);
        cx.new(|_| PointerWindow { screen })
    })
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn the_window_stands_in_the_middle_24px_under_the_top() {
        let area = Bounds {
            origin: point(px(0.), px(25.)),
            size: size(px(1440.), px(875.)),
        };

        let window = top_middle(area, size(px(280.), px(146.)));

        assert_eq!(window.origin, point(px(580.), px(49.)));
        assert_eq!(window.size, size(px(280.), px(146.)));
    }
}
