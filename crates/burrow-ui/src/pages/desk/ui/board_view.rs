use std::rc::Rc;

use crate::shared::callback::Callback;
use burrow_domain::{Cell, ComputerId, DESK_COLUMNS, DESK_ROWS, Edge, Toward};
use saseon::IconName;
use saseon::a11y::disabled;
use saseon::draw::{Cut, circle, focus_ring, focus_visible, hatch_lines, polygon};
use saseon::theme::{DISPLAY, MONO, Theme};
use saseon::{
    AnyElement, App, Bounds, ClickEvent, ContentMask, CursorStyle, Div, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseExitEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement, Styled, Window, canvas, div, point, prelude::FluentBuilder, px,
    relative, size, svg,
};

use super::board_card_view::{BoardCardState, BoardCardView, STEM};
use super::card_face::{MARGIN_BOTTOM, MARGIN_SIDE, MARGIN_TOP, PLATE_CUT};
use crate::shared::theme::accent_on_panel2;

/// The board is 80 to 36 across, so a cell is four to three.
const ASPECT: f32 = 80. / 36.;
/// The dashes of a cell's edge: 3px drawn, 5px skipped.
const DASH: [f32; 2] = [3., 5.];
/// How far a cross reaches from where the cells meet.
const CROSS_ARM: f32 = 4.;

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
/// A join that is down is drawn in the muted colour at the share saseon keeps for a ring that is off, so it stands 3:1
/// on `panel2` and stays fainter than a live one.
const DOWN_JOIN_OPACITY: f32 = 0.75;

/// The hatch of a filled cell while a computer is being placed: lines 1px thick, in the muted colour at 80%, which
/// stands 3:1 on `panel2` in both looks.
const TAKEN_HATCH: f32 = 1.;
const TAKEN_HATCH_OPACITY: f32 = 0.8;
/// The cross over a filled cell under the pointer: two lines 2.5px thick, corner to corner.
const TAKEN_CROSS: f32 = 2.5;
/// The icon in a free cell.
const FREE_ICON: f32 = 22.;
/// The width of a free cell's border, `border_1`.
const BORDER: f32 = 1.;
/// How much of a free cell's box the pointer's being on it fills with the accent.
const FREE_HOVER_OPACITY: f32 = 0.15;

/// The latency's size and the line it stands on. Its box is 14 high, with the text's baseline 11 down from its top.
const LATENCY_SIZE: f32 = 11.;
const LATENCY_LINE: f32 = 14.;
const LATENCY_BASELINE: f32 = 11.;
/// A latency over a join across floats this far above the ring's middle, measured at its baseline.
const LATENCY_LIFT: f32 = 14.;
/// A latency beside a join down stands this far right of the ring's middle, with its baseline this far below it.
const LATENCY_BESIDE: f32 = 14.;
const LATENCY_BELOW: f32 = 4.;

/// What a join says: both ends are on, with the round trip when it was measured; or one end is off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// A computer being placed: the board shows where it can go.
pub(crate) enum BoardPicking {
    Choosing {
        name: SharedString,
        on_put: Callback<Cell>,
    },
    FromShelf {
        name: SharedString,
        over: Option<Cell>,
    },
}

pub(super) enum BoardInput {
    Pressed(ComputerId),
    Moved(Option<Cell>),
    Released(Option<Cell>),
    Cancelled,
    Nudged(ComputerId, Edge),
}

pub(super) type OnBoardInput = Rc<dyn Fn(&BoardInput, &mut Window, &mut App)>;

/// The desk's board: five cells across and three down, with a computer in each cell it holds, and a join between
/// those that are next to each other. While a computer is being placed (`picking`), every cell answers: a free one
/// takes it and a filled one refuses.
#[derive(IntoElement)]
pub(crate) struct BoardView {
    state: BoardState,
    picking: Option<BoardPicking>,
    dragging: Option<(ComputerId, Cell)>,
    on_input: Option<OnBoardInput>,
}

impl BoardView {
    pub(crate) fn new(state: BoardState) -> Self {
        Self {
            state,
            picking: None,
            dragging: None,
            on_input: None,
        }
    }

    /// Shows where the computer being placed can go.
    pub(crate) fn picking(mut self, picking: BoardPicking) -> Self {
        self.picking = Some(picking);
        self
    }

    pub(crate) fn dragging(mut self, computer: ComputerId, cell: Cell) -> Self {
        self.dragging = Some((computer, cell));
        self
    }

    pub(super) fn on_input(mut self, action: OnBoardInput) -> Self {
        self.on_input = Some(action);
        self
    }
}

