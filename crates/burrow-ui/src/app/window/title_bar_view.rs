//! Burrow's logo and name on the desk window's title bar.

use saseon::a11y::static_text;
use saseon::label::Label;
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, ThemeStyled as _, TitleBar, Window, div,
};

use crate::shared::callback::Callback;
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // The strip reads the window and names its keys as the system does.
        TitleBar::new()
            .on_close_window(self.on_close)
            .child(
                div()
                    .debug_selector(|| "title-bar-logo".to_owned())
                    .child(logo(LOGO_SIZE, theme)),
            )
            .child(static_text(
                "title-bar-name",
                "Burrow",
                Label::micro("BURROW").tone(Tone::Ink, theme),
            ))
    }
}
