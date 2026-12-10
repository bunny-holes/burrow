//! Draws every Library story to a PNG, in light and dark, for the side-by-side check with the draft (`design/UI.md`,
//! "Porting the draft"). macOS only: the pictures come from Metal and CoreText, the same renderer the app uses there.
//! `scripts/ui-compare.mjs` runs the test and puts the draft's picture of the same part beside each one.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, HeadlessAppContext, IntoElement, Modifiers, MouseMoveEvent,
    ParentElement, Pixels, PlatformInput, Render, Styled, Window, WindowAppearance, canvas, div,
    point, px, size,
};

use super::{STORIES, Story, framed};
use crate::app::theme::theme_for;
use crate::shared::assets::{self, Assets};
use crate::shared::theme::Theme;

/// The test platform's window scale. The draft's pictures are taken at the same scale.
const SCALE: u32 = 2;

/// A window big enough that no story is cut: the story is measured in it, then drawn in a window of its own size.
const MEASURING_WINDOW: (f32, f32) = (1600., 1200.);

/// How long the clock runs before the picture, so a card that slides in is at its end position and a tip has faded in.
const SETTLE: Duration = Duration::from_secs(2);

type Measured = Rc<Cell<Option<Bounds<Pixels>>>>;

/// A story and nothing else. With `measured`, the box the story takes is written there as it is laid out.
struct StoryPicture {
    story: &'static Story,
    measured: Option<Measured>,
}

impl Render for StoryPicture {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let story = framed(self.story, theme);
        let Some(measured) = self.measured.clone() else {
            return div().size_full().child(story).into_any_element();
        };
        let measure = canvas(
            move |bounds, _, _| measured.set(Some(bounds)),
            |_, (), _, _| {},
        );
        div()
            .size_full()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .child(story)
                    .child(measure.absolute().size_full()),
            )
            .into_any_element()
    }
}

fn context_for(appearance: WindowAppearance) -> HeadlessAppContext {
    let mut cx = HeadlessAppContext::with_platform(
        Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        Arc::new(Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| {
        assets::load_fonts(cx);
        cx.set_global(theme_for(appearance));
        // The draft's pictures are taken with `reducedMotion: 'reduce'`, so the stories are drawn the same way; that is
        // also why a new ring's outer circle stands whole, as it does in the draft's pictures.
        cx.set_reduce_motion(true);
    });
    cx
}

/// The size the story takes, rounded up to whole pixels.
fn measure(story: &'static Story, appearance: WindowAppearance) -> (u32, u32) {
    let mut cx = context_for(appearance);
    let measured: Measured = Rc::default();
    let (width, height) = MEASURING_WINDOW;
    cx.open_window(size(px(width), px(height)), |_, cx| {
        cx.new(|_| StoryPicture {
            story,
            measured: Some(measured.clone()),
        })
    })
    .expect("the headless platform opens a window");
    cx.run_until_parked();
    let bounds = measured
        .get()
        .expect("the window was laid out, so the canvas saw its bounds");
    (
        f32::from(bounds.size.width).ceil() as u32,
        f32::from(bounds.size.height).ceil() as u32,
    )
}

/// Draws the story in a window of exactly its size and saves the picture.
fn draw(
    story: &'static Story,
    appearance: WindowAppearance,
    (width, height): (u32, u32),
    path: &Path,
) {
    let mut cx = context_for(appearance);
    let window = cx
        .open_window(size(px(width as f32), px(height as f32)), |_, cx| {
            cx.new(|_| StoryPicture {
                story,
                measured: None,
            })
        })
        .expect("the headless platform opens a window");
    // The pointer goes first and a frame is drawn with it there, so what it hovers starts to show (a tip waits and fades
    // in); then the clock runs, so that and a card that slides in are done. The test pointer rests on the window's
    // corner, which would draw a story there hovered, so a story that wants none has the pointer put just outside.
    let (x, y) = story.pointer.unwrap_or((-1., -1.));
    cx.update_window(window.into(), |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: point(px(x), px(y)),
                pressed_button: None,
                modifiers: Modifiers::default(),
            }),
            cx,
        );
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .expect("the window is open");
    cx.advance_clock(SETTLE);
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .expect("the window is open");
    let picture = cx
        .capture_screenshot(window.into())
        .expect("the headless renderer captures the window");
    assert_eq!(
        picture.width(),
        width * SCALE,
        "{}: the picture is {SCALE}x the story's width, as the draft's pictures are",
        story.key
    );
    picture.save(path).expect("the picture folder takes a PNG");
}

#[test]
#[ignore = "draws the stories to pictures for the side-by-side check with the draft; scripts/ui-compare.mjs runs it"]
fn story_pictures() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-compare/app");
    // Removed first, so the picture of a story that no longer exists does not stay.
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the picture folder is ours to remove");
    }
    fs::create_dir_all(&folder).expect("the picture folder is ours to create");

    for story in &STORIES {
        for (appearance, name) in [
            (WindowAppearance::Light, "light"),
            (WindowAppearance::Dark, "dark"),
        ] {
            let path = folder.join(format!("{}-{name}.png", story.key));
            draw(story, appearance, measure(story, appearance), &path);
        }
    }
}
