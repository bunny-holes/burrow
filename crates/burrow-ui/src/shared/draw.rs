//! CSS gave the web draft these shapes for free: 45-degree cut corners and rings. GPUI draws them as paths, each in a
//! canvas that fills its parent.

use gpui::{
    App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, point, px,
};

/// How much each corner is cut, in pixels. Zero keeps the corner square.
#[derive(Clone, Copy)]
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

    /// Only the top right corner is cut.
    pub(crate) fn top_right(size: f32) -> Self {
        Self {
            top_left: 0.,
            top_right: size,
            bottom_right: 0.,
            bottom_left: 0.,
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
    corners.push(point(px(left), px(top + top_left)));
    corners
}

fn polygon(corners: &[Point<Pixels>], mut builder: PathBuilder) -> Option<gpui::Path> {
    let (first, rest) = corners.split_first()?;
    builder.move_to(*first);
    for corner in rest {
        builder.line_to(*corner);
    }
    builder.close();
    builder.build().ok()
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
