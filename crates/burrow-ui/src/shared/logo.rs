//! The burrow mark of the web draft (`Logo.svelte`), drawn as paths so its colours follow the theme. The draft's
//! coordinates are on a 32-unit square; every length here is in those units until a `Frame` scales it.

use saseon::draw::polygon;
use saseon::theme::Theme;
use saseon::{
    App, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, point, px,
};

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
) -> Option<saseon::Path> {
    let [start, end] = axis_ends(center, long, degrees);
    let radii = point(frame.length(long), frame.length(short));
    builder.move_to(frame.at(start));
    builder.arc_to(radii, px(degrees), false, true, frame.at(end));
    builder.arc_to(radii, px(degrees), false, true, frame.at(start));
    builder.close();
    builder.build().ok()
}

/// The lower half of the hole, closed by its own chord: it covers the ears' feet so they rise out of the hole.
fn hole_front(frame: Frame, mut builder: PathBuilder) -> Option<saseon::Path> {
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

fn fill(window: &mut Window, color: Hsla, path: impl FnOnce(PathBuilder) -> Option<saseon::Path>) {
    if let Some(path) = path(PathBuilder::fill()) {
        window.paint_path(path, color);
    }
}

fn stroke(
    frame: Frame,
    window: &mut Window,
    color: Hsla,
    path: impl FnOnce(PathBuilder) -> Option<saseon::Path>,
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

/// The side of `mark`, in pixels: one for each unit of the draft's square with two units of air around it, which is the
/// menu bar's 18 points on a screen of twice the density.
#[cfg(target_os = "macos")]
pub(crate) const MARK_SIDE: u32 = 36;

/// The burrow mark in one colour, for the menu bar, as RGBA rows: the plate with the ears and the hole cut out of it.
/// The system colours it, so only how much of each pixel the mark covers counts.
#[cfg(target_os = "macos")]
pub(crate) fn mark() -> Vec<u8> {
    const AIR: f32 = (MARK_SIDE as f32 - UNITS) / 2.;
    /// Points looked at along each side of a pixel, for smooth edges.
    const POINTS: u32 = 4;
    let place = |pixel: u32, point: u32| pixel as f32 + (point as f32 + 0.5) / POINTS as f32 - AIR;
    let mut rgba = Vec::with_capacity((MARK_SIDE * MARK_SIDE * 4) as usize);
    for row in 0..MARK_SIDE {
        for column in 0..MARK_SIDE {
            let covered = (0..POINTS * POINTS)
                .filter(|point| {
                    mark_covers((place(column, point % POINTS), place(row, point / POINTS)))
                })
                .count() as u32;
            rgba.extend([0, 0, 0, (covered * 255 / (POINTS * POINTS)) as u8]);
        }
    }
    rgba
}

/// Whether the one-colour mark covers a point of the draft's square. The plate fills the whole square, as its border
/// does in the logo.
#[cfg(target_os = "macos")]
fn mark_covers((x, y): (f32, f32)) -> bool {
    /// How far the cut corner reaches: the outer edge of the border from (25, 0.5) to (31.5, 7).
    const CUT: f32 = 25.2;
    let on_plate = (0. ..UNITS).contains(&x) && (0. ..UNITS).contains(&y) && x - y <= CUT;
    let in_hole = in_ellipse((x, y), HOLE_CENTER, HOLE_RADII, 0.);
    let in_ear = EARS
        .into_iter()
        .any(|(center, tilt)| in_ellipse((x, y), center, EAR_RADII, ear_axis_degrees(tilt)));
    on_plate && !in_hole && !in_ear
}

/// Whether a point is inside an ellipse whose long axis is turned `degrees` clockwise from pointing right.
#[cfg(target_os = "macos")]
fn in_ellipse(
    (x, y): (f32, f32),
    center: (f32, f32),
    (long, short): (f32, f32),
    degrees: f32,
) -> bool {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (x - center.0, y - center.1);
    let along = (dx * cos + dy * sin) / long;
    let across = (dy * cos - dx * sin) / short;
    along * along + across * across <= 1.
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
    #[cfg(target_os = "macos")]
    #[test]
    fn the_mark_is_the_plate_with_the_ears_and_the_hole_cut_out() {
        assert!(mark_covers((2., 2.)), "the plate");
        assert!(!mark_covers((31., 1.)), "the cut corner");
        assert!(!mark_covers(HOLE_CENTER), "the hole");
        for (center, tilt) in EARS {
            assert!(!mark_covers(center), "the ear");
            let [top, bottom] = axis_ends(center, EAR_RADII.0 - 0.1, ear_axis_degrees(tilt));
            assert!(!mark_covers(top) && !mark_covers(bottom), "the ear's ends");
        }
        assert!(mark_covers((16., 10.)), "between the ears");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_mark_has_clear_air_around_it() {
        let rgba = mark();
        let alpha = |column: u32, row: u32| rgba[((row * MARK_SIDE + column) * 4 + 3) as usize];

        assert_eq!(rgba.len(), (MARK_SIDE * MARK_SIDE * 4) as usize);
        for edge in 0..MARK_SIDE {
            for air in [0, 1, MARK_SIDE - 2, MARK_SIDE - 1] {
                assert_eq!(alpha(edge, air), 0);
                assert_eq!(alpha(air, edge), 0);
            }
        }
        assert_eq!(alpha(2, 2), 255);
    }
}
