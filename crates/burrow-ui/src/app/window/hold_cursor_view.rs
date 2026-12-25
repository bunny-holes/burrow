//! The draft's `HoldCursor` (`design/src/lib/components/HoldCursor.svelte`): the ring that stands in for the pointer over a
//! hold button. It only draws; the run button places it, fills it over the hold time and lets it go. GPUI 0.3.0 has no
//! hidden system cursor, so the arrow stays visible under it (`ARCHITECTURE.md` §4).

use std::f32::consts::TAU;

use saseon::draw::circle;
use saseon::theme::Theme;
use saseon::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Styled as _, Window, canvas, div, point, px,
};

/// The draft's 48 by 48 `svg`, whose circles all share its middle.
const SIZE: f32 = 48.;
const RADIUS: f32 = 19.;
/// The line round the resting ring, and the thicker arc that fills it.
const LINE: f32 = 1.5;
const ARC_LINE: f32 = 4.;
const DOT: f32 = 2.5;
/// The draft's `fill-panel/70`: the ring lets what is under it show through.
const FILL_OPACITY: f32 = 0.7;

/// The ring that stands in for the pointer over a hold button: empty while the pointer rests there, filling with an
/// accent arc while the button is held. A screen reader does not meet it, as the draft marks it `aria-hidden`.
#[derive(IntoElement)]
pub(crate) struct HoldCursorView {
    held: f32,
    arc_opacity: f32,
}

impl HoldCursorView {
    /// `held` is the share of the hold time gone, 0 to 1: the arc covers that share of the ring, clockwise from the top.
    pub(crate) fn new(held: f32) -> Self {
        Self {
            held,
            arc_opacity: 1.,
        }
    }

    /// How opaque the arc is, 0 to 1. The draft fades the arc as it empties when a hold ends early; the ring's circle,
    /// line and dot stay as they are.
    pub(crate) fn arc_opacity(mut self, opacity: f32) -> Self {
        self.arc_opacity = opacity;
        self
    }
}

impl RenderOnce for HoldCursorView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Self { held, arc_opacity } = self;
        div()
            .debug_selector(|| "hold-cursor".to_owned())
            .size(px(SIZE))
            .flex_none()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window: &mut Window, _: &mut App| {
                        let middle = bounds.center();
                        let paths = [
                            (
                                circle(middle, RADIUS, PathBuilder::fill()),
                                theme.panel().opacity(FILL_OPACITY),
                            ),
                            (
                                circle(middle, RADIUS, PathBuilder::stroke(px(LINE))),
                                theme.ink(),
                            ),
                            (arc(middle, held), theme.accent().opacity(arc_opacity)),
                            (circle(middle, DOT, PathBuilder::fill()), theme.ink()),
                        ];
                        for (path, color) in paths {
                            if let Some(path) = path {
                                window.paint_path(path, color);
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
}

/// Where the arc of `held` ends on the ring round `center`: the top at 0, the right at a quarter, the bottom at half.
fn arc_end(center: Point<Pixels>, held: f32) -> Point<Pixels> {
    let angle = TAU * held;
    point(
        center.x + px(RADIUS * angle.sin()),
        center.y - px(RADIUS * angle.cos()),
    )
}

/// The accent arc: `held` of the ring, clockwise from the top. Nothing is drawn before the hold starts, and the whole
/// ring once it is done.
fn arc(center: Point<Pixels>, held: f32) -> Option<saseon::Path> {
    if held <= 0. {
        return None;
    }
    let line = PathBuilder::stroke(px(ARC_LINE));
    if held >= 1. {
        return circle(center, RADIUS, line);
    }
    let mut builder = line;
    builder.move_to(point(center.x, center.y - px(RADIUS)));
    builder.arc_to(
        point(px(RADIUS), px(RADIUS)),
        px(0.),
        held > 0.5,
        true,
        arc_end(center, held),
    );
    builder.build().ok()
}

#[cfg(test)]
mod tests {
    use saseon::{Context, Render, TestAppContext, VisualTestContext};

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    struct Probe;

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .absolute()
                .left(px(100.))
                .top(px(100.))
                .child(HoldCursorView::new(0.5))
        }
    }

    #[saseon::test]
    fn the_hold_cursor_is_the_drafts_size(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_probe, window) = cx.add_window_view(|_, _| Probe);
        let mut window: VisualTestContext = window.clone();
        window.run_until_parked();

        let bounds = window
            .debug_bounds("hold-cursor")
            .expect("the cursor is drawn");

        assert_eq!(
            [f32::from(bounds.size.width), f32::from(bounds.size.height)],
            [48., 48.]
        );
    }

    #[test]
    fn the_arc_runs_clockwise_from_the_top() {
        let middle = point(px(24.), px(24.));

        for (held, x, y) in [(0.25, 43., 24.), (0.5, 24., 43.), (0.75, 5., 24.)] {
            let end = arc_end(middle, held);
            assert!(
                (f32::from(end.x) - x).abs() < 0.01 && (f32::from(end.y) - y).abs() < 0.01,
                "at {held} the arc ends at {end:?}, not ({x}, {y})"
            );
        }
    }

    #[test]
    fn an_unheld_cursor_draws_no_arc() {
        let middle = point(px(24.), px(24.));

        assert!(arc(middle, 0.).is_none());
        assert!(arc(middle, 0.5).is_some());
        assert!(arc(middle, 1.).is_some());
    }
}
