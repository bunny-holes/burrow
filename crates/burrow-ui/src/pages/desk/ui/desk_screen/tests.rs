use std::sync::mpsc::{self, Receiver};

use burrow_app::{ComputerStatus, Msg, OnDesk, State};
use burrow_domain::{Cell, DESK_COLUMNS, DESK_ROWS, Edge};
use burrow_testkit::build::{computer, fingerprint, id, ignored, placed, waiting};
use gpui::{
    Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point,
};
use saseon::theme::{Look, Scheme, Theme};

use super::DeskScreen;

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("the test cell is on the board")
}

fn desk(cx: &mut TestAppContext) -> (&mut VisualTestContext, Receiver<Msg>) {
    let mut snapshot = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
    snapshot.desk.push(OnDesk {
        computer: computer("pc", "desk-pc"),
        cell: cell(3, 1),
        status: ComputerStatus::Offline,
        round_trips: Vec::new(),
    });
    snapshot.shelf = vec![
        waiting("air", "air-13"),
        ignored("pi", "pi-zero"),
        placed("pc", "desk-pc"),
    ];
    let (sent, messages) = mpsc::channel();
    cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, Look::Light)));
    let (_, window) = cx.add_window_view(|window, cx| {
        let mut screen = DeskScreen::new(
            move |msg| sent.send(msg).expect("the test is listening"),
            window,
            cx,
        );
        screen.show(&snapshot, cx);
        screen
    });
    (window, messages)
}

fn bounds(window: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
    window.debug_bounds(key).expect(key)
}

fn center(window: &mut VisualTestContext, cell: Cell) -> Point<Pixels> {
    let board = bounds(window, "board");
    point(
        board.left()
            + board.size.width * ((f32::from(cell.column()) + 0.5) / f32::from(DESK_COLUMNS)),
        board.top() + board.size.height * ((f32::from(cell.row()) + 0.5) / f32::from(DESK_ROWS)),
    )
}

fn press_card(window: &mut VisualTestContext, key: &'static str) {
    let at = bounds(window, key).center();
    window.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
}

fn drag_to(window: &mut VisualTestContext, at: Point<Pixels>) {
    window.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
}

fn release(window: &mut VisualTestContext, at: Point<Pixels>) {
    window.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn dragging_a_board_card_to_an_empty_cell_moves_it(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let target = cell(0, 2);
    let at = center(window, target);

    press_card(window, "board-card-studio");
    drag_to(window, at);
    assert!(messages.try_iter().next().is_none());
    release(window, at);

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("studio"),
            cell: target
        }]
    );
}

#[gpui::test]
fn dragging_a_board_card_onto_another_swaps_them(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let occupied = bounds(window, "board-card-pc");

    press_card(window, "board-card-studio");
    drag_to(window, occupied.center());
    assert_eq!(bounds(window, "board-card-pc"), occupied);
    release(window, occupied.center());

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("studio"),
            cell: cell(3, 1)
        }]
    );
}

#[gpui::test]
fn a_card_follows_the_pointer_from_cell_to_cell_while_dragged(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let fixed = ["board", "shelf", "inspector", "board-card-pc"];
    let before = fixed.map(|key| bounds(window, key));
    let origin = bounds(window, "board-card-studio");
    press_card(window, "board-card-studio");

    for target in [cell(0, 0), cell(3, 1), cell(4, 2)] {
        let at = center(window, target);
        drag_to(window, at);
        let card = bounds(window, "board-card-studio");
        assert!(card.contains(&at), "the card is drawn in {target:?}");
        assert!((card.size.width - origin.size.width).abs() <= gpui::px(1.));
        assert_eq!(fixed.map(|key| bounds(window, key)), before);
        let nearer_edge = point(at.x + origin.size.width * 0.52, at.y);
        drag_to(window, nearer_edge);
        assert_eq!(
            bounds(window, "board-card-studio"),
            card,
            "the same cell keeps the same box"
        );
    }
    assert!(messages.try_iter().next().is_none());
}