impl RenderOnce for BoardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let mut cards = self.state.cards;
        let targets = self
            .picking
            .map(|picking| answering_cells(picking, &cards, &theme));
        // Later grid children paint on top, including when two cards share a cell during a drag.
        if let Some((computer, _)) = &self.dragging {
            cards.sort_by_key(|card| card.id == *computer);
        }
        div()
            .debug_selector(|| "board".into())
            .relative()
            .grid()
            .grid_cols(u16::from(DESK_COLUMNS))
            .grid_rows(u16::from(DESK_ROWS))
            .w_full()
            .aspect_ratio(ASPECT)
            .border_1()
            .border_color(theme.hair())
            .bg(theme.panel2())
            .child(cells(&theme, self.state.joins.clone()))
            .children(
                self.on_input
                    .clone()
                    .map(|action| track_pointer(action, self.dragging.is_some())),
            )
            .children(
                self.state
                    .joins
                    .iter()
                    .filter_map(|join| latency(join, &theme)),
            )
            .children(cards.into_iter().map(|card| {
                let at = self
                    .dragging
                    .as_ref()
                    .filter(|(id, _)| *id == card.id)
                    .map(|(_, cell)| *cell);
                in_cell(at.unwrap_or(card.cell)).child(BoardCardView::new(
                    card,
                    at.is_some(),
                    self.on_input.clone(),
                ))
            }))
            // Over the cards, so a filled cell's hatch lies on its computer.
            .children(targets.into_iter().flatten())
    }
}

/// The board's full box decides the cell, even when the pointer is between the plates.
fn cell_at(bounds: Bounds<Pixels>, position: Point<Pixels>) -> Option<Cell> {
    if !bounds.contains(&position) {
        return None;
    }
    let offset = position - bounds.origin;
    Cell::new(
        (offset.x / bounds.size.width * f32::from(DESK_COLUMNS)) as u8,
        (offset.y / bounds.size.height * f32::from(DESK_ROWS)) as u8,
    )
}

/// The listeners live on the window for this frame so a release outside the board still ends the gesture.
fn track_pointer(on_input: OnBoardInput, dragging_card: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |inner, (), window, _| {
            if dragging_card {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            }
            let board = inner.dilate(px(BORDER));
            let clip = window.content_mask().bounds;
            let at = move |position| {
                if clip.contains(&position) {
                    cell_at(board, position)
                } else {
                    None
                }
            };
            let moving = Rc::clone(&on_input);
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase.capture() {
                    let input = if event.pressed_button == Some(MouseButton::Left) {
                        BoardInput::Moved(at(event.position))
                    } else {
                        BoardInput::Cancelled
                    };
                    moving(&input, window, cx);
                }
            });
            let releasing = Rc::clone(&on_input);
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.capture() && event.button == MouseButton::Left {
                    releasing(&BoardInput::Released(at(event.position)), window, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase.capture() {
                    on_input(&BoardInput::Cancelled, window, cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A box in the board's grid where a card stands in its cell: the same margins and place for a card and for what
/// answers over it.
fn in_cell(cell: Cell) -> Div {
    div()
        .relative()
        .col_start(i16::from(cell.column()) + 1)
        .row_start(i16::from(cell.row()) + 1)
        .mx(relative(MARGIN_SIDE))
        .mt(relative(MARGIN_TOP))
        .mb(relative(MARGIN_BOTTOM))
}

/// What a cell is called: its column's letter and its row's number, as in the draft's `C2`.
fn cell_name(cell: Cell) -> String {
    format!("{}{}", char::from(b'A' + cell.column()), cell.row() + 1)
}

/// Every cell of the board, row by row.
fn every_cell() -> impl Iterator<Item = Cell> {
    (0..DESK_ROWS)
        .flat_map(|row| (0..DESK_COLUMNS).filter_map(move |column| Cell::new(column, row)))
}

/// One element over each cell: a free cell takes the computer being placed, a filled one is hatched and refuses it.
fn answering_cells(
    picking: BoardPicking,
    cards: &[BoardCardState],
    theme: &Theme,
) -> Vec<AnyElement> {
    let (name, over, on_put) = match picking {
        BoardPicking::Choosing { name, on_put } => (name, None, Some(Rc::new(on_put))),
        BoardPicking::FromShelf { name, over } => (name, over, None),
    };
    every_cell()
        .map(|cell| match cards.iter().find(|card| card.cell == cell) {
            Some(card) => {
                taken_cell(cell, &card.name, over == Some(cell), theme).into_any_element()
            }
            None => FreeCell {
                cell,
                computer: name.clone(),
                on_put: on_put.clone(),
                over: over == Some(cell),
                theme: *theme,
            }
            .into_any_element(),
        })
        .collect()
}

/// A cell nothing stands in: a dashed accent box with a crosshair, which takes the computer when it is pressed. It is a
/// stop of the Tab key, and Enter and Space press it, with a ring while the keyboard has the focus.
#[derive(IntoElement)]
struct FreeCell {
    cell: Cell,
    /// The name of the computer being placed.
    computer: SharedString,
    on_put: Option<Rc<Callback<Cell>>>,
    over: bool,
    theme: Theme,
}

impl RenderOnce for FreeCell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            cell,
            computer,
            on_put,
            over,
            theme,
        } = self;
        let key = SharedString::from(format!("board-put-{}", cell_name(cell)));
        // Not the element's id, which it would share a scope with.
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("board-put-focus-{}", cell_name(cell))),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone();
        let ring = focus_visible(&focus, window);
        in_cell(cell)
            .id(key.clone())
            .debug_selector(move || key.to_string())
            .role(Role::Button)
            .aria_label(format!("Put {computer} here"))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(accent_on_panel2(&theme))
            .cursor_pointer()
            .when(!over, |free| {
                free.border_dashed()
                    .hover(move |style| style.bg(theme.accent().opacity(FREE_HOVER_OPACITY)))
            })
            .when(over, |free| free.bg(theme.accent().opacity(0.2)))
            .when_some(on_put, |free, on_put| {
                free.track_focus(&focus.tab_stop(true))
                    .on_click(move |_: &ClickEvent, window, cx| on_put(&cell, window, cx))
            })
            .when(ring, |free| {
                // The ring stands off the border box, and an absolute child is placed from inside the border.
                free.child(
                    div()
                        .absolute()
                        .top(px(-BORDER))
                        .left(px(-BORDER))
                        .right(px(-BORDER))
                        .bottom(px(-BORDER))
                        .child(focus_ring(Cut::default(), theme.ring())),
                )
            })
            .when(over, |free| {
                free.child(
                    div()
                        .debug_selector(|| "board-over".into())
                        .font_family(DISPLAY)
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink())
                        .child(computer),
                )
            })
            .when(!over, |free| {
                free.child(
                    svg()
                        .path(IconName::Crosshair.path())
                        .size(px(FREE_ICON))
                        .text_color(accent_on_panel2(&theme)),
                )
            })
    }
}

