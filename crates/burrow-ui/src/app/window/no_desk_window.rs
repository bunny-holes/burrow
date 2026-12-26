//! The window that says why there is no desk: it opens in the desk window's place, and Burrow ends when it closes.

use saseon::Theme;
use saseon::keys::Cancel;
use saseon::{
    AnyWindowHandle, App, AppContext as _, Bounds, ClickEvent, Context, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Pixels, Render, SharedString, Size, Styled as _,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};

use crate::app::theme;
use crate::app::window::NoDeskView;

/// Room for the longest reason, with saseon's strip above it.
const NO_DESK_SIZE: Size<Pixels> = size(px(NO_DESK_WIDTH), px(260.));
pub(crate) const NO_DESK_WIDTH: f32 = 460.;

struct NoDeskWindow {
    why: SharedString,
}

impl Render for NoDeskWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_action(|_: &Cancel, window, _| window.remove_window())
            .child(NoDeskView::new(
                self.why.clone(),
                Box::new(|_: &ClickEvent, window, _| window.remove_window()),
            ))
    }
}

/// Opens the window that says `why` the desk cannot be shown, closes every other window of the app once it stands, and
/// quits the app when it closes.
pub fn open_no_desk(cx: &mut App, why: impl Into<SharedString>) {
    let why = why.into();
    saseon::init(cx);
    cx.bind_keys([KeyBinding::new("escape", Cancel, None)]);
    let others = cx.windows();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            NO_DESK_SIZE,
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("Burrow".into()),
            ..TitlebarOptions::default()
        }),
        is_resizable: false,
        is_minimizable: false,
        ..WindowOptions::default()
    };
    let opening = saseon::open_window(options, cx, |window, cx| {
        Theme::sync_system_appearance(theme::SCHEME, None, window, cx);
        cx.new(|cx| {
            cx.on_release(|_, cx| cx.quit()).detach();
            NoDeskWindow { why }
        })
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => close(&others, cx),
            // With no window to say it in, the log, which the bin wrote, is all there is.
            Err(_) => cx.quit(),
        });
    })
    .detach();
}

fn close(windows: &[AnyWindowHandle], cx: &mut App) {
    for window in windows {
        // One that is closed already needs no closing.
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
}
