//! CSS gave the web draft these shapes for free: 45-degree cut corners and rings. GPUI draws them as paths, each in a
//! canvas that fills its parent.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, Bounds, FocusHandle, Hsla, InteractiveElement, IntoElement,
    ParentElement, PathBuilder, Pixels, Point, RenderOnce, Styled, Window, canvas, div, point, px,
};

use crate::shared::motion::ease_out;

/// How much each corner is cut, in pixels. Zero keeps the corner square.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cut {
    top_left: f32,
    top_right: f32,
    bottom_right: f32,
    bottom_left: f32,
}

impl Cut {
    /// Only the bottom right corner is cut.
    pub(crate) fn bottom_right(size: f32) -> Self {
        Self {
            top_left: 0.,
            top_right: 0.,
            bottom_right: size,
            bottom_left: 0.,
        }
    }

    /// The top right and bottom left corners are cut: the shape of the desk window.
    pub(crate) fn top_right_and_bottom_left(size: f32) -> Self {
        Self {
            top_left: 0.,
            top_right: size,
            bottom_right: 0.,
            bottom_left: size,
        }
    }

    /// Only the top right corner is cut.
    pub(crate) fn top_right(size: f32) -> Self {
        Self {
            top_left: 0.,
            top_right: size,
            bottom_right: 0.,
            bottom_left: 0.,
        }
    }

    /// The same cuts, grown to go round a box that is `gap` bigger on every side: the edge keeps its 45 degrees and
    /// its distance `gap` from the old one. This is the reverse of what `outline` does with an inset.
    fn grown(self, gap: f32) -> Self {
        let grow = |size: f32| {
            if size > 0. {
                size + gap * (2. - std::f32::consts::SQRT_2)
            } else {
                0.
            }
        };
        Self {
            top_left: grow(self.top_left),
            top_right: grow(self.top_right),
            bottom_right: grow(self.bottom_right),
            bottom_left: grow(self.bottom_left),
        }
    }
}

/// The corners of a box shrunk by `inset`, with the cuts.
fn outline(bounds: Bounds<Pixels>, inset: f32, cut: Cut) -> Vec<Point<Pixels>> {
    let (left, top) = (
        f32::from(bounds.origin.x) + inset,
        f32::from(bounds.origin.y) + inset,
    );
    let (right, bottom) = (
        f32::from(bounds.origin.x + bounds.size.width) - inset,
        f32::from(bounds.origin.y + bounds.size.height) - inset,
    );
    // An inset outline keeps the 45-degree edge parallel: the cut shrinks by inset * (sqrt 2 - 1).
    let shrunk = |size: f32| {
        if size > 0. {
            (size - inset * (std::f32::consts::SQRT_2 - 1.)).max(0.)
        } else {
            0.
        }
    };
    let top_left = shrunk(cut.top_left);
    let top_right = shrunk(cut.top_right);
    let bottom_right = shrunk(cut.bottom_right);
    let bottom_left = shrunk(cut.bottom_left);
    let mut corners = Vec::with_capacity(8);
    corners.push(point(px(left + top_left), px(top)));
    corners.push(point(px(right - top_right), px(top)));
    if top_right > 0. {
        corners.push(point(px(right), px(top + top_right)));
    }
    corners.push(point(px(right), px(bottom - bottom_right)));
    if bottom_right > 0. {
        corners.push(point(px(right - bottom_right), px(bottom)));
    }
    corners.push(point(px(left + bottom_left), px(bottom)));
    if bottom_left > 0. {
        corners.push(point(px(left), px(bottom - bottom_left)));
    }
    if top_left > 0. {
        corners.push(point(px(left), px(top + top_left)));
    }
    corners
}

pub(crate) fn polygon(corners: &[Point<Pixels>], mut builder: PathBuilder) -> Option<gpui::Path> {
    let (first, rest) = corners.split_first()?;
    builder.move_to(*first);
    for corner in rest {
        builder.line_to(*corner);
    }
    builder.close();
    builder.build().ok()
}

