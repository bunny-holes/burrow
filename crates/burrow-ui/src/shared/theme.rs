//! Burrow's own colours beside saseon's theme tokens (`saseon::theme`): the logo's. The only file in this crate that
//! makes colours.

use gpui::{Hsla, rgb};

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

pub(crate) fn logo_colors() -> LogoColors {
    LogoColors {
        hole: rgb(0x2a1a12).into(),
        ear: rgb(0xffffff).into(),
        ear_inside: rgb(0xf6a5bb).into(),
    }
}
