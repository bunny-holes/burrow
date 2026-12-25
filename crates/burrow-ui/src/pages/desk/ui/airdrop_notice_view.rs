use saseon::a11y::static_text;
use saseon::button::Button;
use saseon::label::Label;
use saseon::theme::{SANS, Theme};
use saseon::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window,
    div, px,
};

const TITLE: &str = "AirDrop is on";
const HELP: &str = "On Wi-Fi, AirDrop can make the pointer stutter on the other computer. Turn AirDrop off while using Burrow.";

/// Says that `AirDrop` slows the connection over Wi-Fi, with a button to `AirDrop`'s pane of System Settings. Burrow
/// never changes the setting itself.
#[derive(IntoElement)]
pub(crate) struct AirDropNoticeView<F: Fn(&ClickEvent, &mut Window, &mut App) + 'static> {
    pub(crate) open: F,
}

impl<F: Fn(&ClickEvent, &mut Window, &mut App) + 'static> RenderOnce for AirDropNoticeView<F> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .debug_selector(|| "airdrop-notice".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(cx.global::<Theme>().ink())
            .child(static_text("airdrop-heading", TITLE, Label::title(TITLE)))
            .child(static_text(
                "airdrop-help",
                HELP,
                div().font_family(SANS).child(HELP),
            ))
            .child(
                Button::new("open-airdrop-settings")
                    .label("Open AirDrop & Handoff")
                    .on_click(self.open),
            )
    }
}
