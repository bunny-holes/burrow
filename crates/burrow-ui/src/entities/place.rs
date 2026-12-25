//! How a place looks wherever it is shown: its mark, and what is said of its networks.

use burrow_domain::Mark;
use saseon::text::Step;
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, Icon, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, ThemeStyled as _, Window, div, px,
};

/// Under this size a number is set small.
const SMALL: f32 = 24.;

/// The mark of a place, or the sign for being outside of every one, in ink.
#[derive(IntoElement)]
pub(crate) struct PlaceMark {
    mark: Option<Mark>,
    size: f32,
}

impl PlaceMark {
    pub(crate) fn new(mark: Option<Mark>, size: f32) -> Self {
        Self { mark, size }
    }
}

impl RenderOnce for PlaceMark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let Self { mark, size } = self;
        match mark {
            Some(Mark::Number(number)) => div()
                .size(px(size))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .step(if size < SMALL {
                    Step::Mono
                } else {
                    Step::Title
                })
                .tone(Tone::Ink, &theme)
                .child(number.to_string())
                .into_any_element(),
            mark => Icon::new(picture(mark))
                .size(px(size))
                .tone(Tone::Ink, &theme)
                .into_any_element(),
        }
    }
}

/// The icon of a mark, or of being outside of every place, for a part of saseon that takes one and draws it in the
/// colour of its words; none for a number, which is written.
pub(crate) fn mark_icon(mark: Option<Mark>) -> Option<Icon> {
    (!matches!(mark, Some(Mark::Number(_)))).then(|| Icon::new(picture(mark)))
}

/// Where the picture of a mark is found (`crate::shared::assets`).
fn picture(mark: Option<Mark>) -> &'static str {
    match mark {
        Some(Mark::Steps) => "burrow/marks/steps.svg",
        Some(Mark::Ears) => "burrow/marks/ears.svg",
        Some(Mark::Peak) => "burrow/marks/peak.svg",
        Some(Mark::Clover) => "burrow/marks/clover.svg",
        Some(Mark::Fort) => "burrow/marks/fort.svg",
        Some(Mark::Spruce) => "burrow/marks/spruce.svg",
        Some(Mark::Mushroom) => "burrow/marks/mushroom.svg",
        Some(Mark::Kite) => "burrow/marks/kite.svg",
        Some(Mark::Wing) => "burrow/marks/wing.svg",
        Some(Mark::Crown) => "burrow/marks/crown.svg",
        Some(Mark::Plus) => "burrow/marks/plus.svg",
        Some(Mark::Moon) => "burrow/marks/moon.svg",
        // A number is written, not drawn.
        Some(Mark::Number(_)) | None => "burrow/marks/outside.svg",
    }
}

/// How many networks open a place.
pub(crate) fn networks_text(count: usize) -> SharedString {
    if count == 1 {
        "1 network".into()
    } else {
        format!("{count} networks").into()
    }
}

#[cfg(test)]
mod tests {
    use saseon::AssetSource as _;

    use super::*;
    use crate::shared::assets::assets;

    #[test]
    fn every_mark_has_a_picture_of_its_own() {
        let mut found = vec![picture(None)];
        for mark in Mark::SHAPES {
            let path = picture(Some(mark));
            assert!(!found.contains(&path), "{mark}");
            found.push(path);
        }
        for path in found {
            let picture = assets().load(path).expect("nothing is read from a disk");
            assert!(picture.is_some(), "{path}");
        }
    }

    #[test]
    fn a_number_is_written_and_has_no_icon() {
        assert!(mark_icon(Some(Mark::Ears)).is_some());
        assert!(mark_icon(None).is_some(), "being outside has one");
        assert!(mark_icon(Some(Mark::Number(13))).is_none());
    }

    #[test]
    fn networks_are_counted_in_words() {
        assert_eq!(networks_text(1), "1 network");
        assert_eq!(networks_text(0), "0 networks");
        assert_eq!(networks_text(3), "3 networks");
    }
}
