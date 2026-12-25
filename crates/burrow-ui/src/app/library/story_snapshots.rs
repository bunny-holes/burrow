//! Every Library story kept as text, so a change of look shows as a diff in review (`design/UI.md`, "Tests"): what a
//! screen reader is told and where the boxes stand, once, since light and dark change only colours; and everything a frame
//! draws, in light and dark, with no GPU and no window, on any OS. The formats are `saseon::test`'s. The snapshots are
//! in `snapshots/` beside this file; a change made on purpose is taken with `INSTA_UPDATE=always` or `cargo insta review`.

use std::sync::LazyLock;
use std::time::Duration;

use burrow_domain::{Cell, DESK_COLUMNS, DESK_ROWS};
use saseon::assets::Assets;
use saseon::test::{self, SceneTest};
use saseon::theme::{Theme, ThemeMode};
use saseon::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseMoveEvent,
    OperatingSystem, ParentElement as _, PlatformInput, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px, size,
};

use super::{PLACED, SEVEN, STORIES, Story, StoryFrame, THREE, framed};
use crate::app::theme::SCHEME;

const LOOKS: [(ThemeMode, &str); 2] = [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")];

/// The window a scene is drawn in: big enough for every story, which stands at its top left at its own size.
const WINDOW: (f32, f32) = (1600., 1200.);

/// How long the clock runs before the tree and the boxes are read, as before a picture: what the pointer hovers has shown
/// (a tip waits and fades in) and a card that slides in has arrived.
const SETTLE: Duration = Duration::from_secs(2);

/// A story and nothing else, at the window's top left and at its own size.
struct Alone(&'static Story);

impl Render for Alone {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div().size_full().child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .debug_selector(|| "story".to_owned())
                .child(framed(self.0, &theme)),
        )
    }
}

/// Every `debug_selector` the stories are drawn with, by part: the story's own box, the window's, the pages', then
/// saseon's controls. A story's boxes are the ones of these it draws, so a new selector is added here. Made once, since
/// `boxes` takes `&'static str`s.
static SELECTORS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    selectors()
        .into_iter()
        .map(|selector| &*Box::leak(selector.into_boxed_str()))
        .collect()
});

fn selectors() -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut add = |names: &[&str]| all.extend(names.iter().map(|name| (*name).to_owned()));
    add(&["story"]);
    add(&[
        "window-panel",
        "window-footer",
        "window-veil",
        "app-version",
        "debug-window",
        "title-bar-logo",
        "window-bar",
        "window-bar-strip",
        "window-bar-handle",
        "window-bar-close",
        "window-bar-minimize",
        "window-bar-zoom",
        "no-desk",
        "no-desk-title",
        "no-desk-why",
    ]);
    add(&[
        "window-toolbar",
        "toolbar-title-icon",
        "toolbar-title-name",
        "toolbar-run",
        "toolbar-run-icon",
        "toolbar-fact-0",
        "toolbar-fact-1",
        "toolbar-fact-2",
        "toolbar-fact-3",
        "toolbar-fact-4",
    ]);
    add(&[
        "window-tabs",
        "tab-desk",
        "tab-desk-icon",
        "tab-settings",
        "tab-settings-icon",
        "tab-log",
        "tab-log-icon",
        "tab-bar",
        "tab-dot",
        "hold-cursor",
    ]);
    add(&["board"]);
    add(&[
        "board-card-studio",
        "board-card-desk",
        "board-card-thinkpad",
        "board-card-air",
        "board-card-code",
        "board-card-butterbook",
        "board-card-old-macpro",
        "board-card-macpro",
        "board-card-disagrees-macpro",
    ]);
    let cells: Vec<String> = (0..DESK_ROWS)
        .flat_map(|row| (0..DESK_COLUMNS).map(move |column| (column, row)))
        .map(|(column, row)| {
            let cell = Cell::new(column, row).expect("the cell is on the board");
            format!("{}{}", char::from(b'A' + cell.column()), cell.row() + 1)
        })
        .collect();
    all.extend(cells.iter().map(|cell| format!("board-put-{cell}")));
    all.extend(cells.iter().map(|cell| format!("board-taken-{cell}")));
    all.push("board-over".to_owned());
    for cell in &cells {
        all.extend(["right", "down"].map(|toward| format!("board-latency-{cell}-{toward}")));
    }
    all.extend(
        [
            "inspector",
            "inspector-arranged",
            "inspector-remove",
            "airdrop-notice",
            "open-airdrop-settings",
            "permissions",
            "open-accessibility",
            "open-input-monitoring",
            "start-again",
            "input-access",
            "remote-desktop",
            "remote-desktops",
            "turn-on-remote-desktop",
            "desk-hint",
            "pairing-hint",
            "shelf",
        ]
        .map(str::to_owned),
    );
    for (id, ..) in THREE.iter().chain(&PLACED).chain(&SEVEN) {
        all.push(format!("shelf-card-{id}"));
        all.extend(["place", "ignore", "restore", "undo"].map(|kind| format!("shelf-{kind}-{id}")));
    }
    all.extend(["settings", "log", "log-line", "log-warn-bar"].map(str::to_owned));
    all.extend(
        [
            "place",
            "place-mark",
            "places",
            "place-row-0",
            "place-row-1",
            "place-add-network",
            "place-forget-network",
            "place-form",
            "place-name",
            "outside",
            "elsewhere",
            "far-0-0",
            "far-0-1",
            "far-1-0",
            "tailscale",
            "make-a-place",
        ]
        .map(str::to_owned),
    );
    all.extend(
        [
            "debug",
            "debug-handle",
            "debug-close",
            "debug-computer",
            "debug-name",
            "debug-latency",
            "sparkline",
        ]
        .map(str::to_owned),
    );
    for fact in ["tls", "port", "mdns", "rev", "ctl", "clip", "fp"] {
        all.push(format!("debug-fact-row-{fact}"));
        all.push(format!("debug-fact-{fact}"));
    }
    all.extend(["debug-copy", "notice"].map(str::to_owned));
    all.extend(
        [
            "tip",
            "toggle",
            "toggle-knob",
            "option-row",
            "option-icon",
            "option-title",
            "toast",
            "toast-icon",
            "toast-part-0",
            "toast-part-1",
            "toast-rule",
            "ask",
            "ask-icon",
            "ask-title",
            "ask-detail",
            "ask-cancel",
            "ask-yes",
            "pairing",
            "pairing-icon",
            "pairing-title",
            "pairing-line",
            "pairing-code",
            "pairing-status",
            "pairing-namesake",
            "pairing-replace",
            "pairing-decline",
        ]
        .map(str::to_owned),
    );
    all
}

