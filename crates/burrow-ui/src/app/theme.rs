//! Light and dark: the only place that switches them.

use gpui::{App, Window, WindowAppearance};

use crate::shared::theme::Theme;

pub(crate) fn theme_for(appearance: WindowAppearance) -> Theme {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Theme::dark(),
        WindowAppearance::Light | WindowAppearance::VibrantLight => Theme::light(),
    }
}

/// Sets the theme for the window's look now, and again each time the system changes it.
pub(crate) fn follow_appearance(window: &mut Window, cx: &mut App) {
    cx.set_global(theme_for(window.appearance()));
    window
        .observe_window_appearance(|window, cx| {
            cx.set_global(theme_for(window.appearance()));
            window.refresh();
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dark_appearance_takes_the_dark_theme() {
        assert_eq!(theme_for(WindowAppearance::Dark), Theme::dark());
        assert_eq!(theme_for(WindowAppearance::VibrantDark), Theme::dark());
        assert_eq!(theme_for(WindowAppearance::Light), Theme::light());
        assert_eq!(theme_for(WindowAppearance::VibrantLight), Theme::light());
    }
}
