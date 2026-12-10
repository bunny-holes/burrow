//! Small pieces of text that more than one View sets the same way.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, AvailableSpace, Bounds, Div, Element, ElementId, FontId, FontWeight, GlobalElementId,
    GlyphId, Hsla, InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, SharedString,
    Size, Style, Styled, TextOverflow, Window, div, point, px, size,
};

use crate::shared::theme::MONO;

/// What a line or a box shows for a value the core does not know: the draft's dash.
pub(crate) const NO_VALUE: &str = "\u{2014}";

/// A round trip in whole milliseconds, to the nearest and never less than 1, so a connection that stands is never read
/// as "0 ms". Past what a `u32` holds it is the most that holds.
pub(crate) fn whole_milliseconds(round_trip: Duration) -> u32 {
    let nearest = (round_trip.as_micros() + 500) / 1000;
    u32::try_from(nearest.max(1)).unwrap_or(u32::MAX)
}

/// The size of `.micro` in the draft (`design/src/routes/layout.css`).
const MICRO_SIZE: f32 = 11.5;

/// The draft's `.micro` letter spacing, in em.
const MICRO_SPACING: f32 = 0.14;

/// The draft's `.micro` line height, in em.
const MICRO_LINE_HEIGHT: f32 = 1.2;

/// A small upper-case line in the mono font, spaced and tall as the draft's `.micro`. The colour is left to the
/// caller, since it depends on what the line sits on.
///
/// GPUI text has no letter spacing, so the line is drawn by `SpacedLine`.
pub(crate) fn micro(text: &str) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(MICRO_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(MICRO_SIZE * MICRO_LINE_HEIGHT))
        .child(spaced_line(text.to_uppercase(), MICRO_SPACING))
}

/// One line of text with `spacing_em` after every letter, in the text style around it and as typed (`micro` is the
/// one that upper-cases). GPUI text has no letter spacing, so the line is drawn by `SpacedLine`.
pub(crate) fn spaced_line(text: impl Into<SharedString>, spacing_em: f32) -> impl IntoElement {
    SpacedLine {
        text: text.into(),
        spacing_em,
    }
}

/// One line of text with the same space after every letter, as CSS `letter-spacing` adds it. GPUI text has no letter
/// spacing; for a monospace font this matches the draft exactly. It takes its font, size, colour and truncation from
/// the text style around it.
struct SpacedLine {
    text: SharedString,
    spacing_em: f32,
}

/// A glyph of the line, placed with the spaces of the letters before it.
struct PlacedGlyph {
    font_id: FontId,
    id: GlyphId,
    /// From the left of the line.
    left: Pixels,
    /// The right edge of the letter and the space after it.
    right: Pixels,
}

/// A line shaped and spaced, ready to be drawn from the baseline.
struct SpacedShape {
    glyphs: Vec<PlacedGlyph>,
    /// The width with the space after the last letter, as CSS counts it.
    width: Pixels,
    font_size: Pixels,
    color: Hsla,
    ascent: Pixels,
    descent: Pixels,
}

/// What `request_layout` hands to `paint`.
struct SpacedLayout {
    line: Arc<SpacedShape>,
    line_height: Pixels,
    /// Set when the text style asks for `.truncate()`.
    ellipsis: Option<Arc<SpacedShape>>,
}

impl Element for SpacedLine {
    type RequestLayoutState = SpacedLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, SpacedLayout) {
        let style = window.text_style();
        let rem_size = window.rem_size();
        let font_size = style.font_size.to_pixels(rem_size);
        // Not `line_height_in_pixels`: that rounds, and the draft's 13.8px line would become 14px.
        let line_height = style.line_height.to_pixels(style.font_size, rem_size);
        let spacing = font_size * self.spacing_em;

        let line = Arc::new(shape(window, &self.text, &style, spacing));
        let ellipsis = match &style.text_overflow {
            Some(TextOverflow::Truncate(ellipsis)) => {
                Some(Arc::new(shape(window, ellipsis, &style, spacing)))
            }
            // Nothing uses these two, so they are not cut: the line is drawn whole and overflows.
            Some(TextOverflow::TruncateStart(_) | TextOverflow::TruncateMiddle(_)) | None => None,
        };

        let natural_width = line.width;
        let layout_id = window.request_measured_layout(
            Style::default(),
            move |known: Size<Option<Pixels>>, available: Size<AvailableSpace>, _, _| {
                // A line that may be cut shrinks to the room it is given, as GPUI text does.
                let width = known.width.unwrap_or(match available.width {
                    AvailableSpace::Definite(room) => natural_width.min(room),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => natural_width,
                });
                size(width, line_height)
            },
        );
        (
            layout_id,
            SpacedLayout {
                line,
                line_height,
                ellipsis,
            },
        )
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut SpacedLayout,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut SpacedLayout,
        _prepaint: &mut (),
        window: &mut Window,
        _cx: &mut App,
    ) {
        let line = &layout.line;
        // The same baseline GPUI's own text uses: the line is centred in its height.
        let top = (layout.line_height - line.ascent - line.descent) / 2.;
        let baseline = bounds.origin.y + top + line.ascent;

        let (kept, ellipsis) = match &layout.ellipsis {
            Some(ellipsis) if bounds.size.width < line.width => {
                let room = bounds.size.width - ellipsis.width;
                let kept = line.glyphs.iter().take_while(|glyph| glyph.right <= room);
                (kept.count(), Some(ellipsis))
            }
            _ => (line.glyphs.len(), None),
        };

        window.paint_layer(|window| {
            for glyph in &line.glyphs[..kept] {
                paint_glyph(window, line, glyph, bounds.origin.x, baseline);
            }
            if let Some(ellipsis) = ellipsis {
                let left = bounds.origin.x
                    + kept
                        .checked_sub(1)
                        .map_or(Pixels::ZERO, |last| line.glyphs[last].right);
                for glyph in &ellipsis.glyphs {
                    paint_glyph(window, ellipsis, glyph, left, baseline);
                }
            }
        });
    }
}

