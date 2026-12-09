//! Small pieces of text that more than one View sets the same way.

use gpui::{Div, FontWeight, ParentElement, SharedString, Styled, div, px};

use crate::shared::theme::MONO;

/// A small upper-case line in the mono font. The colour is left to the caller, since it depends on what the line sits on.
pub(crate) fn micro(text: &str) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .child(SharedString::from(text.to_uppercase()))
}
