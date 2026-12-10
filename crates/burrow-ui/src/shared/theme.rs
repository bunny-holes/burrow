//! The line language's colour tokens, converted from the web draft's Skeleton palette (oklch) to sRGB. The only file
//! that makes colours.

use gpui::{Global, Hsla, rgb};

/// Only the tokens a view reads today; the others of the draft come with the view that needs them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Theme {
    pub(crate) ground: Hsla,
    pub(crate) panel: Hsla,
    /// A step off the panel: what a control on the panel fills with under the pointer.
    pub(crate) panel2: Hsla,
    pub(crate) ink: Hsla,
    /// The draft's `--muted` (surface 600 in light, 400 in dark): icons and the text that matters less.
    pub(crate) muted: Hsla,
    pub(crate) hair: Hsla,
    /// The draft's `--faint`: the line of a box that only says something, quieter than `hair`.
    pub(crate) faint: Hsla,
    pub(crate) accent: Hsla,
    /// The filled surface of a notice: the ink colour, so it stands out from the panel.
    pub(crate) plate: Hsla,
    pub(crate) onplate: Hsla,
    pub(crate) onaccent: Hsla,
    /// What a floating notice casts under it: the draft's `rgb(0 0 0 / 0.25)`, the same in both appearances.
    pub(crate) shadow: Hsla,
    /// What the ask dialog casts under it: the draft's `rgb(0 0 0 / 0.35)`, the same in both appearances.
    pub(crate) deep_shadow: Hsla,
    /// The logo's burrow hole: a dark brown, the same in both appearances.
    pub(crate) logo_hole: Hsla,
    /// The logo's ears: white, the same in both appearances.
    pub(crate) logo_ear: Hsla,
    /// The logo's inner ears: pink, the same in both appearances.
    pub(crate) logo_ear_inside: Hsla,
}

impl Global for Theme {}

impl Theme {
    /// What covers a filled cell under the pointer while a computer is being placed: the draft's black/60, the same in
    /// both appearances.
    pub(crate) const VEIL: Hsla = Hsla {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 0.6,
    };

    /// The cross drawn on the veil: white, the same in both appearances.
    pub(crate) const ON_VEIL: Hsla = Hsla {
        h: 0.,
        s: 0.,
        l: 1.,
        a: 1.,
    };

    /// The hover colour of a filled control: a clear step, not a hint. Colour moves toward the ink (darker in light,
    /// lighter in dark); the plate, which is the ink, moves toward the panel instead.
    pub(crate) fn hover(&self, color: Hsla) -> Hsla {
        if color == self.plate {
            color.blend(self.panel.opacity(0.22))
        } else {
            color.blend(self.ink.opacity(0.18))
        }
    }

    pub(crate) fn light() -> Self {
        Self {
            ground: rgb(0xd4d4d2).into(),
            panel: rgb(0xf5f5f3).into(),
            panel2: rgb(0xebebe9).into(),
            ink: rgb(0x0d0d0f).into(),
            muted: rgb(0x65656b).into(),
            hair: rgb(0xa1a1a1).into(),
            faint: rgb(0xc7c7c5).into(),
            accent: rgb(0xf16222).into(),
            plate: rgb(0x0d0d0f).into(),
            onplate: rgb(0xf5f5f3).into(),
            onaccent: rgb(0x1a0b06).into(),
            shadow: gpui::black().opacity(0.25),
            deep_shadow: gpui::black().opacity(0.35),
            logo_hole: rgb(0x2a1a12).into(),
            logo_ear: rgb(0xffffff).into(),
            logo_ear_inside: rgb(0xf6a5bb).into(),
        }
    }

    pub(crate) fn dark() -> Self {
        Self {
            ground: rgb(0x0d0d0f).into(),
            panel: rgb(0x1a1a1e).into(),
            panel2: rgb(0x26262a).into(),
            ink: rgb(0xf5f5f3).into(),
            muted: rgb(0xa1a1a1).into(),
            hair: rgb(0x65656b).into(),
            faint: rgb(0x26262a).into(),
            accent: rgb(0xfd7f44).into(),
            plate: rgb(0xf5f5f3).into(),
            onplate: rgb(0x0d0d0f).into(),
            onaccent: rgb(0x1a0b06).into(),
            shadow: gpui::black().opacity(0.25),
            deep_shadow: gpui::black().opacity(0.35),
            logo_hole: rgb(0x2a1a12).into(),
            logo_ear: rgb(0xffffff).into(),
            logo_ear_inside: rgb(0xf6a5bb).into(),
        }
    }
}

/// The font of computer names and titles.
pub(crate) const DISPLAY: &str = "Chakra Petch";

/// The font of the words a control says: option titles.
pub(crate) const SANS: &str = "Inter Tight";

/// The font of the small upper-case lines under a name.
pub(crate) const MONO: &str = "JetBrains Mono";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_lightens_toward_the_panel_and_other_fills_darken_toward_the_ink() {
        let light = Theme::light();
        assert_eq!(
            light.hover(light.plate),
            light.plate.blend(light.panel.opacity(0.22))
        );
        assert_eq!(
            light.hover(light.accent),
            light.accent.blend(light.ink.opacity(0.18))
        );
        assert_ne!(light.hover(light.plate), light.plate);
    }
}
