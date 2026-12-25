//! What stands in the desk's place when it cannot be shown: why, and Close. The draft has no such window; it takes the
//! type and the room of its dialogs.

use crate::shared::callback::Callback;
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::theme::{DISPLAY, SANS, Theme};
use saseon::{
    App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

const TITLE: &str = "Burrow cannot show the desk";

const BODY_PADDING: f32 = 20.;
const TITLE_SIZE: f32 = 20.;
const TITLE_LINE_HEIGHT: f32 = 25.;
const WHY_TOP: f32 = 8.;
const WHY_SIZE: f32 = 14.;
const WHY_LINE_HEIGHT: f32 = 21.;
const FOOTER_PADDING: f32 = 12.;

#[derive(IntoElement)]
pub(crate) struct NoDeskView {
    why: SharedString,
    on_close: Callback<ClickEvent>,
}

impl NoDeskView {
    pub(crate) fn new(why: SharedString, on_close: Callback<ClickEvent>) -> Self {
        Self { why, on_close }
    }
}

impl RenderOnce for NoDeskView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let on_close = self.on_close;
        div()
            .debug_selector(|| "no-desk".to_owned())
            .size_full()
            .flex()
            .flex_col()
            .text_color(theme.ink())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(BODY_PADDING))
                    .child(
                        div()
                            .id("no-desk-title")
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(TITLE)
                            .debug_selector(|| "no-desk-title".to_owned())
                            .font_family(DISPLAY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(TITLE_SIZE))
                            .line_height(px(TITLE_LINE_HEIGHT))
                            .child(TITLE),
                    )
                    .child(static_text(
                        "no-desk-why",
                        self.why.clone(),
                        div()
                            .debug_selector(|| "no-desk-why".to_owned())
                            .mt(px(WHY_TOP))
                            .font_family(SANS)
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(WHY_SIZE))
                            .line_height(px(WHY_LINE_HEIGHT))
                            .text_color(theme.muted())
                            .child(self.why),
                    )),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .p(px(FOOTER_PADDING))
                    .border_t_1()
                    .border_color(theme.hair())
                    .child(
                        Button::new("no-desk-close")
                            .label("Close")
                            .primary()
                            .autofocus()
                            .on_click(move |event, window, cx| on_close(event, window, cx)),
                    ),
            )
    }
}
