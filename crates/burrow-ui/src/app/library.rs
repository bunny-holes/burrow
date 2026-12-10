//! The stories of this app, in one window. Debug builds only; the bin reads `--library` and opens it. A `shared` View
//! shows in every state it has, a slice View in the states it can be placed in.

use burrow_domain::{ComputerId, NoticeKind, Os};
use gpui::{
    AnyElement, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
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

/// The width of the draft's shelf (`tray`) on a 1600-pixel-wide page, in pixels. The shelf stories are drawn this wide.
const DRAFT_SHELF_WIDTH: f32 = 914.;

/// How wide a story is drawn: at its own size, or at the width the draft's window gives the part.
#[derive(Clone, Copy)]
enum StoryWidth {
    Own,
    Draft(f32),
}

struct Story {
    key: &'static str,
    title: &'static str,
    width: StoryWidth,
    view: fn(Theme) -> AnyElement,
}

/// Every story, in the order the window draws them.
const STORIES: [Story; 5] = [
    Story {
        key: "shelf-empty",
        title: "Shelf: nothing heard yet",
        width: StoryWidth::Draft(DRAFT_SHELF_WIDTH),
        view: shelf_empty,
    },
    Story {
        key: "shelf-three",
        title: "Shelf: one computer for each system",
        width: StoryWidth::Draft(DRAFT_SHELF_WIDTH),
        view: shelf_three,
    },
    Story {
        key: "shelf-seven",
        title: "Shelf: seven computers, past the five cells, scrolling sideways",
        width: StoryWidth::Draft(DRAFT_SHELF_WIDTH),
        view: shelf_seven,
    },
    Story {
        key: "notice-found",
        title: "Notice: a computer found nearby, at its own size",
        width: StoryWidth::Own,
        view: notice_found,
    },
    Story {
        key: "logo",
        title: "Logo: the title bar's 20px and a large 64px",
        width: StoryWidth::Own,
        view: logos,
    },
];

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
                    .children(STORIES.iter().map(|story| self::story(story, theme))),
            ),
        )
    }
}

/// A View under a title. The key scopes the View's element ids to its story.
fn story(story: &'static Story, theme: Theme) -> impl IntoElement {
    div()
        .id(story.key)
        .debug_selector(|| story.key.to_owned())
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.ink)
                .child(story.title),
        )
        .child(framed(story, theme))
}

/// A story's View on the window's panel, where the draft puts every part a story shows today, with no padding, so a
/// picture of it is the size of the part.
fn framed(story: &Story, theme: Theme) -> impl IntoElement {
    let frame = div().bg(theme.panel);
    let frame = match story.width {
        StoryWidth::Own => frame.self_start(),
        StoryWidth::Draft(width) => frame.w(px(width)),
    };
    frame.child((story.view)(theme))
}

fn shelf_empty(_: Theme) -> AnyElement {
    ShelfView::new(ShelfState::default()).into_any_element()
}

fn shelf_three(_: Theme) -> AnyElement {
    ShelfView::new(shelf_of(&THREE)).into_any_element()
}

fn shelf_seven(_: Theme) -> AnyElement {
    ShelfView::new(shelf_of(&SEVEN)).into_any_element()
}

fn notice_found(_: Theme) -> AnyElement {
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
    )
    .into_any_element()
}

fn logos(theme: Theme) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(logo(20., &theme))
        .child(logo(64., &theme))
        .into_any_element()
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

#[cfg(all(test, target_os = "macos"))]
mod pictures;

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
        for key in STORIES.iter().map(|story| story.key) {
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
