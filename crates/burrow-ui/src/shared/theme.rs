//! The line language's colour tokens, converted from the web draft's Skeleton palette (oklch) to sRGB. The only file
//! that makes colours.

use gpui::{Global, Hsla, rgb};

/// Only the tokens a view reads today; the others of the draft come with the view that needs them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Theme {
    pub(crate) ground: Hsla,
    pub(crate) panel: Hsla,
    pub(crate) ink: Hsla,
    pub(crate) hair: Hsla,
    pub(crate) accent: Hsla,
}

impl Global for Theme {}

impl Theme {
    pub(crate) fn light() -> Self {
        Self {
            ground: rgb(0xd4d4d2).into(),
            panel: rgb(0xf5f5f3).into(),
            ink: rgb(0x0d0d0f).into(),
            hair: rgb(0xa1a1a1).into(),
            accent: rgb(0xf16222).into(),
        }
    }

    pub(crate) fn dark() -> Self {
        Self {
            ground: rgb(0x0d0d0f).into(),
            panel: rgb(0x1a1a1e).into(),
            ink: rgb(0xf5f5f3).into(),
            hair: rgb(0x65656b).into(),
            accent: rgb(0xfd7f44).into(),
        }
    }
}

/// The font of computer names and titles.
pub(crate) const DISPLAY: &str = "Chakra Petch";