#[gpui::test]
fn arrow_keys_nudge_the_focused_board_card(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let at = bounds(window, "board-card-pc").center();
    window.simulate_click(at, Modifiers::none());
    window.simulate_keystrokes("left right up down");

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom].map(|toward| Msg::Nudge {
            computer: id("pc"),
            toward
        })
    );
}

#[gpui::test]
fn dragging_a_found_computer_onto_the_board_puts_it_in_that_cell(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let fixed = ["board", "shelf", "shelf-card-air", "inspector"];
    let before = fixed.map(|key| bounds(window, key));
    let at = center(window, cell(0, 0));

    press_card(window, "shelf-card-air");
    assert!(window.debug_bounds("board-put-A1").is_some());
    drag_to(window, at);
    assert!(bounds(window, "board-put-A1").contains(&bounds(window, "board-over").center()));
    assert_eq!(fixed.map(|key| bounds(window, key)), before);
    release(window, at);

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Place {
            computer: id("air"),
            cell: cell(0, 0)
        }]
    );
    assert!(window.debug_bounds("board-put-A1").is_none());
}

#[gpui::test]
fn dropping_a_found_computer_on_a_filled_cell_sends_nothing(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let at = center(window, Cell::MIDDLE);

    press_card(window, "shelf-card-air");
    drag_to(window, at);
    assert!(window.debug_bounds("board-taken-C2").is_some());
    assert!(window.debug_bounds("board-over").is_none());
    release(window, at);

    assert!(messages.try_iter().next().is_none());
    assert!(window.debug_bounds("board-put-A1").is_none());
}

#[gpui::test]
fn dropping_a_found_computer_outside_the_board_sends_nothing(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let outside = bounds(window, "inspector").center();
    let inside = center(window, cell(1, 0));

    press_card(window, "shelf-card-air");
    drag_to(window, inside);
    drag_to(window, outside);
    assert!(window.debug_bounds("board-over").is_none());
    release(window, outside);

    assert!(window.debug_bounds("board-put-A1").is_none());
    assert!(messages.try_iter().next().is_none());
}

#[gpui::test]
fn a_board_card_dropped_outside_the_board_goes_to_its_last_cell(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let outside = bounds(window, "inspector").center();
    let inside = center(window, cell(1, 0));

    press_card(window, "board-card-studio");
    drag_to(window, inside);
    drag_to(window, outside);
    assert!(
        bounds(window, "board-card-studio").contains(&inside),
        "the card waits in its last cell"
    );
    release(window, outside);

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("studio"),
            cell: cell(1, 0)
        }]
    );
}

#[gpui::test]
fn a_click_or_a_lost_drag_leaves_the_layout_alone(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let origin = bounds(window, "board-card-studio");
    let at = center(window, cell(0, 1));

    window.simulate_click(origin.center(), Modifiers::none());
    press_card(window, "board-card-studio");
    drag_to(window, at);
    window.simulate_mouse_move(at, None, Modifiers::none());
    assert_eq!(bounds(window, "board-card-studio"), origin);
    release(window, at);
    assert!(messages.try_iter().next().is_none());
}

#[gpui::test]
fn only_a_new_shelf_card_starts_a_drag_with_the_left_button(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let at = center(window, cell(0, 0));
    for (key, button) in [
        ("shelf-card-air", MouseButton::Right),
        ("shelf-card-pi", MouseButton::Left),
        ("shelf-card-pc", MouseButton::Left),
    ] {
        let start = bounds(window, key).center();
        window.simulate_mouse_down(start, button, Modifiers::none());
        window.simulate_mouse_move(at, button, Modifiers::none());
        assert!(window.debug_bounds("board-put-A1").is_none());
        window.simulate_mouse_up(at, button, Modifiers::none());
    }
    assert!(messages.try_iter().next().is_none());
}
