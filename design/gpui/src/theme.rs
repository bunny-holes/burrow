//! The line language's colour tokens, converted from the web draft's Skeleton palette (oklch) to sRGB.
use gpui::{Hsla, rgb};

#[derive(Clone, Copy)]
pub struct Theme {
    pub ground: Hsla,
    pub panel: Hsla,
    pub panel2: Hsla,
    pub plate: Hsla,
    pub onplate: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub hair: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub onaccent: Hsla,
}

impl Theme {
    /// The hover colour of a filled control: a clear step, not a hint. Colour moves toward the ink (darker in light,
    /// lighter in dark); the plate, which is the ink, moves toward the panel instead.
    pub fn hover(&self, c: Hsla) -> Hsla {
        if c == self.plate {
            c.blend(self.panel.opacity(0.22))
        } else {
            c.blend(self.ink.opacity(0.18))
        }
    }

    pub fn light() -> Self {
        Self {
            ground: rgb(0xd4d4d2).into(),
            panel: rgb(0xf5f5f3).into(),
            panel2: rgb(0xebebe9).into(),
            plate: rgb(0x0d0d0f).into(),
            onplate: rgb(0xf5f5f3).into(),
            ink: rgb(0x0d0d0f).into(),
            muted: rgb(0x65656b).into(),
            hair: rgb(0xa1a1a1).into(),
            faint: rgb(0xc7c7c5).into(),
            accent: rgb(0xf16222).into(),
            onaccent: rgb(0x1a0b06).into(),
        }
    }
    pub fn dark() -> Self {
        Self {
            ground: rgb(0x0d0d0f).into(),
            panel: rgb(0x1a1a1e).into(),
            panel2: rgb(0x26262a).into(),
            plate: rgb(0xf5f5f3).into(),
            onplate: rgb(0x0d0d0f).into(),
            ink: rgb(0xf5f5f3).into(),
            muted: rgb(0xa1a1a1).into(),
            hair: rgb(0x65656b).into(),
            faint: rgb(0x26262a).into(),
            accent: rgb(0xfd7f44).into(),
            onaccent: rgb(0x1a0b06).into(),
        }
    }
}

pub const DISPLAY: &str = "Chakra Petch";
pub const SANS: &str = "Inter Tight";
pub const MONO: &str = "JetBrains Mono";