/// Where the pointer rests in the story as `system` lays it out. A window's story says where its Minimize key is on a
/// Mac; elsewhere that is the first of the three at the right.
fn pointer_on(system: OperatingSystem, story: &Story) -> Option<(f32, f32)> {
    const MINIMIZE_AT_THE_RIGHT: (f32, f32) = (1177., 21.);
    let is_moved = matches!(story.frame, StoryFrame::Window) && system != OperatingSystem::Mac;
    story.pointer.map(|pointer| {
        if is_moved {
            MINIMIZE_AT_THE_RIGHT
        } else {
            pointer
        }
    })
}

/// The story's tree and the boxes it draws, in `look`, with the pointer at `pointer` and the clock run.
fn structure(
    cx: &mut TestAppContext,
    story: &'static Story,
    look: ThemeMode,
    pointer: Option<(f32, f32)>,
) -> String {
    cx.update(|cx| {
        cx.set_global(Theme::new(SCHEME, look));
        cx.set_reduce_motion(true);
    });
    let executor = cx.executor();
    let (_alone, window) = cx.add_window_view(|_, _| Alone(story));
    let mut window: VisualTestContext = window.clone();
    // The test pointer rests on the window's corner, which would hover what stands there, so a story that wants none has
    // the pointer put just outside.
    let (x, y) = pointer.unwrap_or((-1., -1.));
    window.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    executor.advance_clock(SETTLE);
    window.run_until_parked();
    let drawn: Vec<&'static str> = SELECTORS
        .iter()
        .copied()
        .filter(|&selector| window.debug_bounds(selector).is_some())
        .collect();
    format!(
        "{}\n{}",
        test::a11y_tree(&mut window),
        test::boxes(&mut window, &drawn)
    )
}

/// The systems a story is drawn for, on whichever one the test runs, each with the name its snapshots have. The keys of a
/// window stand at its left on a Mac and at its right elsewhere, which changes the drawing and the reading order; a
/// story without them is the same everywhere.
fn systems(story: &Story) -> Vec<(OperatingSystem, String)> {
    let mut systems = vec![(OperatingSystem::Mac, story.key.to_owned())];
    if draws_window_keys(story) {
        let elsewhere = format!("{}-controls-right", story.key);
        systems.push((OperatingSystem::Linux, elsewhere));
    }
    systems
}

fn draws_window_keys(story: &Story) -> bool {
    matches!(story.frame, StoryFrame::Window) || story.key.starts_with("remote-strip")
}

#[saseon::test]
fn every_story_keeps_its_tree_and_boxes(cx: &mut TestAppContext) {
    cx.update(saseon::init);
    for story in &STORIES {
        for (system, key) in systems(story) {
            cx.update(|cx| test::system(cx, system));
            let pointer = pointer_on(system, story);
            let light = structure(cx, story, ThemeMode::Light, pointer);
            assert_eq!(
                structure(cx, story, ThemeMode::Dark, pointer),
                light,
                "{key}: dark changes the colours only"
            );
            assert_eq!(
                light.contains("window-bar-close"),
                draws_window_keys(story),
                "{key}: a story with a window's keys is drawn for each system"
            );
            insta::assert_snapshot!(format!("{key}-structure"), light);
        }
    }
}

/// The window controls change fill and show symbols immediately. Other hover stories keep just the tree and boxes
/// after the clock runs, since a scene captures the first frame.
#[test]
fn every_story_keeps_its_scene_in_each_look() {
    let (width, height) = WINDOW;
    for (look, look_name) in LOOKS {
        let mut scene = SceneTest::new(Assets);
        scene.app().update(|cx| {
            saseon::init(cx);
            cx.set_global(Theme::new(SCHEME, look));
            // A new ring's outer circle then stands whole, as in the pictures, instead of at some point of its sweep.
            cx.set_reduce_motion(true);
        });
        let drawn = STORIES.iter().flat_map(|story| {
            systems(story)
                .into_iter()
                .map(move |system| (story, system))
        });
        for (story, (system, key)) in drawn {
            scene.app().update(|cx| test::system(cx, system));
            let frame = match (story.frame, pointer_on(system, story)) {
                (_, None) => scene.draw(size(px(width), px(height)), |_, cx| {
                    cx.new(|_| Alone(story))
                }),
                (StoryFrame::Window, Some((x, y))) => scene.draw_after(
                    size(px(width), px(height)),
                    |_, cx| cx.new(|_| Alone(story)),
                    |window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: point(px(x), px(y)),
                                ..Default::default()
                            }),
                            cx,
                        );
                    },
                ),
                (_, Some(_)) => continue,
            };
            insta::assert_snapshot!(format!("{key}-scene-{look_name}"), frame);
        }
    }
}
