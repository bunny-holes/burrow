use burrow_domain::{Cell, DESK_COLUMNS, DESK_ROWS};
use gpui::{
    App, ContentMask, InteractiveElement, IntoElement, ParentElement, PathBuilder, Pixels, Point,
    RenderOnce, Size, Styled, Window, canvas, div, point, px, relative, size,
};

use super::board_card_view::{BoardCardState, BoardCardView, STEM};
use crate::shared::draw::circle;
use crate::shared::theme::{MONO, Theme};

/// The board is 80 to 36 across, so a cell is four to three.
const ASPECT: f32 = 80. / 36.;
/// The dashes of a cell's edge: 3px drawn, 5px skipped.
const DASH: [f32; 2] = [3., 5.];
/// How far a cross reaches from where the cells meet.
const CROSS_ARM: f32 = 4.;

/// A card stands in its cell with these margins, as fractions of the cell's width (the draft's `mx-[11%] mt-[10.5%]
/// mb-[19.5%]`): the same on every side of the cell, so the cell's four-to-three shape gives the card a screen's.
const MARGIN_SIDE: f32 = 0.11;
const MARGIN_TOP: f32 = 0.105;
const MARGIN_BOTTOM: f32 = 0.195;

/// The screen of a card as the draft's joins see it (its `box`): the side margin and the width are shares of the cell's
/// width, as the card stands; the top margin and the height are shares of the cell's height, which the four-to-three
/// cell makes the card's own to a tenth of a pixel.
const SCREEN_WIDTH: f32 = 1. - 2. * MARGIN_SIDE;
const SCREEN_TOP: f32 = 0.14;
const SCREEN_HEIGHT: f32 = 0.6;

/// A join down starts under the stand of the computer above it, which hangs this far below its screen.
const STAND_DROP: f32 = STEM;
/// The ring in the middle of a join, and the dot in a live one.
const RING_RADIUS: f32 = 7.5;
const DOT_RADIUS: f32 = 2.5;
/// The dashes of a join that is down, and of its ring: drawn and skipped alike.
const JOIN_DASH: [f32; 2] = [3., 3.];
const RING_DASH: [f32; 2] = [2., 2.];

/// The latency's size and the line it stands on. Its box is 14 high, with the text's baseline 11 down from its top.
const LATENCY_SIZE: f32 = 11.;
const LATENCY_LINE: f32 = 14.;
const LATENCY_BASELINE: f32 = 11.;
/// A latency over a join across floats this far above the ring's middle, measured at its baseline.
const LATENCY_LIFT: f32 = 14.;
/// A latency beside a join down stands this far right of the ring's middle, with its baseline this far below it.
const LATENCY_BESIDE: f32 = 14.;
const LATENCY_BELOW: f32 = 4.;

/// Which way a join runs from its first computer: to the one on its right, or to the one below.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    not(debug_assertions),
    expect(
        dead_code,
        reason = "nothing is joined before slice 3, so only the Library draws a join"
    )
)]
pub(crate) enum Toward {
    Right,
    Down,
}

/// What a join says: both ends are on, with the round trip when it was measured; or one end is off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    not(debug_assertions),
    expect(
        dead_code,
        reason = "nothing is joined before slice 3, so only the Library draws a join"
    )
)]
pub(crate) enum JoinLook {
    Live { latency_ms: Option<u32> },
    Down,
}

/// Two computers next to each other on the board, drawn as the line between their screens.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct JoinState {
    pub(crate) from: Cell,
    pub(crate) toward: Toward,
    pub(crate) look: JoinLook,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct BoardState {
    pub(crate) cards: Vec<BoardCardState>,
    pub(crate) joins: Vec<JoinState>,
}

/// The desk's board: five cells across and three down, with a computer in each cell it holds, and a join between
/// those that are next to each other. It is drawn only: moving computers comes with the layout.
#[derive(IntoElement)]
pub(crate) struct BoardView {
    state: BoardState,
}

impl BoardView {
    pub(crate) fn new(state: BoardState) -> Self {
        Self { state }
    }
}

