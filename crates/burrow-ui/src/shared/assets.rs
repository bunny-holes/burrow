//! The fonts and icons compiled into the binary, so the app reads nothing from disk.

use std::borrow::Cow;

use gpui::{App, AssetSource, SharedString};

use crate::shared::theme::{DISPLAY, MONO};

/// A glyph of the line language. Only the icons a view draws today are here; the others come with their view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Mac,
    Windows,
    ArrowUp,
}

impl Icon {
    const ALL: [Icon; 3] = [Icon::Mac, Icon::Windows, Icon::ArrowUp];

    /// The path a `svg()` element asks the asset source for.
    pub(crate) fn path(self) -> &'static str {
        match self {
            Icon::Mac => "icons/mac.svg",
            Icon::Windows => "icons/windows.svg",
            Icon::ArrowUp => "icons/arrow-up.svg",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Mac => include_bytes!("../../assets/icons/mac.svg"),
            Icon::Windows => include_bytes!("../../assets/icons/windows.svg"),
            Icon::ArrowUp => include_bytes!("../../assets/icons/arrow-up.svg"),
        }
    }
}

/// Each font file with the family name it must carry.
const FONTS: [(&str, &[u8]); 2] = [
    (
        DISPLAY,
        include_bytes!("../../assets/fonts/chakra-petch-600.ttf"),
    ),
    (
        MONO,
        include_bytes!("../../assets/fonts/jetbrains-mono-500.ttf"),
    ),
];

/// The asset source of the app. The bin gives it to `Application::with_assets`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(Icon::ALL
            .into_iter()
            .find(|icon| icon.path() == path)
            .map(|icon| Cow::Borrowed(icon.bytes())))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .into_iter()
            .filter(|icon| icon.path().starts_with(path))
            .map(|icon| SharedString::from(icon.path()))
            .collect())
    }
}

/// Registers the compiled-in fonts with GPUI's text system.
pub(crate) fn load_fonts(cx: &mut App) {
    cx.text_system()
        .add_fonts(
            FONTS
                .iter()
                .map(|&(_, bytes)| Cow::Borrowed(bytes))
                .collect(),
        )
        .expect("the font bytes are fixed at compile time and are a valid TrueType file");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_from_its_path() {
        for icon in Icon::ALL {
            let bytes = Assets
                .load(icon.path())
                .expect("loading never fails")
                .unwrap_or_else(|| panic!("{icon:?} loads"));
            assert!(bytes.starts_with(b"<svg"), "{icon:?} is an svg");
        }
    }

    #[test]
    fn a_path_with_no_icon_loads_nothing() {
        assert!(
            Assets
                .load("icons/none.svg")
                .expect("loading never fails")
                .is_none()
        );
    }

    #[test]
    fn listing_icons_names_every_icon() {
        let listed = Assets.list("icons/").expect("listing never fails");
        let expected: Vec<&str> = Icon::ALL.iter().map(|icon| icon.path()).collect();
        assert_eq!(listed, expected);
    }

    #[test]
    fn every_bundled_font_carries_its_family_name() {
        let families: Vec<&str> = FONTS.iter().map(|&(family, _)| family).collect();
        assert_eq!(families, [DISPLAY, MONO], "the display and the mono family");
        // A font file is found by the family name in its name table, which is UTF-16BE. When the name drifts, GPUI
        // silently draws another font.
        for (family, font) in FONTS {
            let name: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
            assert!(
                font.windows(name.len()).any(|window| window == name),
                "the font names the {family} family"
            );
        }
    }
}
