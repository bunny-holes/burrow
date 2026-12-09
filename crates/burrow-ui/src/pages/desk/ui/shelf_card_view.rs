use burrow_domain::{ComputerId, Os};
use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, new_ring, plate};
use crate::shared::theme::{DISPLAY, Theme};

#[derive(Clone, PartialEq, Debug)]
pub(in crate::pages::desk) struct ShelfCardState {
    pub(in crate::pages::desk) id: ComputerId,
    pub(in crate::pages::desk) name: SharedString,
    pub(in crate::pages::desk) os: Os,
}

/// A computer heard nearby, waiting on the shelf.
#[derive(IntoElement)]
pub(super) struct ShelfCardView {
    state: ShelfCardState,
}

impl ShelfCardView {
    pub(super) fn new(state: ShelfCardState) -> Self {
        Self { state }
    }
}

impl RenderOnce for ShelfCardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ShelfCardState { id, name, os } = self.state;
        // What the draft says to a screen reader: the name, the system, and that it waits to be placed.
        let label = SharedString::from(format!("{name}, {}, waiting", os_name(os)));
        let key = SharedString::from(format!("shelf-card-{}", id.as_str()));
        div()
            .id(key.clone())
            .relative()
            .w(px(144.))
            .h(px(82.))
            .flex_none()
            .debug_selector(|| key.to_string())
            .aria_label(label)
            .child(plate(
                Cut::top_right(11.),
                Some(theme.panel),
                Some(theme.accent),
            ))
            .child(
                svg()
                    .path(os_icon(os).path())
                    .absolute()
                    .top(px(6.))
                    .left(px(8.))
                    .size(px(14.))
                    .flex_none()
                    .text_color(theme.ink.opacity(0.8)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .right(px(6.))
                    .child(new_ring(14., theme.accent)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(theme.ink)
                    .font_family(DISPLAY)
                    .text_size(px(17.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .line_height(px(18.7))
                    .child(name),
            )
    }
}

// The draft draws the four panes for every system but macOS, so Linux and the rest share the Windows glyph.
fn os_icon(os: Os) -> Icon {
    match os {
        Os::Mac => Icon::Mac,
        Os::Windows | Os::Linux | Os::Other => Icon::Windows,
    }
}

fn os_name(os: Os) -> &'static str {
    match os {
        Os::Mac => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
        Os::Other => "another system",
    }
}