impl RenderOnce for BoardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .debug_selector(|| "board".into())
            .relative()
            .grid()
            .grid_cols(u16::from(DESK_COLUMNS))
            .grid_rows(u16::from(DESK_ROWS))
            .w_full()
            .aspect_ratio(ASPECT)
            .border_1()
            .border_color(theme.hair)
            .bg(theme.panel2)
            .child(cells(theme, self.state.joins.clone()))
            .children(
                self.state
                    .joins
                    .iter()
                    .filter_map(|join| latency(join, theme)),
            )
            .children(self.state.cards.into_iter().map(|card| {
                let (column, row) = (card.cell.column(), card.cell.row());
                div()
                    .relative()
                    .col_start(i16::from(column) + 1)
                    .row_start(i16::from(row) + 1)
                    .mx(relative(MARGIN_SIDE))
                    .mt(relative(MARGIN_TOP))
                    .mb(relative(MARGIN_BOTTOM))
                    .child(BoardCardView::new(card))
            }))
    }
}

/// The cells as dashed lines, and a cross where four of them meet, at the edge too; over them, the joins. Fills the
/// board inside its border.
fn cells(theme: Theme, joins: Vec<JoinState>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            let (left, top) = (bounds.origin.x, bounds.origin.y);
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let (cell_width, cell_height) = (
                width / f32::from(DESK_COLUMNS),
                height / f32::from(DESK_ROWS),
            );
            let at = |x: f32, y: f32| point(left + px(x), top + px(y));
            let dashes = DASH.map(px);
            for column in 1..DESK_COLUMNS {
                let x = f32::from(column) * cell_width;
                stroke(
                    window,
                    &[at(x, 0.), at(x, height)],
                    PathBuilder::stroke(px(1.)).dash_array(&dashes),
                    theme.hair.opacity(0.7),
                );
            }
            for row in 1..DESK_ROWS {
                let y = f32::from(row) * cell_height;
                stroke(
                    window,
                    &[at(0., y), at(width, y)],
                    PathBuilder::stroke(px(1.)).dash_array(&dashes),
                    theme.hair.opacity(0.7),
                );
            }
            // A cross on the edge is cut in half, or in four at a corner, by the board's inside.
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for column in 0..=DESK_COLUMNS {
                    for row in 0..=DESK_ROWS {
                        let x = f32::from(column) * cell_width;
                        let y = f32::from(row) * cell_height;
                        stroke(
                            window,
                            &[at(x - CROSS_ARM, y), at(x + CROSS_ARM, y)],
                            PathBuilder::stroke(px(1.)),
                            theme.hair,
                        );
                        stroke(
                            window,
                            &[at(x, y - CROSS_ARM), at(x, y + CROSS_ARM)],
                            PathBuilder::stroke(px(1.)),
                            theme.hair,
                        );
                    }
                }
            });
            let cell = size(cell_width, cell_height);
            for join in &joins {
                paint_join(window, theme, join, cell, bounds.origin);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The line between two screens, the ring in its middle and, when both ends are on, the dot in the ring. A join that
/// is down is dotted in the hairline colour.
fn paint_join(
    window: &mut Window,
    theme: Theme,
    join: &JoinState,
    cell: Size<f32>,
    origin: Point<Pixels>,
) {
    let [start, end] = join_ends(join.from, join.toward, cell);
    let to_window = |at: Point<f32>| point(origin.x + px(at.x), origin.y + px(at.y));
    let middle = to_window(middle_of([start, end]));
    let (color, line, ring) = match join.look {
        JoinLook::Live { .. } => (
            theme.accent,
            PathBuilder::stroke(px(1.)),
            PathBuilder::stroke(px(1.)),
        ),
        JoinLook::Down => (
            theme.hair,
            PathBuilder::stroke(px(1.)).dash_array(&JOIN_DASH.map(px)),
            PathBuilder::stroke(px(1.)).dash_array(&RING_DASH.map(px)),
        ),
    };
    stroke(window, &[to_window(start), to_window(end)], line, color);
    if let Some(path) = circle(middle, RING_RADIUS, PathBuilder::fill()) {
        window.paint_path(path, theme.panel2);
    }
    if let Some(path) = circle(middle, RING_RADIUS, ring) {
        window.paint_path(path, color);
    }
    if matches!(join.look, JoinLook::Live { .. })
        && let Some(path) = circle(middle, DOT_RADIUS, PathBuilder::fill())
    {
        window.paint_path(path, color);
    }
}

/// The round trip of a live join, in small mono type: over a join across, centred on its ring; right of a join down.
/// Only the draft's text stands in an element, since the board's size is only known when it is drawn: it is placed by
/// shares of the board.
fn latency(join: &JoinState, theme: Theme) -> Option<impl IntoElement + use<>> {
    let JoinLook::Live {
        latency_ms: Some(ms),
    } = join.look
    else {
        return None;
    };
    let Middle { share, offset } = join_middle(join.from, join.toward);
    let (name, text_top) = match join.toward {
        Toward::Right => ("right", LATENCY_LIFT + LATENCY_BASELINE),
        Toward::Down => ("down", LATENCY_BASELINE - LATENCY_BELOW),
    };
    let key = format!(
        "board-latency-{}{}-{name}",
        char::from(b'A' + join.from.column()),
        join.from.row() + 1,
    );
    let text = div()
        .debug_selector(move || key)
        .whitespace_nowrap()
        .font_family(MONO)
        .text_size(px(LATENCY_SIZE))
        .line_height(px(LATENCY_LINE))
        .text_color(theme.muted)
        .child(format!("{ms} ms"));
    let top = relative(share.y);
    Some(match join.toward {
        // A box as wide as the board, shifted so its middle is the ring's, centres the text on it.
        Toward::Right => div()
            .absolute()
            .left(relative(share.x - 0.5))
            .ml(px(offset.x))
            .top(top)
            .mt(px(offset.y - text_top))
            .w_full()
            .flex()
            .justify_center()
            .child(text),
        Toward::Down => div()
            .absolute()
            .left(relative(share.x))
            .ml(px(offset.x + LATENCY_BESIDE))
            .top(top)
            .mt(px(offset.y - text_top))
            .child(text),
    })
}

/// One line from the first point to the second.
fn stroke(
    window: &mut Window,
    ends: &[Point<Pixels>; 2],
    mut line: PathBuilder,
    color: gpui::Hsla,
) {
    line.move_to(ends[0]);
    line.line_to(ends[1]);
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}

/// Where a join runs between the screens of its two computers, from the first to the second, in a board whose cells
/// are `cell` big. Across, it runs from the first screen's right edge to the second's left, in the middle of their
/// height; down, from under the first one's stand to the second screen's top, in the middle of their width.
fn join_ends(from: Cell, toward: Toward, cell: Size<f32>) -> [Point<f32>; 2] {
    let screen = |column: u8, row: u8| {
        let left = (f32::from(column) + MARGIN_SIDE) * cell.width;
        let top = (f32::from(row) + SCREEN_TOP) * cell.height;
        (
            left,
            top,
            SCREEN_WIDTH * cell.width,
            SCREEN_HEIGHT * cell.height,
        )
    };
    let (column, row) = (from.column(), from.row());
    let (left, top, width, height) = screen(column, row);
    match toward {
        Toward::Right => {
            let (next_left, ..) = screen(column + 1, row);
            let y = top + height / 2.;
            [point(left + width, y), point(next_left, y)]
        }
        Toward::Down => {
            let (_, next_top, ..) = screen(column, row + 1);
            let x = left + width / 2.;
            [point(x, top + height + STAND_DROP), point(x, next_top)]
        }
    }
}

fn middle_of([start, end]: [Point<f32>; 2]) -> Point<f32> {
    point(f32::midpoint(start.x, end.x), f32::midpoint(start.y, end.y))
}

/// The middle of a join, as a share of the board's size plus some pixels: the join's ends move with the board, except
/// the stand's drop.
struct Middle {
    share: Point<f32>,
    offset: Point<f32>,
}

/// A join's ends grow in step with the cell, so their middle at a cell of no size is the pixels, and the step from there
/// to a cell of one pixel is the share of a cell, which a fifth or a third of the board makes the board's share.
fn join_middle(from: Cell, toward: Toward) -> Middle {
    let at = |cell: Size<f32>| middle_of(join_ends(from, toward, cell));
    let offset = at(size(0., 0.));
    let one = at(size(1., 1.));
    Middle {
        share: point(
            (one.x - offset.x) / f32::from(DESK_COLUMNS),
            (one.y - offset.y) / f32::from(DESK_ROWS),
        ),
        offset,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::pages::desk::ui::board_card_view::CardLook;

    const CELL_WIDTH: f32 = 182.4;
    const CELL_HEIGHT: f32 = 409. / 3.;

    fn cell(column: u8, row: u8) -> Cell {
        Cell::new(column, row).expect("on the board")
    }

    fn near(actual: Point<f32>, x: f32, y: f32) {
        assert!(
            (actual.x - x).abs() <= 0.01 && (actual.y - y).abs() <= 0.01,
            "{actual:?} is not ({x}, {y})"
        );
    }

    #[test]
    fn a_join_across_runs_between_the_screens_edges() {
        let [start, end] = join_ends(cell(2, 1), Toward::Right, size(CELL_WIDTH, CELL_HEIGHT));

        near(start, 527.14, 196.32);
        near(end, 567.26, 196.32);
    }

    #[test]
    fn a_join_down_starts_under_the_stand() {
        let [start, end] = join_ends(cell(2, 1), Toward::Down, size(CELL_WIDTH, CELL_HEIGHT));

        near(
            start,
            2.5 * CELL_WIDTH,
            CELL_HEIGHT + 0.74 * CELL_HEIGHT + 9.,
        );
        near(end, 2.5 * CELL_WIDTH, 2. * CELL_HEIGHT + 0.14 * CELL_HEIGHT);
    }

    /// A board 914 wide, as the draft's is at its 1600-pixel page, with one join on it.
    struct Probe {
        joins: Vec<JoinState>,
    }

    impl Render for Probe {
        fn render(
            &mut self,
            _window: &mut gpui::Window,
            _cx: &mut Context<Self>,
        ) -> impl IntoElement {
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(px(914.))
                .child(BoardView::new(BoardState {
                    cards: vec![BoardCardState {
                        id: burrow_domain::ComputerId::from_claim("studio")
                            .expect("a test id is valid"),
                        name: "studio-mac".into(),
                        os: burrow_domain::Os::Mac,
                        cell: cell(2, 1),
                        look: CardLook::ThisComputer,
                        in_control: false,
                        selected: false,
                    }],
                    joins: self.joins.clone(),
                }))
        }
    }

    fn drawn(cx: &mut TestAppContext, joins: Vec<JoinState>) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| Probe { joins });
        window.run_until_parked();
        window.clone()
    }

    fn join(toward: Toward, look: JoinLook) -> JoinState {
        JoinState {
            from: cell(2, 1),
            toward,
            look,
        }
    }

    #[gpui::test]
    fn the_latency_floats_above_a_join_across(cx: &mut TestAppContext) {
        let live = JoinLook::Live {
            latency_ms: Some(2),
        };
        let mut window = drawn(cx, vec![join(Toward::Right, live)]);

        let board = window.debug_bounds("board").expect("the board is drawn");
        let latency = window
            .debug_bounds("board-latency-C2-right")
            .expect("the latency is drawn");

        let middle = f32::from(latency.center().x - board.left());
        assert!(
            (middle - (1. + 547.2)).abs() <= 1.,
            "{latency:?} in {board:?}"
        );
        let top = f32::from(latency.top() - board.top());
        assert!((top - (1. + 171.3)).abs() <= 1., "{latency:?} in {board:?}");

        for look in [JoinLook::Live { latency_ms: None }, JoinLook::Down] {
            let mut window = drawn(cx, vec![join(Toward::Right, look)]);
            assert!(window.debug_bounds("board-latency-C2-right").is_none());
        }
    }

    #[gpui::test]
    fn the_latency_stands_right_of_a_join_down(cx: &mut TestAppContext) {
        let live = JoinLook::Live {
            latency_ms: Some(3),
        };
        let mut window = drawn(cx, vec![join(Toward::Down, live)]);

        let board = window.debug_bounds("board").expect("the board is drawn");
        let latency = window
            .debug_bounds("board-latency-C2-down")
            .expect("the latency is drawn");

        let inner = f32::from(board.size.width) - 2.;
        let inner_height = f32::from(board.size.height) - 2.;
        let [start, end] = join_ends(
            cell(2, 1),
            Toward::Down,
            size(inner / 5., inner_height / 3.),
        );
        let middle_y = f32::midpoint(start.y, end.y);
        let left = f32::from(latency.left() - board.left());
        assert!(
            (left - (1. + 2.5 * inner / 5. + 14.)).abs() <= 1.,
            "{latency:?} in {board:?}"
        );
        let top = f32::from(latency.top() - board.top());
        assert!(
            (top - (1. + middle_y + 4. - 11.)).abs() <= 1.,
            "{latency:?} in {board:?}"
        );
    }
}
