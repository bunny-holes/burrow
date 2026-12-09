//! CSS gave the web draft these shapes for free: 45-degree cut corners and rings. GPUI draws them as paths, each in a
//! canvas that fills its parent.

use gpui::{
    App, Bounds, FocusHandle, Hsla, InteractiveElement, IntoElement, ParentElement, PathBuilder,
    Pixels, Point, Styled, Window, canvas, div, point, px,
};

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

/// A cut-corner plate: a fill, then a 1px border that follows the cut. Use it as the first child of a relative box.
pub(crate) fn plate(cut: Cut, fill: Option<Hsla>, border: Option<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            if let Some(fill) = fill
                && let Some(path) = polygon(&outline(bounds, 0., cut), PathBuilder::fill())
            {
                window.paint_path(path, fill);
            }
            if let Some(border) = border
                && let Some(path) = polygon(&outline(bounds, 0.5, cut), PathBuilder::stroke(px(1.)))
            {
                window.paint_path(path, border);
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
    BottomRight,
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
    match corner {
        Corner::TopLeft => cross.top(px(MARK_INSET)).left(px(MARK_INSET)),
        Corner::BottomRight => cross.bottom(px(MARK_INSET)).right(px(MARK_INSET)),
    }
}

fn circle(center: Point<Pixels>, radius: f32, mut builder: PathBuilder) -> Option<gpui::Path> {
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

/// The ring of a computer just heard nearby: two circles in the accent colour, on the 24-unit grid of the web draft.
pub(crate) fn new_ring(size: f32, accent: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            let unit = size / 24.;
            let center = bounds.center();
            let rings = [(10. * unit, accent.opacity(0.45)), (4.5 * unit, accent)];
            for (radius, color) in rings {
                if let Some(path) = circle(center, radius, PathBuilder::stroke(px(1.))) {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(size))
    .flex_none()
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, point, px, size};

    use super::*;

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
