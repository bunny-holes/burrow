//! What a computer's card draws alike on the board and on the shelf: the cut corner, the icon row and the name.

use burrow_domain::Os;
use saseon::IconName;
use saseon::theme::DISPLAY;
use saseon::{
    Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div, px, svg,
};

use crate::entities::computer::os_icon;

/// How much the card's top right corner is cut: the draft's `cut-tr-11`.
pub(super) const PLATE_CUT: f32 = 11.;
/// A card stands in its cell with these margins, as fractions of the cell's width (the draft's `mx-[11%] mt-[10.5%]
/// mb-[19.5%]`): the same on every side of the cell, so the cell's four-to-three shape gives the card a screen's.
pub(super) const MARGIN_SIDE: f32 = 0.11;
pub(super) const MARGIN_TOP: f32 = 0.105;
pub(super) const MARGIN_BOTTOM: f32 = 0.195;
/// Selection brackets: four corners, each two bars of 9 by 1.5, standing 6px outside the card.
const BRACKET_LENGTH: f32 = 9.;
const BRACKET_WIDTH: f32 = 1.5;
const BRACKET_REACH: f32 = 6.;
/// The icon row: 8px in from the sides, 6px down, 14px high.
const ICON_SIZE: f32 = 14.;
const NAME_SIZE: f32 = 17.;

/// A 14px glyph.
pub(super) fn glyph(icon: IconName, color: Hsla) -> impl IntoElement {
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
        .child(name_text(name))
}

/// The name itself, in the display font: what `name_label` centres, and what stands over a waiting card's code.
pub(super) fn name_text(name: SharedString) -> Div {
    div()
        .max_w_full()
        .truncate()
        .font_family(DISPLAY)
        .text_size(px(NAME_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(NAME_SIZE * 1.25))
        .child(name)
}

/// Four corners in an accent 6px outside the card, whose box must be `relative`: the draft's `brackets`. A chosen card
/// on the board has them, and so has a card on the shelf while its computer is being placed.
pub(super) fn brackets(color: Hsla) -> impl IntoElement {
    let bar = |width: f32, height: f32| div().absolute().w(px(width)).h(px(height)).bg(color);
    let across = || bar(BRACKET_LENGTH, BRACKET_WIDTH);
    let down = || bar(BRACKET_WIDTH, BRACKET_LENGTH);
    div()
        .absolute()
        .top(px(-BRACKET_REACH))
        .left(px(-BRACKET_REACH))
        .right(px(-BRACKET_REACH))
        .bottom(px(-BRACKET_REACH))
        .child(across().top_0().left_0())
        .child(down().top_0().left_0())
        .child(across().top_0().right_0())
        .child(down().top_0().right_0())
        .child(across().bottom_0().right_0())
        .child(down().bottom_0().right_0())
        .child(across().bottom_0().left_0())
        .child(down().bottom_0().left_0())
}
