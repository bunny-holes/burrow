//! Icons and fonts are compiled into the binary, so the app needs nothing on disk.
use std::borrow::Cow;

use anyhow::Result;
use gpui::{App, AssetSource, SharedString};

static ICONS: &[(&str, &[u8])] = &[
    (
        "icons/layout.svg",
        include_bytes!("../assets/icons/layout.svg"),
    ),
    (
        "icons/server.svg",
        include_bytes!("../assets/icons/server.svg"),
    ),
    (
        "icons/nearby.svg",
        include_bytes!("../assets/icons/nearby.svg"),
    ),
    (
        "icons/settings.svg",
        include_bytes!("../assets/icons/settings.svg"),
    ),
    ("icons/log.svg", include_bytes!("../assets/icons/log.svg")),
    ("icons/lock.svg", include_bytes!("../assets/icons/lock.svg")),
    (
        "icons/power.svg",
        include_bytes!("../assets/icons/power.svg"),
    ),
    ("icons/off.svg", include_bytes!("../assets/icons/off.svg")),
    (
        "icons/clipboard.svg",
        include_bytes!("../assets/icons/clipboard.svg"),
    ),
    (
        "icons/keycap.svg",
        include_bytes!("../assets/icons/keycap.svg"),
    ),
    (
        "icons/trash.svg",
        include_bytes!("../assets/icons/trash.svg"),
    ),
    (
        "icons/crosshair.svg",
        include_bytes!("../assets/icons/crosshair.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/icons/check.svg"),
    ),
    (
        "icons/close.svg",
        include_bytes!("../assets/icons/close.svg"),
    ),
    ("icons/copy.svg", include_bytes!("../assets/icons/copy.svg")),
    (
        "icons/shield.svg",
        include_bytes!("../assets/icons/shield.svg"),
    ),
    ("icons/ask.svg", include_bytes!("../assets/icons/ask.svg")),
    ("icons/eye.svg", include_bytes!("../assets/icons/eye.svg")),
    ("icons/tag.svg", include_bytes!("../assets/icons/tag.svg")),
    ("icons/wall.svg", include_bytes!("../assets/icons/wall.svg")),
    ("icons/mac.svg", include_bytes!("../assets/icons/mac.svg")),
    (
        "icons/windows.svg",
        include_bytes!("../assets/icons/windows.svg"),
    ),
    ("icons/warn.svg", include_bytes!("../assets/icons/warn.svg")),
    ("icons/info.svg", include_bytes!("../assets/icons/info.svg")),
    ("icons/link.svg", include_bytes!("../assets/icons/link.svg")),
    ("icons/undo.svg", include_bytes!("../assets/icons/undo.svg")),
    (
        "icons/arrow.svg",
        include_bytes!("../assets/icons/arrow.svg"),
    ),
    ("icons/port.svg", include_bytes!("../assets/icons/port.svg")),
    (
        "icons/cursor.svg",
        include_bytes!("../assets/icons/cursor.svg"),
    ),
    (
        "icons/pulse.svg",
        include_bytes!("../assets/icons/pulse.svg"),
    ),
    (
        "icons/arrow-up.svg",
        include_bytes!("../assets/icons/arrow-up.svg"),
    ),
    ("icons/join.svg", include_bytes!("../assets/icons/join.svg")),
    (
        "icons/library.svg",
        include_bytes!("../assets/icons/library.svg"),
    ),
];

static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/chakra-petch-500.ttf"),
    include_bytes!("../assets/fonts/chakra-petch-600.ttf"),
    include_bytes!("../assets/fonts/chakra-petch-700.ttf"),
    include_bytes!("../assets/fonts/inter-tight-400.ttf"),
    include_bytes!("../assets/fonts/inter-tight-500.ttf"),
    include_bytes!("../assets/fonts/inter-tight-600.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono-400.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono-500.ttf"),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, b)| Cow::Borrowed(*b)))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

pub fn load_fonts(cx: &mut App) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|b| Cow::Borrowed(*b)).collect())
}