fn paint_glyph(
    window: &mut Window,
    shape: &SpacedShape,
    glyph: &PlacedGlyph,
    left: Pixels,
    baseline: Pixels,
) {
    // A glyph that cannot be drawn leaves out its own letter and nothing else, so the line goes on without it, as it
    // does in GPUI's own text.
    window
        .paint_glyph(
            point(left + glyph.left, baseline),
            glyph.font_id,
            glyph.id,
            shape.font_size,
            shape.color,
        )
        .ok();
}

/// Shapes `text` in the text style around the element and puts `spacing` after every letter.
fn shape(
    window: &Window,
    text: &SharedString,
    style: &gpui::TextStyle,
    spacing: Pixels,
) -> SpacedShape {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let shaped =
        window
            .text_system()
            .layout_line(text, font_size, &[style.to_run(text.len())], None);

    let letters_before =
        |index: usize| text.get(..index).map_or(0, |before| before.chars().count());
    let space_before = |index: usize| spacing * letters_before(index) as f32;

    // A letter ends where the next one starts, even when a fallback font puts the next one in another run.
    let shaped_glyphs: Vec<_> = shaped
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(move |glyph| (run.font_id, glyph)))
        .collect();
    let glyphs = shaped_glyphs
        .iter()
        .enumerate()
        .map(|(n, &(font_id, glyph))| {
            let advance_end = shaped_glyphs
                .get(n + 1)
                .map_or(shaped.width, |(_, next)| next.position.x);
            PlacedGlyph {
                font_id,
                id: glyph.id,
                left: glyph.position.x + space_before(glyph.index),
                right: advance_end + space_before(glyph.index) + spacing,
            }
        })
        .collect();

    SpacedShape {
        glyphs,
        width: shaped.width + spacing * text.chars().count() as f32,
        font_size,
        color: style.color,
        ascent: shaped.ascent,
        descent: shaped.descent,
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::sync::Arc;

    use gpui::{
        AnyElement, Context, InteractiveElement as _, IntoElement, Pixels, Render, TestAppContext,
        TestDispatcher, Window, div, px,
    };

    use super::*;
    use crate::shared::assets;

    /// Shows whatever `make` builds, so a test can draw one element and read the box of a `debug_selector` in it.
    struct Probe {
        make: fn() -> AnyElement,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            (self.make)()
        }
    }

    /// The box the `"probe"` element takes. The platform's own text system is used, since the test one measures every
    /// letter as zero wide, and `#[gpui::test]` would give that one.
    fn size_of_probe(make: fn() -> AnyElement) -> (Pixels, Pixels) {
        let mut app = TestAppContext::build_with_text_system(
            TestDispatcher::new(0),
            None,
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        );
        app.update(assets::load_fonts);
        let (_probe, window) = app.add_window_view(|_, _| Probe { make });
        window.run_until_parked();
        let bounds = window.debug_bounds("probe").expect("the probe is drawn");
        (bounds.size.width, bounds.size.height)
    }

    /// GPUI rounds a measured size up to whole device pixels, and the test window has two per pixel: a box is never
    /// smaller than what its content asks for, and at most half a pixel bigger.
    fn assert_snapped_up_from(actual: Pixels, asked: f32) {
        let actual = f32::from(actual);
        assert!(
            (asked - 0.001..=asked + 0.5).contains(&actual),
            "{actual} is not {asked} snapped up to a device pixel"
        );
    }

    #[test]
    fn micro_spaces_its_letters_as_the_draft_does() {
        let (width, height) = size_of_probe(|| {
            div()
                .flex()
                .child(
                    micro("Burrow")
                        .debug_selector(|| "probe".to_owned())
                        .self_start(),
                )
                .into_any_element()
        });
        // Six letters, each 0.6em of 11.5px advance plus 0.14em of space after it; the line is 1.2em high.
        assert_snapped_up_from(width, 6. * (6.9 + 1.61));
        assert_snapped_up_from(height, 13.8);
    }

    #[test]
    fn a_truncated_micro_stays_inside_its_box() {
        let (width, _) = size_of_probe(|| {
            div()
                .flex()
                .w(px(30.))
                .overflow_hidden()
                .child(
                    micro("FOUND NEARBY")
                        .truncate()
                        .debug_selector(|| "probe".to_owned()),
                )
                .into_any_element()
        });
        assert!(width <= px(30.), "{width:?} fits the 30px box");
    }
}

#[cfg(test)]
mod milliseconds_tests {
    use std::time::Duration;

    use super::whole_milliseconds;

    #[test]
    fn whole_milliseconds_rounds_to_the_nearest_and_never_reads_zero() {
        for (round_trip, expected) in [
            (Duration::from_micros(300), 1),
            (Duration::from_micros(2400), 2),
            (Duration::from_micros(2500), 3),
            (Duration::from_millis(1200), 1200),
            (Duration::ZERO, 1),
            (Duration::MAX, u32::MAX),
        ] {
            assert_eq!(whole_milliseconds(round_trip), expected, "{round_trip:?}");
        }
    }
}