/// A cell a computer stands in: hatched, and under the pointer a veil with a cross over it. It takes nothing, as the
/// draft's `aria-disabled` button, and is no stop of the Tab key.
fn taken_cell(cell: Cell, who: &str, dragged_over: bool, theme: &Theme) -> impl IntoElement {
    let key = SharedString::from(format!("board-taken-{}", cell_name(cell)));
    let over = |element: Div| element.absolute().top_0().left_0().size_full();
    disabled(
        in_cell(cell)
            .id(key.clone())
            .debug_selector({
                let key = key.clone();
                move || key.to_string()
            })
            .role(Role::Button)
            .aria_label(format!("{} is taken by {who}", cell_name(cell)))
            .group(key.clone())
            .occlude()
            .cursor_not_allowed()
            .child(
                over(div())
                    .when(dragged_over, Styled::invisible)
                    .group_hover(key.clone(), Styled::invisible)
                    .child(hatch_lines(
                        Cut::default(),
                        theme.muted().opacity(TAKEN_HATCH_OPACITY),
                        TAKEN_HATCH,
                    )),
            )
            .child(
                over(div())
                    .when(!dragged_over, Styled::invisible)
                    .group_hover(key, Styled::visible)
                    .child(veil()),
            ),
    )
}

/// The veil over a filled cell: its screen goes dark, its top right corner cut, and one cross runs corner to corner.
/// The line toward the top right ends on the cut, as the draft's clip does.
fn veil() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let screen = [
                at(0., 0.),
                at(width - PLATE_CUT, 0.),
                at(width, PLATE_CUT),
                at(width, height),
                at(0., height),
            ];
            if let Some(path) = polygon(&screen, PathBuilder::fill()) {
                window.paint_path(path, Theme::VEIL);
            }
            // The line up from the bottom left meets the cut, where x - y is the width less the cut, a share of the way.
            let share = (width - PLATE_CUT + height) / (width + height);
            stroke(
                window,
                &[at(0., 0.), at(width, height)],
                PathBuilder::stroke(px(TAKEN_CROSS)),
                Theme::ON_VEIL,
            );
            stroke(
                window,
                &[at(0., height), at(share * width, height - share * height)],
                PathBuilder::stroke(px(TAKEN_CROSS)),
                Theme::ON_VEIL,
            );
        },
    )
    .size_full()
}

