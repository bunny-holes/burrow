//! What a computer's card draws alike on the board and on the shelf: the cut corner, the icon row and the name.

use burrow_domain::Os;
use gpui::{Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div, px, svg};

use crate::pages::desk::lib::os_icon;
use crate::shared::assets::Icon;
use crate::shared::theme::DISPLAY;

/// How much the card's top right corner is cut: the draft's `cut-tr-11`.
pub(super) const PLATE_CUT: f32 = 11.;
/// A card stands in its cell with these margins, as fractions of the cell's width (the draft's `mx-[11%] mt-[10.5%]
/// mb-[19.5%]`): the same on every side of the cell, so the cell's four-to-three shape gives the card a screen's.
pub(super) const MARGIN_SIDE: f32 = 0.11;
pub(super) const MARGIN_TOP: f32 = 0.105;
pub(super) const MARGIN_BOTTOM: f32 = 0.195;
/// The icon row: 8px in from the sides, 6px down, 14px high.
const ICON_SIZE: f32 = 14.;
const NAME_SIZE: f32 = 17.;

/// A 14px glyph.
pub(super) fn glyph(icon: Icon, color: Hsla) -> impl IntoElement {
    svg()
        .path(icon.path())
        .size(px(ICON_SIZE))
        .flex_none()
        .text_color(color)
}

/// The row across the top of a card, with the system's glyph at its left. The caller adds what stands at the right.
pub(super) fn icon_row(os: Os, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_start()
        .justify_between()
        .h(px(20.))
        .px(px(8.))
        .pt(px(6.))
        .child(glyph(os_icon(os), color))
}

/// The computer's name, in the middle of what is left of the card. It takes the card's text colour.
pub(super) fn name_label(name: SharedString) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .px(px(4.))
        .pb(px(8.))
        .child(
            div()
                .max_w_full()
                .truncate()
                .font_family(DISPLAY)
                .text_size(px(NAME_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(NAME_SIZE * 1.25))
                .child(name),
        )
}
