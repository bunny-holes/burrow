//! The few shapes CSS gave the web draft for free and GPUI does not: 45-degree cut corners, rings, hatching,
//! dashed grid lines, crosshair marks and selection brackets. Each paints inside a canvas that fills its parent.
use gpui::{
    App, Bounds, ContentMask, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window,
    canvas, div, point, prelude::*, px,
};

/// How much each corner is cut, in pixels. Zero keeps the corner square.
#[derive(Clone, Copy, Default)]
pub struct Cut {
    pub tl: f32,
    pub tr: f32,
    pub br: f32,
    pub bl: f32,
}

impl Cut {
    pub const NONE: Cut = Cut {
        tl: 0.,
        tr: 0.,
        br: 0.,
        bl: 0.,
    };
    pub fn tr(n: f32) -> Cut {
        Cut { tr: n, ..Cut::NONE }
    }
    pub fn br(n: f32) -> Cut {
        Cut { br: n, ..Cut::NONE }
    }
}

fn outline(b: Bounds<Pixels>, inset: f32, cut: Cut) -> Vec<Point<Pixels>> {
    let (x0, y0) = (f32::from(b.origin.x) + inset, f32::from(b.origin.y) + inset);
    let (x1, y1) = (
        f32::from(b.origin.x + b.size.width) - inset,
        f32::from(b.origin.y + b.size.height) - inset,
    );
    // An inset outline keeps the 45-degree edge parallel: the cut shrinks by inset * (sqrt 2 - 1).
    let k = |c: f32| {
        if c > 0. {
            (c - inset * 0.414).max(0.)
        } else {
            0.
        }
    };
    let (tl, tr, br, bl) = (k(cut.tl), k(cut.tr), k(cut.br), k(cut.bl));
    let mut p = Vec::with_capacity(8);
    p.push(point(px(x0 + tl), px(y0)));
    p.push(point(px(x1 - tr), px(y0)));
    if tr > 0. {
        p.push(point(px(x1), px(y0 + tr)));
    }
    p.push(point(px(x1), px(y1 - br)));
    if br > 0. {
        p.push(point(px(x1 - br), px(y1)));
    }
    p.push(point(px(x0 + bl), px(y1)));
    if bl > 0. {
        p.push(point(px(x0), px(y1 - bl)));
    }
    p.push(point(px(x0), px(y0 + tl)));
    p
}

fn polygon(points: &[Point<Pixels>], mut b: PathBuilder) -> Option<gpui::Path> {
    b.move_to(points[0]);
    for p in &points[1..] {
        b.line_to(*p);
    }
    b.close();
    b.build().ok()
}

