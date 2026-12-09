//! The stories of this app, in one window. Debug builds only; the bin reads `--library` and opens it. A `shared` View
//! shows in every state it has, a slice View in the states it can be placed in.

use burrow_domain::{ComputerId, NoticeKind, Os};
use gpui::{
    App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowOptions, div, px,
};

use crate::app::theme;
use crate::pages::desk::{
    NoticeCardActions, NoticeCardState, NoticeCardView, NoticeMotion, ShelfCardState, ShelfState,
    ShelfView,
};
use crate::shared::assets;
use crate::shared::logo::logo;
use crate::shared::theme::Theme;

const SHELF_EMPTY: &str = "shelf-empty";
const SHELF_THREE: &str = "shelf-three";
const SHELF_SEVEN: &str = "shelf-seven";
const NOTICE_FOUND: &str = "notice-found";
const LOGO: &str = "logo";

/// Every story's key, in the order the window draws them.
#[cfg(test)]
const STORIES: [&str; 5] = [SHELF_EMPTY, SHELF_THREE, SHELF_SEVEN, NOTICE_FOUND, LOGO];

/// A computer sample: card ids differ between stories, so no two cards in the window share an element id.
type Sample = (&'static str, &'static str, Os);

const THREE: [Sample; 3] = [
    ("three-studio", "studio-mac", Os::Mac),
    ("three-desk", "desk-pc", Os::Windows),
    ("three-thinkpad", "thinkpad", Os::Linux),
];

const SEVEN: [Sample; 7] = [
    ("seven-studio", "studio-mac", Os::Mac),
    ("seven-air", "air-13", Os::Mac),
    ("seven-desk", "desk-pc", Os::Windows),
    ("seven-thinkpad", "thinkpad", Os::Linux),
    ("seven-pi", "pi-zero", Os::Linux),
    ("seven-loft", "loft-pc", Os::Windows),
    ("seven-den", "den-mac", Os::Mac),
];

/// Registers the fonts and opens the Library window. The window's size and frame come with the window chrome.
pub fn open_library(cx: &mut App) {
    assets::load_fonts(cx);
    cx.open_window(WindowOptions::default(), |window, cx| {
        theme::follow_appearance(window, cx);
        cx.new(|_| Library)
    })
    .detach();
}

struct Library;

impl Render for Library {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div().size_full().bg(theme.ground).child(
            div().id("library").size_full().overflow_y_scroll().child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .p(px(24.))
                    .child(story(
                        SHELF_EMPTY,
                        "Shelf: nothing heard yet",
                        theme,
                        ShelfView::new(ShelfState::default()),
                    ))
                    .child(story(
                        SHELF_THREE,
                        "Shelf: one computer for each system",
                        theme,
                        ShelfView::new(shelf_of(&THREE)),
                    ))
                    .child(story(
                        SHELF_SEVEN,
                        "Shelf: seven computers, past the five cells, scrolling sideways",
                        theme,
                        ShelfView::new(shelf_of(&SEVEN)),
                    ))
                    .child(story(
                        NOTICE_FOUND,
                        "Notice: a computer found nearby, at its own size",
                        theme,
                        NoticeCardView::new(
                            NoticeCardState {
                                number: 1,
                                name: "pi-zero".into(),
                                kind: NoticeKind::FoundNearby,
                            },
                            NoticeMotion::Arriving,
                            NoticeCardActions {
                                on_press: Box::new(|_, _, _| {}),
                                on_hover: Box::new(|_, _, _| {}),
                            },
                        ),
                    ))
                    .child(story(
                        LOGO,
                        "Logo: the title bar's 20px and a large 64px",
                        theme,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .child(logo(20., &theme))
                            .child(logo(64., &theme)),
                    )),
            ),
        )
    }
}

/// A View under a title. The key scopes the View's element ids to its story.
fn story(
    key: &'static str,
    title: &'static str,
    theme: Theme,
    view: impl IntoElement,
) -> impl IntoElement {
    div()
        .id(key)
        .debug_selector(|| key.to_owned())
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().text_size(px(12.)).text_color(theme.ink).child(title))
        .child(view)
}

fn shelf_of(samples: &[Sample]) -> ShelfState {
    ShelfState {
        cards: samples
            .iter()
            .map(|&(id, name, os)| card(id, name, os))
            .collect(),
    }
}

fn card(id: &str, name: &str, os: Os) -> ShelfCardState {
    ShelfCardState {
        id: ComputerId::from_claim(id).expect("the sample ids are short ASCII words and dashes"),
        name: name.to_owned().into(),
        os,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    // Written out because `debug_bounds` takes a `&'static str`.
    const CARD_SELECTORS: [&str; 10] = [
        "shelf-card-three-studio",
        "shelf-card-three-desk",
        "shelf-card-three-thinkpad",
        "shelf-card-seven-studio",
        "shelf-card-seven-air",
        "shelf-card-seven-desk",
        "shelf-card-seven-thinkpad",
        "shelf-card-seven-pi",
        "shelf-card-seven-loft",
        "shelf-card-seven-den",
    ];

    fn the_library_window(cx: &mut TestAppContext) -> VisualTestContext {
        cx.update(open_library);
        cx.run_until_parked();
        let windows = cx.windows();
        assert_eq!(windows.len(), 1, "one window is open");
        let handle = windows[0]
            .downcast::<Library>()
            .expect("the window shows the Library");
        VisualTestContext::from_window(handle.into(), cx)
    }

    #[gpui::test]
    fn the_library_shows_every_story(cx: &mut TestAppContext) {
        let mut window = the_library_window(cx);
        for key in STORIES {
            assert!(window.debug_bounds(key).is_some(), "{key} is drawn");
        }
    }

    #[gpui::test]
    fn every_sample_card_is_drawn(cx: &mut TestAppContext) {
        let mut window = the_library_window(cx);
        for selector in CARD_SELECTORS {
            assert!(
                window.debug_bounds(selector).is_some(),
                "{selector} is drawn"
            );
        }
    }

    #[test]
    fn the_samples_and_the_selectors_name_the_same_cards() {
        let from_samples: Vec<String> = THREE
            .iter()
            .chain(&SEVEN)
            .map(|(id, ..)| format!("shelf-card-{id}"))
            .collect();
        assert_eq!(from_samples, CARD_SELECTORS);
    }
}
