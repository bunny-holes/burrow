use burrow_domain::{DESK_COLUMNS, DESK_ROWS};
use gpui::{
    App, ContentMask, InteractiveElement, IntoElement, ParentElement, PathBuilder, Pixels, Point,
    RenderOnce, Styled, Window, canvas, div, point, px, relative,
};

use super::board_card_view::{BoardCardState, BoardCardView};
use crate::shared::theme::Theme;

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

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct BoardState {
    pub(crate) cards: Vec<BoardCardState>,
}

/// The desk's board: five cells across and three down, with a computer in each cell it holds. It is drawn only:
/// the joins between computers, and moving them, come with the layout.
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
            .child(cells(theme))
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

/// The cells as dashed lines, and a cross where four of them meet, at the edge too. Fills the board inside its border.
fn cells(theme: Theme) -> impl IntoElement {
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
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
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
