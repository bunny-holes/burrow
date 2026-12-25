//! How a place looks wherever it is shown: its mark, and what is said of its networks.

use burrow_domain::Mark;
use saseon::theme::MONO;
use saseon::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, SharedString, Styled as _, Window, canvas, div, point, px,
};

/// The side of the draft's square (`design/src/lib/placeMarks.ts`), in its own units.
const UNITS: f32 = 16.;
/// The foot every shape has: the entrance of a burrow, cut out of its middle.
const ENTRANCE: &str = "H10V12A2 2 0 0 0 6 12V15Z";
/// Outside of every place: an entrance nobody has dug yet, drawn dashed, with a band across it.
const NOT_DUG: &str = "M1 14.5V9A7 7 0 0 1 15 9V14.5Z";
const BAND: &str = "M3 12L10 5H13L6 12Z";

/// The mark of a place, or the sign for being outside of every one. It takes the colour of the text around it.
#[derive(IntoElement)]
pub(crate) struct PlaceMark {
    mark: Option<Mark>,
    size: f32,
}

impl PlaceMark {
    pub(crate) fn new(mark: Option<Mark>, size: f32) -> Self {
        Self { mark, size }
    }
}

impl RenderOnce for PlaceMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { mark, size } = self;
        let drawn: AnyElement = match mark {
            Some(Mark::Number(number)) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .font_family(MONO)
                .font_weight(FontWeight::BOLD)
                .text_size(px(size * 11. / UNITS))
                .line_height(px(size))
                .child(number.to_string())
                .into_any_element(),
            Some(mark) => shape(silhouette(mark), size),
            None => outside(size),
        };
        div().size(px(size)).flex_none().child(drawn)
    }
}

fn silhouette(mark: Mark) -> &'static str {
    match mark {
        Mark::Steps => "M1 15V9L5 5V9L9 5V9L15 3V15",
        Mark::Ears => "M1 15V11L4 8L2 2L4 0L7 3V7H9V3L12 0L14 2L12 8L15 11V15",
        Mark::Peak => "M0 15L8 1L16 15",
        Mark::Clover => "M3 15A4 4 0 1 1 4 7A4 4 0 1 1 12 7A4 4 0 1 1 13 15",
        Mark::Fort => "M1 15V2H4V5H6V2H10V5H12V2H15V15",
        Mark::Spruce => "M3 15L0 12L5 7H2L8 1L14 7H11L16 12L13 15",
        Mark::Mushroom => "M3 15V10H0V8A8 8 0 0 1 16 8V10H13V15",
        Mark::Kite => "M5 15L0 8L8 0L16 8L11 15",
        Mark::Wing => "M1 15V2L7 8H9L15 2V11L11 15",
        Mark::Crown => "M2 15L0 4L5 7L8 1L11 7L16 4L14 15",
        Mark::Plus => "M4 15V12H0V5H4V1H12V5H16V12H12V15",
        Mark::Moon => "M5 15A7.5 7.5 0 0 1 7 0A7 7 0 0 0 15 9L11 15",
        // Drawn in digits.
        Mark::Number(_) => "",
    }
}

fn shape(silhouette: &'static str, size: f32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let path = format!("{silhouette}{ENTRANCE}");
            let color = window.text_style().color;
            if let Some(path) = trace(&path, bounds.origin, size, PathBuilder::fill()) {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
    .into_any_element()
}

fn outside(size: f32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let color = window.text_style().color;
            let unit = size / UNITS;
            let dashed = PathBuilder::stroke(px(unit)).dash_array(&[px(2. * unit), px(1.5 * unit)]);
            for (path, builder) in [(NOT_DUG, dashed), (BAND, PathBuilder::fill())] {
                if let Some(path) = trace(path, bounds.origin, size, builder) {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
    .into_any_element()
}

/// The draft's path, with its square at `origin` and `size` wide. The paths here have only the commands M, L, H, V, A and
/// Z, all from the square's corner.
fn trace(
    path: &str,
    origin: Point<Pixels>,
    size: f32,
    mut builder: PathBuilder,
) -> Option<saseon::Path> {
    let unit = size / UNITS;
    let there = |(x, y): (f32, f32)| point(origin.x + px(x * unit), origin.y + px(y * unit));
    let mut at = (0., 0.);
    for (command, numbers) in commands(path) {
        match (command, numbers.as_slice()) {
            ("M", &[x, y]) => {
                at = (x, y);
                builder.move_to(there(at));
            }
            ("L", &[x, y]) => {
                at = (x, y);
                builder.line_to(there(at));
            }
            ("H", &[x]) => {
                at.0 = x;
                builder.line_to(there(at));
            }
            ("V", &[y]) => {
                at.1 = y;
                builder.line_to(there(at));
            }
            ("A", &[rx, ry, turned, large, sweep, x, y]) => {
                at = (x, y);
                let radii = point(px(rx * unit), px(ry * unit));
                builder.arc_to(radii, px(turned), large != 0., sweep != 0., there(at));
            }
            ("Z", []) => builder.close(),
            _ => return None,
        }
    }
    builder.build().ok()
}

/// Each letter of a path with the numbers after it.
fn commands(path: &str) -> impl Iterator<Item = (&str, Vec<f32>)> {
    let letters: Vec<usize> = path
        .char_indices()
        .filter(|(_, letter)| letter.is_ascii_uppercase())
        .map(|(at, _)| at)
        .collect();
    let ends = letters.iter().skip(1).copied().chain([path.len()]);
    let parts: Vec<_> = letters.iter().copied().zip(ends).collect();
    parts.into_iter().map(move |(start, end)| {
        let (letter, numbers) = path[start..end].split_at(1);
        let numbers = numbers.split_whitespace();
        (letter, numbers.filter_map(|n| n.parse().ok()).collect())
    })
}

/// How many networks open a place.
pub(crate) fn networks_text(count: usize) -> SharedString {
    if count == 1 {
        "1 network".into()
    } else {
        format!("{count} networks").into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_is_drawn_and_no_two_alike() {
        let origin = point(px(0.), px(0.));
        let mut drawn = Vec::new();
        for mark in Mark::SHAPES {
            let path = format!("{}{ENTRANCE}", silhouette(mark));
            assert!(
                trace(&path, origin, 32., PathBuilder::fill()).is_some(),
                "{mark}"
            );
            assert!(!drawn.contains(&path), "{mark}");
            drawn.push(path);
        }
        for path in [NOT_DUG, BAND] {
            assert!(trace(path, origin, 32., PathBuilder::fill()).is_some());
        }
    }

    #[test]
    fn a_path_that_is_not_understood_is_not_drawn() {
        let origin = point(px(0.), px(0.));
        for path in ["M1", "M1 1C2 2 3 3 4 4", "M1 1A2 2"] {
            assert!(
                trace(path, origin, 16., PathBuilder::fill()).is_none(),
                "{path}"
            );
        }
    }

    #[test]
    fn networks_are_counted_in_words() {
        assert_eq!(networks_text(1), "1 network");
        assert_eq!(networks_text(0), "0 networks");
        assert_eq!(networks_text(3), "3 networks");
    }
}
