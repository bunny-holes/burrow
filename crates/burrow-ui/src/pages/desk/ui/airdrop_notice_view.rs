use saseon::button::Button;
use saseon::{
    ActiveTheme as _, App, ClickEvent, IntoElement, ParentElement as _, RenderOnce, Window,
};

use super::told::told;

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
        told(
            "airdrop-notice",
            ("airdrop-heading", TITLE),
            ("airdrop-help", HELP),
            cx.theme(),
        )
        .child(
            Button::new("open-airdrop-settings")
                .label("Open AirDrop & Handoff")
                .on_click(self.open),
        )
    }
}
