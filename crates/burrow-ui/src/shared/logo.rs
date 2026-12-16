//! The burrow mark of the web draft (`Logo.svelte`), drawn as paths so its colours follow the theme. The draft's
//! coordinates are on a 32-unit square; every length here is in those units until a `Frame` scales it.

use gpui::{App, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, point, px};
use saseon::draw::polygon;
use saseon::theme::Theme;

use crate::shared::theme::logo_colors;

/// The side of the draft's square, in its own units.
const UNITS: f32 = 32.;

const HOLE_CENTER: (f32, f32) = (16., 24.);
const HOLE_RADII: (f32, f32) = (10., 3.4);
/// Each ear: its centre and how far the draft turns it (SVG `rotate`: clockwise, in degrees).
const EARS: [((f32, f32), f32); 2] = [((12., 14.5), -12.), ((20., 14.5), 12.)];
/// An ear's half height and half width, and the same for the pink inside it.
const EAR_RADII: (f32, f32) = (8.3, 2.8);
const EAR_INSIDE_RADII: (f32, f32) = (5.8, 1.2);

/// Where the 32-unit square sits and how much it is scaled.
#[derive(Clone, Copy)]
struct Frame {
    origin: Point<Pixels>,
    scale: f32,
}

impl Frame {
    fn new(origin: Point<Pixels>, size: f32) -> Self {
        Self {
            origin,
            scale: size / UNITS,
        }
    }

    fn at(self, (x, y): (f32, f32)) -> Point<Pixels> {
        point(
            self.origin.x + px(x * self.scale),
            self.origin.y + px(y * self.scale),
        )
    }

    fn length(self, units: f32) -> Pixels {
        px(units * self.scale)
    }
}

/// The plate's corners: the square with its top right cut, from the draft's path `M.5 .5H25L31.5 7V31.5H.5Z`. The
/// half unit keeps the 1-unit border inside the square.
fn plate_corners(frame: Frame) -> [Point<Pixels>; 5] {
    [
        (0.5, 0.5),
        (25., 0.5),
        (31.5, 7.),
        (31.5, 31.5),
        (0.5, 31.5),
    ]
    .map(|corner| frame.at(corner))
}

/// The two ends of an ellipse's long axis: the centre, moved half the axis one way and the other, with the axis turned
/// `degrees` clockwise from pointing right (the screen's y grows downward).
fn axis_ends(center: (f32, f32), half_length: f32, degrees: f32) -> [(f32, f32); 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (half_length * cos, half_length * sin);
    [
        (center.0 - dx, center.1 - dy),
        (center.0 + dx, center.1 + dy),
    ]
}

/// An ellipse as two half ellipses between the ends of its long axis.
fn ellipse(
    frame: Frame,
    center: (f32, f32),
    (long, short): (f32, f32),
    degrees: f32,
    mut builder: PathBuilder,
) -> Option<gpui::Path> {
    let [start, end] = axis_ends(center, long, degrees);
    let radii = point(frame.length(long), frame.length(short));
    builder.move_to(frame.at(start));
    builder.arc_to(radii, px(degrees), false, true, frame.at(end));
    builder.arc_to(radii, px(degrees), false, true, frame.at(start));
    builder.close();
    builder.build().ok()
}

/// The lower half of the hole, closed by its own chord: it covers the ears' feet so they rise out of the hole.
fn hole_front(frame: Frame, mut builder: PathBuilder) -> Option<gpui::Path> {
    let (cx, cy) = HOLE_CENTER;
    builder.move_to(frame.at((cx - HOLE_RADII.0, cy)));
    builder.arc_to(
        point(frame.length(HOLE_RADII.0), frame.length(HOLE_RADII.1)),
        px(0.),
        false,
        false,
        frame.at((cx + HOLE_RADII.0, cy)),
    );
    builder.close();
    builder.build().ok()
}

/// An ear's long axis stands on the draft's vertical, so it is a quarter turn from the x axis the arc is measured on.
fn ear_axis_degrees(tilt: f32) -> f32 {
    tilt + 90.
}

fn fill(window: &mut Window, color: Hsla, path: impl FnOnce(PathBuilder) -> Option<gpui::Path>) {
    if let Some(path) = path(PathBuilder::fill()) {
        window.paint_path(path, color);
    }
}

fn stroke(
    frame: Frame,
    window: &mut Window,
    color: Hsla,
    path: impl FnOnce(PathBuilder) -> Option<gpui::Path>,
) {
    if let Some(path) = path(PathBuilder::stroke(frame.length(1.))) {
        window.paint_path(path, color);
    }
}

fn paint(frame: Frame, theme: &Theme, window: &mut Window) {
    let logo = logo_colors();
    fill(window, theme.accent(), |builder| {
        polygon(&plate_corners(frame), builder)
    });
    stroke(frame, window, theme.ink(), |builder| {
        polygon(&plate_corners(frame), builder)
    });
    fill(window, logo.hole, |builder| {
        ellipse(
            frame,
            HOLE_CENTER,
            (HOLE_RADII.0, HOLE_RADII.1),
            0.,
            builder,
        )
    });
    for (center, tilt) in EARS {
        let axis = ear_axis_degrees(tilt);
        fill(window, logo.ear, |builder| {
            ellipse(frame, center, EAR_RADII, axis, builder)
        });
        stroke(frame, window, theme.onaccent(), |builder| {
            ellipse(frame, center, EAR_RADII, axis, builder)
        });
    }
    for (center, tilt) in EARS {
        fill(window, logo.ear_inside, |builder| {
            ellipse(
                frame,
                center,
                EAR_INSIDE_RADII,
                ear_axis_degrees(tilt),
                builder,
            )
        });
    }
    fill(window, logo.hole, |builder| hole_front(frame, builder));
}

/// The burrow mark, `size` pixels square.
pub(crate) fn logo(size: f32, theme: &Theme) -> impl IntoElement {
    let theme = *theme;
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            paint(Frame::new(bounds.origin, size), &theme, window);
        },
    )
    .size(px(size))
    .flex_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_origin(size: f32) -> Frame {
        Frame::new(point(px(0.), px(0.)), size)
    }

    fn assert_near(actual: (f32, f32), expected: (f32, f32)) {
        assert!(
            (actual.0 - expected.0).abs() < 1e-4 && (actual.1 - expected.1).abs() < 1e-4,
            "{actual:?} is not {expected:?}"
        );
    }

    #[test]
    fn the_plate_is_the_drafts_cut_square_scaled_to_size() {
        let corners = |scale: f32| {
            [
                (0.5, 0.5),
                (25., 0.5),
                (31.5, 7.),
                (31.5, 31.5),
                (0.5, 31.5),
            ]
            .map(|(x, y)| point(px(x * scale), px(y * scale)))
        };

        assert_eq!(plate_corners(at_origin(32.)), corners(1.));
        assert_eq!(plate_corners(at_origin(64.)), corners(2.));
    }

    #[test]
    fn a_tilted_ear_ends_on_its_long_axis() {
        let [left, right] = axis_ends((12., 14.5), 8.3, 0.);
        assert_near(left, (12. - 8.3, 14.5));
        assert_near(right, (12. + 8.3, 14.5));

        let [top, bottom] = axis_ends((12., 14.5), 8.3, 90.);
        assert_near(top, (12., 14.5 - 8.3));
        assert_near(bottom, (12., 14.5 + 8.3));
    }
}