/// Paints a cut-corner plate: a fill, then a 1px border that follows the cut. Use it as the first child of a relative box.
pub fn plate(cut: Cut, fill: Option<Hsla>, border: Option<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window: &mut Window, _: &mut App| {
            if let Some(fill) = fill
                && let Some(p) = polygon(&outline(b, 0., cut), PathBuilder::fill())
            {
                window.paint_path(p, fill);
            }
            if let Some(border) = border
                && let Some(p) = polygon(&outline(b, 0.5, cut), PathBuilder::stroke(px(1.)))
            {
                window.paint_path(p, border);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Diagonal hatching for an offline plate, clipped to the box. The cut corner is repainted with the colour behind.
pub fn hatch(color: Hsla, cut: Cut, behind: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window: &mut Window, _: &mut App| {
            window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let step = 6.0 * std::f32::consts::SQRT_2;
                let mut x = -h;
                while x < w + h {
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(point(b.origin.x + px(x), b.origin.y + b.size.height));
                    pb.line_to(point(b.origin.x + px(x + h), b.origin.y));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    x += step;
                }
                if cut.tr > 0. {
                    let (x1, y0) = (b.origin.x + b.size.width, b.origin.y);
                    let tri = [
                        point(x1 - px(cut.tr), y0),
                        point(x1, y0),
                        point(x1, y0 + px(cut.tr)),
                    ];
                    if let Some(p) = polygon(&tri, PathBuilder::fill()) {
                        window.paint_path(p, behind);
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn circle(c: Point<Pixels>, r: f32, b: PathBuilder) -> Option<gpui::Path> {
    let mut b = b;
    let r = px(r);
    b.move_to(point(c.x + r, c.y));
    b.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
    b.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
    b.close();
    b.build().ok()
}

/// An arc from twelve o'clock, clockwise, covering `share` of the circle (0..=1).
pub fn arc(c: Point<Pixels>, r: f32, share: f32, width: f32) -> Option<gpui::Path> {
    let share = share.clamp(0., 1.);
    if share >= 0.999 {
        return circle(c, r, PathBuilder::stroke(px(width)));
    }
    if share <= 0.001 {
        return None;
    }
    let a0 = -std::f32::consts::FRAC_PI_2;
    let a1 = a0 + share * std::f32::consts::TAU;
    let at = |a: f32| point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(at(a0));
    b.arc_to(point(px(r), px(r)), px(0.), share > 0.5, true, at(a1));
    b.build().ok()
}

#[derive(Clone, Copy, PartialEq)]
pub enum RingKind {
    This,
    Live,
    Offline,
    New,
    Empty,
}

/// The five computer states as rings, drawn on the same 24-unit grid as the web draft.
pub fn ring(kind: RingKind, size: f32, ink: Hsla, accent: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window: &mut Window, _: &mut App| {
            let s = size / 24.;
            let c = b.center();
            let paint = |w: &mut Window, p: Option<gpui::Path>, col: Hsla| {
                if let Some(p) = p {
                    w.paint_path(p, col);
                }
            };
            match kind {
                RingKind::This => {
                    paint(
                        window,
                        circle(c, 9. * s, PathBuilder::stroke(px(2.5 * s))),
                        ink,
                    );
                    paint(window, circle(c, 3. * s, PathBuilder::fill()), accent);
                }
                RingKind::Live => {
                    paint(
                        window,
                        circle(c, 8. * s, PathBuilder::stroke(px(s.max(1.)))),
                        ink,
                    );
                    paint(window, circle(c, 2.5 * s, PathBuilder::fill()), ink);
                }
                RingKind::Offline => {
                    let dash =
                        PathBuilder::stroke(px(s.max(1.))).dash_array(&[px(2.5 * s), px(2.5 * s)]);
                    paint(window, circle(c, 7.5 * s, dash), ink.opacity(0.6));
                }
                RingKind::New => {
                    paint(
                        window,
                        circle(c, 10. * s, PathBuilder::stroke(px(1.))),
                        accent.opacity(0.45),
                    );
                    paint(
                        window,
                        circle(c, 4.5 * s, PathBuilder::stroke(px(1.))),
                        accent,
                    );
                }
                RingKind::Empty => {
                    paint(
                        window,
                        circle(c, 3. * s, PathBuilder::stroke(px(1.))),
                        ink.opacity(0.6),
                    );
                }
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// Dashed cell lines and crosshair joins for a cols x rows board.
pub fn grid_lines(cols: usize, rows: usize, hair: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window: &mut Window, _: &mut App| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let (cw, ch) = (w / cols as f32, h / rows as f32);
            let o = b.origin;
            let line =
                |win: &mut Window, a: Point<Pixels>, z: Point<Pixels>, dashed: bool, col: Hsla| {
                    let mut pb = PathBuilder::stroke(px(1.));
                    if dashed {
                        pb = pb.dash_array(&[px(3.), px(5.)]);
                    }
                    pb.move_to(a);
                    pb.line_to(z);
                    if let Ok(p) = pb.build() {
                        win.paint_path(p, col);
                    }
                };
            for c in 1..cols {
                let x = o.x + px(c as f32 * cw + 0.5);
                line(
                    window,
                    point(x, o.y),
                    point(x, o.y + b.size.height),
                    true,
                    hair.opacity(0.7),
                );
            }
            for r in 1..rows {
                let y = o.y + px(r as f32 * ch + 0.5);
                line(
                    window,
                    point(o.x, y),
                    point(o.x + b.size.width, y),
                    true,
                    hair.opacity(0.7),
                );
            }
            for c in 0..=cols {
                for r in 0..=rows {
                    let x = o.x + px((c as f32 * cw).min(w - 0.5) + 0.5);
                    let y = o.y + px((r as f32 * ch).min(h - 0.5) + 0.5);
                    line(
                        window,
                        point(x - px(4.), y),
                        point(x + px(4.), y),
                        false,
                        hair,
                    );
                    line(
                        window,
                        point(x, y - px(4.)),
                        point(x, y + px(4.)),
                        false,
                        hair,
                    );
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A 9px crosshair mark, placed 6px in from a square corner.
pub fn cross(hair: Hsla, top: bool, left: bool) -> impl IntoElement {
    let mut d = div().absolute().size(px(9.));
    d = if top { d.top(px(6.)) } else { d.bottom(px(6.)) };
    d = if left {
        d.left(px(6.))
    } else {
        d.right(px(6.))
    };
    d.child(
        div()
            .absolute()
            .left(px(4.))
            .top_0()
            .w(px(1.))
            .h(px(9.))
            .bg(hair),
    )
    .child(
        div()
            .absolute()
            .top(px(4.))
            .left_0()
            .h(px(1.))
            .w(px(9.))
            .bg(hair),
    )
}

/// Four accent corners 6px outside a selected box.
pub fn brackets(accent: Hsla) -> impl IntoElement {
    let k = px(9.);
    let t = px(1.5);
    let o = px(-6.);
    let bar = |w, h| div().absolute().w(w).h(h).bg(accent);
    div()
        .absolute()
        .top(o)
        .left(o)
        .right(o)
        .bottom(o)
        .child(bar(k, t).top_0().left_0())
        .child(bar(t, k).top_0().left_0())
        .child(bar(k, t).top_0().right_0())
        .child(bar(t, k).top_0().right_0())
        .child(bar(k, t).bottom_0().right_0())
        .child(bar(t, k).bottom_0().right_0())
        .child(bar(k, t).bottom_0().left_0())
        .child(bar(t, k).bottom_0().left_0())
}
