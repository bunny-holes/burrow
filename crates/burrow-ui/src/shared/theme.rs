//! Burrow's own colours beside saseon's theme tokens (`saseon::theme`): the logo's, and the accent's deeper shades where
//! Burrow sets it on `panel2` or as text. The only file in this crate that makes colours.

use saseon::theme::{Role, Shade, Theme};
use saseon::{Hsla, rgb};

/// The colours of the burrow mark that are not theme tokens. They are the same in both appearances.
#[derive(Clone, Copy)]
pub(crate) struct LogoColors {
    /// The burrow hole: a dark brown.
    pub(crate) hole: Hsla,
    /// The ears: white.
    pub(crate) ear: Hsla,
    /// The inner ears: pink.
    pub(crate) ear_inside: Hsla,
}

/// The accent of a mark on `panel2` (the open tab's bar, a free cell, a live join, a board card's focus ring and
/// brackets): a shade deeper in light, where the accent stands under 3:1 on `panel2`. Dark keeps the accent. The
/// draft's `accent-on-panel2`.
pub(crate) fn accent_on_panel2(theme: &Theme) -> Hsla {
    theme.pair(Role::Primary, Shade::S600, Shade::S400)
}

/// The accent as text on the panel (the log's count of warnings): two shades deeper in light, where the accent stands
/// under 4.5:1. Dark keeps the accent. The draft's `accent-text`.
pub(crate) fn accent_text(theme: &Theme) -> Hsla {
    theme.pair(Role::Primary, Shade::S700, Shade::S400)
}

pub(crate) fn logo_colors() -> LogoColors {
    LogoColors {
        hole: rgb(0x2a1a12).into(),
        ear: rgb(0xffffff).into(),
        ear_inside: rgb(0xf6a5bb).into(),
    }
}
