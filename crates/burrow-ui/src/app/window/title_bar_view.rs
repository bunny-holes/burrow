//! Burrow's logo and name on the desk window's title bar.

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window,
    div,
};
use saseon::a11y::static_text;
use saseon::callback::Callback;
use saseon::text::micro;
use saseon::theme::Theme;
use saseon::ui::window_bar::WindowBar;

use crate::shared::logo::logo;

const LOGO_SIZE: f32 = 20.;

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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let bar = WindowBar::new(self.on_close);
        // The strip reads the window and draws the sign that restores by itself; the names are Burrow's words.
        let bar = if !cfg!(target_os = "macos") && window.is_maximized() {
            bar.labels("Close", "Minimize", "Restore")
        } else {
            bar
        };
        bar.child(
            div()
                .debug_selector(|| "title-bar-logo".to_owned())
                .child(logo(LOGO_SIZE, theme)),
        )
        .child(static_text(
            "title-bar-name",
            "Burrow",
            micro("BURROW").text_color(theme.ink),
        ))
    }
}
