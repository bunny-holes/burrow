//! The little graph of a computer's recent round trips.

use saseon::{
    App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels,
    Point, Styled as _, Window, canvas, div, point, px,
};

const WIDTH: f32 = 96.;
const HEIGHT: f32 = 20.;
/// A round trip this long, in milliseconds, reaches the top of the graph; a longer one stays there.
const CEILING_MS: f32 = 10.;
/// How many round trips the graph holds.
const SPAN: usize = 40;

/// The draft's graph: a baseline, and over it the round trips as a line, oldest at the left. A computer with fewer than
/// two round trips has the baseline only.
pub(super) fn sparkline(samples: Vec<f32>, line: Hsla, baseline: Hsla) -> impl IntoElement {
    div()
        .debug_selector(|| "sparkline".into())
        .flex_none()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window: &mut Window, _: &mut App| {
                    let corner = bounds.origin;
                    let floor = HEIGHT - 0.5;
                    stroke(
                        window,
                        &[
                            point(px(0.), px(floor)) + corner,
                            point(px(WIDTH), px(floor)) + corner,
                        ],
                        baseline,
                    );
                    let points = sparkline_points(&samples);
                    if points.len() >= 2 {
                        let moved: Vec<_> = points.into_iter().map(|p| p + corner).collect();
                        stroke(window, &moved, line);
                    }
                },
            )
            .size_full(),
        )
}

/// A 1px line through `points`, not closed and not filled.
fn stroke(window: &mut Window, points: &[Point<Pixels>], color: Hsla) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    let mut builder = PathBuilder::stroke(px(1.));
    builder.move_to(*first);
    for next in rest {
        builder.line_to(*next);
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Where the line goes, from the graph's top left. The last `SPAN` round trips are kept, and the first stands at the
/// left edge. The draft spaces them by 39 even when it has fewer, so a short history ends short of the right edge.
fn sparkline_points(samples: &[f32]) -> Vec<Point<Pixels>> {
    let kept = &samples[samples.len().saturating_sub(SPAN)..];
    kept.iter()
        .enumerate()
        .map(|(index, &milliseconds)| {
            let across = index as f32 / (SPAN - 1) as f32 * WIDTH;
            let down = HEIGHT - milliseconds.min(CEILING_MS) / CEILING_MS * HEIGHT;
            point(px(across), px(down))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: Point<Pixels>, x: f32, y: f32) -> bool {
        (f32::from(actual.x) - x).abs() < 0.01 && (f32::from(actual.y) - y).abs() < 0.01
    }

    #[test]
    fn the_points_follow_the_drafts_scale() {
        let step = 96. / 39.;

        let points = sparkline_points(&[2., 2., 3., 4.]);

        assert_eq!(points.len(), 4);
        assert!(near(points[0], 0., 16.), "{:?}", points[0]);
        assert!(near(points[1], step, 16.), "{:?}", points[1]);
        assert!(near(points[2], 2. * step, 14.), "{:?}", points[2]);
        assert!(near(points[3], 3. * step, 12.), "{:?}", points[3]);
    }

    #[test]
    fn a_round_trip_past_the_top_stays_at_the_top() {
        let points = sparkline_points(&[15., 15.]);

        assert!(near(points[0], 0., 0.), "{:?}", points[0]);
        assert!(near(points[1], 96. / 39., 0.), "{:?}", points[1]);
    }

    #[test]
    fn only_the_last_forty_samples_are_drawn() {
        let samples: Vec<f32> = (0..41).map(|n| n as f32 % 10.).collect();

        let points = sparkline_points(&samples);

        assert_eq!(points.len(), 40);
        // The second sample is 1ms, so the first point stands 18px down, at the left edge.
        assert!(near(points[0], 0., 18.), "{:?}", points[0]);
        assert!(near(points[39], 96., 20. - samples[40] / 10. * 20.));
    }
}