/// The cells as dashed lines, and a cross where four of them meet, at the edge too; over them, the joins. Fills the
/// board inside its border.
fn cells(theme: &Theme, joins: Vec<JoinState>) -> impl IntoElement {
    let theme = *theme;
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
                    theme.hair().opacity(0.7),
                );
            }
            for row in 1..DESK_ROWS {
                let y = f32::from(row) * cell_height;
                stroke(
                    window,
                    &[at(0., y), at(width, y)],
                    PathBuilder::stroke(px(1.)).dash_array(&dashes),
                    theme.hair().opacity(0.7),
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
                            theme.hair(),
                        );
                        stroke(
                            window,
                            &[at(x, y - CROSS_ARM), at(x, y + CROSS_ARM)],
                            PathBuilder::stroke(px(1.)),
                            theme.hair(),
                        );
                    }
                }
            });
            let cell = size(cell_width, cell_height);
            for join in &joins {
                paint_join(window, &theme, join, cell, bounds.origin);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The line between two screens, the ring in its middle and, when both ends are on, the dot in the ring. A join that
/// is down is dotted in the faded muted colour.
fn paint_join(
    window: &mut Window,
    theme: &Theme,
    join: &JoinState,
    cell: Size<f32>,
    origin: Point<Pixels>,
) {
    let [start, end] = join_ends(join.from, join.toward, cell);
    let to_window = |at: Point<f32>| point(origin.x + px(at.x), origin.y + px(at.y));
    let middle = to_window(middle_of([start, end]));
    let (color, line, ring) = match join.look {
        JoinLook::Live { .. } => (
            accent_on_panel2(theme),
            PathBuilder::stroke(px(1.)),
            PathBuilder::stroke(px(1.)),
        ),
        JoinLook::Down => (
            theme.muted().opacity(DOWN_JOIN_OPACITY),
            PathBuilder::stroke(px(1.)).dash_array(&JOIN_DASH.map(px)),
            PathBuilder::stroke(px(1.)).dash_array(&RING_DASH.map(px)),
        ),
    };
    stroke(window, &[to_window(start), to_window(end)], line, color);
    if let Some(path) = circle(middle, RING_RADIUS, PathBuilder::fill()) {
        window.paint_path(path, theme.panel2());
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
fn latency(join: &JoinState, theme: &Theme) -> Option<impl IntoElement + use<>> {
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
    let key = format!("board-latency-{}-{name}", cell_name(join.from));
    let text = div()
        .debug_selector(move || key)
        .whitespace_nowrap()
        .font_family(MONO)
        .text_size(px(LATENCY_SIZE))
        .line_height(px(LATENCY_LINE))
        .text_color(theme.muted())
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
    color: saseon::Hsla,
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
    use saseon::{Context, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::pages::desk::ui::board_card_view::CardLook;
    use saseon::theme::{Scheme, ThemeMode};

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
    fn cells_are_named_by_column_letter_and_row_number() {
        assert_eq!(cell_name(cell(0, 0)), "A1");
        assert_eq!(cell_name(cell(2, 1)), "C2");
        assert_eq!(cell_name(cell(4, 2)), "E3");
    }

    #[test]
    fn every_cell_is_answered_row_by_row() {
        let names: Vec<String> = every_cell().map(cell_name).collect();

        assert_eq!(names.len(), 15);
        assert_eq!(names[..6], ["A1", "B1", "C1", "D1", "E1", "A2"]);
    }

    #[test]
    fn a_filled_cell_is_reported_disabled_and_says_who_stands_in_it() {
        use saseon::Element;

        let mut node = accesskit::Node::new(saseon::Role::Button);

        taken_cell(
            cell(2, 1),
            "studio-mac",
            false,
            &Theme::new(&Scheme::SASEON, ThemeMode::Light),
        )
        .into_element()
        .write_a11y_info(&mut node);

        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("C2 is taken by studio-mac"));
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
            _window: &mut saseon::Window,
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
                        arranged_on: None,
                        movable: false,
                        disagrees: None,
                    }],
                    joins: self.joins.clone(),
                }))
        }
    }

    fn drawn(cx: &mut TestAppContext, joins: Vec<JoinState>) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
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

    #[saseon::test]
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

    #[saseon::test]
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
