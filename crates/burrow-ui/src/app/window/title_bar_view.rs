//! The title bar of the desk window: its own three controls and the handle that moves it, since the window has no
//! system frame.

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use saseon::a11y::static_text;
use saseon::callback::Callback;
use saseon::text::micro;
use saseon::theme::Theme;

use crate::shared::logo::logo;

const HEIGHT: f32 = 40.;
const BUTTON_SIZE: f32 = 14.;
const DOT_SIZE: f32 = 5.;
const LOGO_SIZE: f32 = 20.;

/// The line along the top of the window: Close, Minimize and Zoom from the left, then the handle that drags the window,
/// with the logo and the name on it.
/// Minimize and Zoom are the window's own business, so the View does them itself; Close goes to the caller.
#[derive(IntoElement)]
pub(crate) struct TitleBarView {
    on_close: Callback<ClickEvent>,
}

impl TitleBarView {
    pub(crate) fn new(on_close: Callback<ClickEvent>) -> Self {
        Self { on_close }
    }
}

impl RenderOnce for TitleBarView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let on_close = self.on_close;
        div()
            .flex()
            .items_center()
            .h(px(HEIGHT))
            .gap(px(16.))
            .pl(px(20.))
            // The draft's `pr-14`: the handle stops short of the cut top right corner.
            .pr(px(56.))
            .border_b_1()
            .border_color(theme.hair)
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        control("close", "Close", theme)
                            .child(div().size(px(DOT_SIZE)).rounded_full().bg(theme.accent))
                            .on_click(move |event, window, cx| on_close(event, window, cx)),
                    )
                    .child(
                        control("minimize", "Minimize", theme)
                            .on_click(|_, window, _| window.minimize_window()),
                    )
                    .child(
                        control("zoom", "Zoom", theme)
                            .on_click(|_, window, _| window.zoom_window()),
                    ),
            )
            // The rest of the bar is the handle: pressing it starts moving the window.
            .child(
                div()
                    .id("title-bar-handle")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(
                        div()
                            .debug_selector(|| "title-bar-logo".to_owned())
                            .child(logo(LOGO_SIZE, &theme)),
                    )
                    .child(static_text(
                        "title-bar-name",
                        "Burrow",
                        micro("BURROW").text_color(theme.ink),
                    )),
            )
    }
}

/// One of the window's controls: a small ring that fills a step under the pointer.
fn control(name: &'static str, label: &'static str, theme: Theme) -> gpui::Stateful<gpui::Div> {
    div()
        .id(name)
        .debug_selector(|| format!("title-bar-{name}"))
        .role(Role::Button)
        .aria_label(label)
        .size(px(BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(theme.ink)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.panel2))
}
