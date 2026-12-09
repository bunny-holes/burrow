//! The fonts and icons compiled into the binary, so the app reads nothing from disk.

use std::borrow::Cow;

use gpui::{App, AssetSource, SharedString};

/// A glyph of the line language. Only the icons a view draws today are here; the others come with their view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Mac,
    Windows,
}

impl Icon {
    const ALL: [Icon; 2] = [Icon::Mac, Icon::Windows];

    /// The path a `svg()` element asks the asset source for.
    pub(crate) fn path(self) -> &'static str {
        match self {
            Icon::Mac => "icons/mac.svg",
            Icon::Windows => "icons/windows.svg",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Mac => include_bytes!("../../assets/icons/mac.svg"),
            Icon::Windows => include_bytes!("../../assets/icons/windows.svg"),
        }
    }
}

const FONTS: [&[u8]; 1] = [include_bytes!("../../assets/fonts/chakra-petch-600.ttf")];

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
        .add_fonts(FONTS.iter().map(|font| Cow::Borrowed(*font)).collect())
        .expect("the font bytes are fixed at compile time and are a valid TrueType file");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::theme::DISPLAY;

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
    fn the_bundled_font_is_the_display_family() {
        // A font file is found by the family name in its name table, which is UTF-16BE. When the name drifts, GPUI
        // silently draws another font.
        let family: Vec<u8> = DISPLAY.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for font in FONTS {
            assert!(
                font.windows(family.len()).any(|window| window == family),
                "the font names the {DISPLAY} family"
            );
        }
    }
}