/// The gap between an element and its focus ring, and the ring's line width, as in the draft's `:focus-visible`.
const RING_GAP: f32 = 3.;
const RING_WIDTH: f32 = 1.5;
/// How far the ring's outer edge is from the element: the canvas that draws it is this much bigger on every side.
const RING_REACH: f32 = RING_GAP + RING_WIDTH;

/// The line's middle: the gap and half of the line's width out from the element, with the cuts going round.
fn focus_ring_outline(element: Bounds<Pixels>, cut: Cut) -> Vec<Point<Pixels>> {
    let middle = RING_GAP + RING_WIDTH / 2.;
    outline(element.dilate(px(middle)), 0., cut.grown(middle))
}

/// Whether a ring shows on `handle`: where the keyboard has taken the focus, not where a press has. This is the draft's
/// `:focus-visible`.
pub(crate) fn focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// A ring 3px outside the element it is a child of, as the draft draws `:focus-visible`: 1.5px in the accent colour,
/// following the element's cuts. The parent must be `relative` and `cut` its own.
pub(crate) fn focus_ring(cut: Cut, color: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .top(px(-RING_REACH))
        .left(px(-RING_REACH))
        .right(px(-RING_REACH))
        .bottom(px(-RING_REACH))
        .debug_selector(|| "focus-ring".to_owned())
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window: &mut Window, _: &mut App| {
                    let element = bounds.dilate(px(-RING_REACH));
                    if let Some(path) = polygon(
                        &focus_ring_outline(element, cut),
                        PathBuilder::stroke(px(RING_WIDTH)),
                    ) {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
}

/// How a plate's 1px border is drawn.
#[derive(Clone, Copy)]
pub(crate) enum Border {
    Solid(Hsla),
    /// The draft's `border-dashed`.
    Dashed(Hsla),
}

/// The dashes of a dashed plate border, measured on the draft's picture of Chrome's 1px `dashed` border: 5px a period,
/// 3.4 of it drawn.
const BORDER_DASH: [f32; 2] = [3.4, 1.6];

/// A cut-corner plate: a fill, then a 1px border that follows the cut. Use it as the first child of a relative box.
pub(crate) fn plate(cut: Cut, fill: Option<Hsla>, border: Option<Hsla>) -> impl IntoElement {
    edged_plate(cut, fill, border.map(Border::Solid))
}

/// A plate whose border may be dashed.
pub(crate) fn edged_plate(
    cut: Cut,
    fill: Option<Hsla>,
    border: Option<Border>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            if let Some(fill) = fill
                && let Some(path) = polygon(&outline(bounds, 0., cut), PathBuilder::fill())
            {
                window.paint_path(path, fill);
            }
            if let Some(border) = border {
                let (color, line) = match border {
                    Border::Solid(color) => (color, PathBuilder::stroke(px(1.))),
                    Border::Dashed(color) => (
                        color,
                        PathBuilder::stroke(px(1.)).dash_array(&BORDER_DASH.map(px)),
                    ),
                };
                if let Some(path) = polygon(&outline(bounds, 0.5, cut), line) {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Which square corner a mark stands in. A corner comes here with the first view that marks it.
#[derive(Clone, Copy)]
pub(crate) enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

/// The crosshairs of a box whose line is drawn by `plate`.
///
/// The draft's Marks stand 6px inside the CSS border, so 7px from the outside edge; a plate draws its line over the
/// box's own edge and takes no room, so this layer stands 1px inside the box and puts the marks in it.
pub(crate) fn marks_inside_plate(corners: &[Corner], color: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .top(px(1.))
        .left(px(1.))
        .right(px(1.))
        .bottom(px(1.))
        .children(corners.iter().map(|&corner| mark(corner, color)))
}

const MARK_SIZE: f32 = 9.;
const MARK_INSET: f32 = 6.;

/// A crosshair, 9px wide of two thin lines, standing 6px in from a square corner of the box it is a child of.
pub(crate) fn mark(corner: Corner, color: Hsla) -> impl IntoElement {
    let line = || div().absolute().bg(color);
    let middle = px((MARK_SIZE - 1.) / 2.);
    let cross = div()
        .absolute()
        .size(px(MARK_SIZE))
        .child(line().left(middle).top_0().w(px(1.)).h(px(MARK_SIZE)))
        .child(line().top(middle).left_0().h(px(1.)).w(px(MARK_SIZE)));
    let cross = cross.debug_selector(|| "mark".to_owned());
    match corner {
        Corner::TopLeft => cross.top(px(MARK_INSET)).left(px(MARK_INSET)),
        Corner::TopRight => cross.top(px(MARK_INSET)).right(px(MARK_INSET)),
        Corner::BottomRight => cross.bottom(px(MARK_INSET)).right(px(MARK_INSET)),
        Corner::BottomLeft => cross.bottom(px(MARK_INSET)).left(px(MARK_INSET)),
    }
}

/// The draft's `hatch`, `repeating-linear-gradient(135deg, hair 0 1.4px, panel 1.4px 6px)`: lines at 45 degrees, 6px
/// apart along their normal, each 1.4px thick, counted from the box's top left.
const HATCH_PERIOD: f32 = 6.;
const HATCH_LINE: f32 = 1.4;

type Xy = (f32, f32);

/// The part of a convex polygon that keeps `side(point) >= 0` (Sutherland-Hodgman, one edge of the clip).
fn clip_to_side(polygon: &[Xy], side: impl Fn(Xy) -> f32) -> Vec<Xy> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (index, &from) in polygon.iter().enumerate() {
        let to = polygon[(index + 1) % polygon.len()];
        let (d_from, d_to) = (side(from), side(to));
        if d_from >= 0. {
            kept.push(from);
        }
        if (d_from >= 0.) != (d_to >= 0.) {
            let t = d_from / (d_from - d_to);
            kept.push((from.0 + t * (to.0 - from.0), from.1 + t * (to.1 - from.1)));
        }
    }
    kept
}

/// The part of a convex polygon between the lines `x + y = low` and `x + y = high`. Empty when none is.
fn clip_to_band(polygon: &[Xy], low: f32, high: f32) -> Vec<Xy> {
    let above = clip_to_side(polygon, |(x, y)| x + y - low);
    if above.is_empty() {
        return above;
    }
    clip_to_side(&above, |(x, y)| high - (x + y))
}

/// Paints the hatch lines of `line` across a cut-corner box, each `thickness` thick across the line.
fn paint_hatch_lines(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    cut: Cut,
    line: Hsla,
    thickness: f32,
) {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let local: Vec<Xy> = outline(bounds, 0., cut)
        .iter()
        .map(|corner| (f32::from(corner.x) - left, f32::from(corner.y) - top))
        .collect();
    // A line's thickness is measured across it, which is root 2 shorter than along `x + y`.
    let (step, thickness) = (
        HATCH_PERIOD * std::f32::consts::SQRT_2,
        thickness * std::f32::consts::SQRT_2,
    );
    let reach = f32::from(bounds.size.width + bounds.size.height);
    let mut start = 0.;
    while start < reach {
        let band = clip_to_band(&local, start, start + thickness);
        let band: Vec<Point<Pixels>> = band
            .iter()
            .map(|&(x, y)| point(px(x + left), px(y + top)))
            .collect();
        if let Some(path) = polygon(&band, PathBuilder::fill()) {
            window.paint_path(path, line);
        }
        start += step;
    }
}

/// A cut-corner box filled with `ground` and crossed by the draft's hatch lines in `line`. Use it as a child of a
/// relative box, under the border.
pub(crate) fn hatch(cut: Cut, line: Hsla, ground: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            if let Some(path) = polygon(&outline(bounds, 0., cut), PathBuilder::fill()) {
                window.paint_path(path, ground);
            }
            paint_hatch_lines(window, bounds, cut, line, HATCH_LINE);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The hatch lines alone, with nothing under them: a cut-corner box crossed by lines of `line`, each `thickness`
/// thick, 6px apart. Use it as a child of a relative box.
pub(crate) fn hatch_lines(cut: Cut, line: Hsla, thickness: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            paint_hatch_lines(window, bounds, cut, line, thickness);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub(crate) fn circle(
    center: Point<Pixels>,
    radius: f32,
    mut builder: PathBuilder,
) -> Option<gpui::Path> {
    let radius = px(radius);
    builder.move_to(point(center.x + radius, center.y));
    builder.arc_to(
        point(radius, radius),
        px(0.),
        false,
        true,
        point(center.x - radius, center.y),
    );
    builder.arc_to(
        point(radius, radius),
        px(0.),
        false,
        true,
        point(center.x + radius, center.y),
    );
    builder.close();
    builder.build().ok()
}

/// The rings are drawn on the web draft's 24-unit grid, where a line is one unit wide.
fn ring_line(size: f32) -> PathBuilder {
    PathBuilder::stroke(px(size / 24.))
}

fn paint_circle(
    window: &mut Window,
    center: Point<Pixels>,
    radius: f32,
    builder: PathBuilder,
    color: Hsla,
) {
    if let Some(path) = circle(center, radius, builder) {
        window.paint_path(path, color);
    }
}

/// A `size` square that draws its rings through `paint`, which gets the window, the middle and the size of one grid unit.
fn ring_canvas(
    size: f32,
    paint: impl Fn(&mut Window, Point<Pixels>, f32) + 'static,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            paint(window, bounds.center(), size / 24.);
        },
    )
    .size(px(size))
    .flex_none()
}

/// How long the new ring's outer circle takes to sweep out, as the draft's `--animate-sweep`.
const SWEEP: Duration = Duration::from_secs(2);

/// How far the new ring's outer circle has swept out, as the draft's `sweep` keyframes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sweep {
    scale: f32,
    opacity: f32,
}

impl Sweep {
    /// Where reduced motion leaves it: at its own size and whole, since the draft does not sweep then.
    const STILL: Self = Self {
        scale: 1.,
        opacity: 1.,
    };

    /// `progress` is the eased share of the two seconds.
    fn at(progress: f32) -> Self {
        Self {
            scale: 0.35 + 0.9 * progress,
            opacity: 1. - progress,
        }
    }
}

/// The ring of a computer just heard nearby: a small circle in a larger one that sweeps out from it every two
/// seconds. With reduced motion the larger one stands still and whole, as the draft draws it, so a screen that must not
/// move still has the ring's shape.
#[derive(IntoElement)]
pub(crate) struct NewRing {
    size: f32,
    accent: Hsla,
}

impl NewRing {
    pub(crate) fn new(size: f32, accent: Hsla) -> Self {
        Self { size, accent }
    }
}

impl RenderOnce for NewRing {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ring = SweptRing {
            size: self.size,
            accent: self.accent,
            sweep: Sweep::STILL,
        };
        // GPUI draws a repeating animation at its start under reduced motion, which here is the outer circle at a third
        // of its size; the draft shows it whole then, so the animation is left out.
        if cx.reduce_motion() {
            return ring.into_any_element();
        }
        ring.with_animation(
            "sweep",
            Animation::new(SWEEP).repeat().with_easing(ease_out),
            |ring, progress| ring.swept(Sweep::at(progress)),
        )
        .into_any_element()
    }
}

/// The new ring with its outer circle at one point of the sweep.
#[derive(IntoElement)]
struct SweptRing {
    size: f32,
    accent: Hsla,
    sweep: Sweep,
}

impl SweptRing {
    fn swept(self, sweep: Sweep) -> Self {
        Self { sweep, ..self }
    }
}

impl RenderOnce for SweptRing {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Self {
            size,
            accent,
            sweep,
        } = self;
        ring_canvas(size, move |window, center, unit| {
            // The draft scales the circle as CSS does, so its line grows with it.
            paint_circle(
                window,
                center,
                10. * unit * sweep.scale,
                PathBuilder::stroke(px(unit * sweep.scale)),
                accent.opacity(sweep.opacity),
            );
            paint_circle(window, center, 4.5 * unit, ring_line(size), accent);
        })
    }
}

/// The ring of a computer that was ignored: a small hollow circle, faint.
pub(crate) fn empty_ring(size: f32, color: Hsla) -> impl IntoElement {
    ring_canvas(size, move |window, center, unit| {
        paint_circle(
            window,
            center,
            3. * unit,
            ring_line(size),
            color.opacity(0.6),
        );
    })
}

/// The ring of a computer that is not connected: a dashed circle, faint.
pub(crate) fn offline_ring(size: f32, color: Hsla) -> impl IntoElement {
    ring_canvas(size, move |window, center, unit| {
        let dashes = [px(2.5 * unit), px(2.5 * unit)];
        paint_circle(
            window,
            center,
            7.5 * unit,
            ring_line(size).dash_array(&dashes),
            color.opacity(0.6),
        );
    })
}

/// The ring of a computer that is on: a circle with a dot in it.
pub(crate) fn live_ring(size: f32, color: Hsla) -> impl IntoElement {
    ring_canvas(size, move |window, center, unit| {
        paint_circle(window, center, 8. * unit, ring_line(size), color);
        paint_circle(window, center, 2.5 * unit, PathBuilder::fill(), color);
    })
}

#[cfg(test)]
mod tests {
    use gpui::{
        Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext, Window, point, px, size,
    };

    use super::*;
    use crate::shared::theme::Theme;

    struct PlateWithMark;

    impl Render for PlateWithMark {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::light();
            div().absolute().left(px(30.)).top(px(40.)).child(
                div()
                    .debug_selector(|| "box".to_owned())
                    .relative()
                    .size(px(100.))
                    .child(plate(Cut::default(), Some(theme.panel), Some(theme.ink)))
                    .child(marks_inside_plate(&[Corner::TopLeft], theme.hair)),
            )
        }
    }

    struct OneNewRing;

    impl Render for OneNewRing {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            NewRing::new(22., Theme::light().accent)
        }
    }

    /// How many frame callbacks are waiting after the ring is drawn: more than none means it asked for another frame.
    fn frames_asked_for(cx: &mut TestAppContext) -> usize {
        let (_ring, window) = cx.add_window_view(|_, _| OneNewRing);
        let mut window: VisualTestContext = window.clone();
        window.run_until_parked();
        window.update(Window::simulate_next_frame)
    }

    #[test]
    fn the_sweep_grows_from_a_third_and_fades_out() {
        for (progress, scale, opacity) in [(0., 0.35, 1.), (0.5, 0.8, 0.5), (1., 1.25, 0.)] {
            let sweep = Sweep::at(progress);
            assert!((sweep.scale - scale).abs() < 1e-6, "scale at {progress}");
            assert!(
                (sweep.opacity - opacity).abs() < 1e-6,
                "opacity at {progress}"
            );
        }
    }

    #[gpui::test]
    fn a_new_ring_keeps_drawing_while_it_sweeps(cx: &mut TestAppContext) {
        assert!(frames_asked_for(cx) > 0);
    }

    #[gpui::test]
    fn with_reduced_motion_a_new_ring_stands_still(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));

        assert_eq!(frames_asked_for(cx), 0);
    }

    #[gpui::test]
    fn a_mark_inside_a_plate_stands_seven_pixels_in(cx: &mut TestAppContext) {
        let (_probe, window) = cx.add_window_view(|_, _| PlateWithMark);
        window.run_until_parked();
        let mut window: VisualTestContext = window.clone();

        let outer = window.debug_bounds("box").expect("the box is drawn");
        let mark = window.debug_bounds("mark").expect("the mark is drawn");

        assert_eq!(mark.origin, outer.origin + point(px(7.), px(7.)));
        assert_eq!(mark.size, size(px(9.), px(9.)));
    }

    /// The area of a polygon, by the shoelace formula.
    fn area(polygon: &[Xy]) -> f32 {
        let twice: f32 = polygon
            .iter()
            .enumerate()
            .map(|(index, &(x0, y0))| {
                let (x1, y1) = polygon[(index + 1) % polygon.len()];
                x0 * y1 - x1 * y0
            })
            .sum();
        twice.abs() / 2.
    }

    #[test]
    fn a_hatch_band_is_clipped_to_the_cut_corner() {
        // A 10 by 10 box with its top right corner cut by 4.
        let cut_box = [(0., 0.), (6., 0.), (10., 4.), (10., 10.), (0., 10.)];

        let band = clip_to_band(&cut_box, 6., 10.);

        // The band between x + y = 6 and x + y = 10 is 32 of the square; the cut takes 4 of it.
        assert!((area(&band) - 28.).abs() < 1e-3, "got {}", area(&band));
        for (x, y) in band {
            assert!(
                (6. - 1e-3..=10. + 1e-3).contains(&(x + y)),
                "({x}, {y}) is in the band"
            );
            assert!(x - y <= 6. + 1e-3, "({x}, {y}) is not in the cut corner");
        }
        assert!(
            clip_to_band(&cut_box, 40., 41.).is_empty(),
            "a band past the box has nothing"
        );
    }

    #[test]
    fn the_window_cut_trims_the_top_right_and_bottom_left_corners() {
        let window = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(50.)));

        let corners = outline(window, 0., Cut::top_right_and_bottom_left(10.));

        assert_eq!(
            corners,
            [
                point(px(0.), px(0.)),
                point(px(90.), px(0.)),
                point(px(100.), px(10.)),
                point(px(100.), px(50.)),
                point(px(10.), px(50.)),
                point(px(0.), px(40.)),
            ]
        );
    }

    #[test]
    fn a_focus_ring_keeps_its_cut_parallel_three_pixels_out() {
        let element = Bounds::new(point(px(20.), px(10.)), size(px(100.), px(50.)));

        let ring = focus_ring_outline(element, Cut::bottom_right(9.));

        // The line's middle: 3px of gap and half of the 1.5px line.
        let out = 3.75;
        let (left, top, right, bottom) = (20. - out, 10. - out, 120. + out, 60. + out);
        let near = |a: Pixels, b: f32| (f32::from(a) - b).abs() < 1e-3;
        assert_eq!(ring.len(), 5, "four sides and one cut");
        assert!(near(ring[0].x, left) && near(ring[0].y, top), "top left");
        assert!(near(ring[1].x, right) && near(ring[1].y, top), "top right");
        let (cut_start, cut_end) = (ring[2], ring[3]);
        assert!(near(cut_start.x, right), "the cut starts on the right side");
        assert!(near(cut_end.y, bottom), "and ends on the bottom side");
        let (dx, dy) = (
            f32::from(cut_start.x - cut_end.x),
            f32::from(cut_end.y - cut_start.y),
        );
        assert!((dx - dy).abs() < 1e-3, "the cut stays at 45 degrees");
        // Distance from the element's own cut edge, x + y = 120 + 60 - 9.
        let distance =
            (f32::from(cut_start.x + cut_start.y) - (120. + 60. - 9.)) / std::f32::consts::SQRT_2;
        assert!(
            (distance - out).abs() < 1e-3,
            "the cut is {out}px from the element's, got {distance}"
        );
    }
}
