use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

use burrow_app::port::transport::{KeyExchange, Peer};
use burrow_app::{
    ComputerStatus, Connection, InputStatus, Msg, OnDesk, RemoteDesktopThere, Sharing, State,
};
#[cfg(target_os = "macos")]
use burrow_domain::InputPermission;
use burrow_domain::{Arranger, Cell, DESK_COLUMNS, DESK_ROWS, Edge, Os, RemoteDesktopStatus};
use burrow_testkit::build::{
    computer, computer_with_fingerprint, fingerprint, id, ignored, pairing_code, placed, waiting,
};
use saseon::theme::{Scheme, Theme, ThemeMode};
use saseon::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point,
};

use super::super::toasts::ToastNews;
use super::{Asking, DeskScreen, Drag, MakeThisAPlace, OpenRemoteDesktop, Snapshot, SshAsk};

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("the test cell is on the board")
}

/// Studio in the middle, desk-pc placed here and offline, and thinkpad, which placed studio on its own desk and so
/// arranges the two.
fn desk(cx: &mut TestAppContext) -> (&mut VisualTestContext, Receiver<Msg>) {
    let (_, window, messages) = opened(cx);
    (window, messages)
}

/// The desk of [`desk`], with the screen itself.
fn opened(cx: &mut TestAppContext) -> (Entity<DeskScreen>, &mut VisualTestContext, Receiver<Msg>) {
    opened_with(cx, |_| {})
}

/// The same, with the snapshot it shows changed first.
fn opened_with(
    cx: &mut TestAppContext,
    change: impl FnOnce(&mut Snapshot),
) -> (Entity<DeskScreen>, &mut VisualTestContext, Receiver<Msg>) {
    let mut snapshot = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
    snapshot.whereabouts = burrow_testkit::build::at_home();
    snapshot.places = vec![burrow_testkit::build::home()];
    snapshot.desk.push(OnDesk {
        computer: computer("pc", "desk-pc"),
        cell: cell(3, 1),
        status: ComputerStatus::Offline,
        round_trips: Vec::new(),
        disagreement: None,
        arranger: Arranger::ThisComputer,
        ssh_host: None,
        namesake: None,
    });
    snapshot.desk.push(OnDesk {
        computer: computer("tp", "thinkpad"),
        cell: cell(1, 1),
        status: ComputerStatus::Connected,
        round_trips: Vec::new(),
        disagreement: None,
        arranger: Arranger::Other,
        ssh_host: None,
        namesake: None,
    });
    snapshot.shelf = vec![
        waiting("air", "air-13"),
        ignored("pi", "pi-zero"),
        placed("pc", "desk-pc"),
    ];
    change(&mut snapshot);
    let (sent, messages) = mpsc::channel();
    cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
    let (screen, window) = cx.add_window_view(|window, cx| {
        let mut screen = DeskScreen::new(
            move |msg| sent.send(msg).expect("the test is listening"),
            window,
            cx,
        );
        screen.show(&snapshot, cx);
        screen
    });
    (screen, window, messages)
}

fn press(window: &mut VisualTestContext, key: &'static str) {
    let at = bounds(window, key).center();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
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

#[saseon::test]
fn dragging_a_board_card_to_an_empty_cell_moves_it(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let target = cell(0, 2);
    let at = center(window, target);

    press_card(window, "board-card-pc");
    drag_to(window, at);
    assert!(messages.try_iter().next().is_none());
    release(window, at);

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("pc"),
            cell: target
        }]
    );
}

#[saseon::test]
fn dropping_a_board_card_on_another_asks_the_core_for_that_cell(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let occupied = bounds(window, "board-card-studio");

    press_card(window, "board-card-pc");
    drag_to(window, occupied.center());
    assert_eq!(bounds(window, "board-card-studio"), occupied);
    release(window, occupied.center());

    // Whether the two swap is the core's to say: this computer stays in the middle.
    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("pc"),
            cell: Cell::MIDDLE
        }]
    );
}

#[saseon::test]
fn a_card_follows_the_pointer_from_cell_to_cell_while_dragged(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let fixed = ["board", "shelf", "inspector", "board-card-studio"];
    let before = fixed.map(|key| bounds(window, key));
    let origin = bounds(window, "board-card-pc");
    press_card(window, "board-card-pc");

    for target in [cell(0, 0), cell(2, 1), cell(4, 2)] {
        let at = center(window, target);
        drag_to(window, at);
        let card = bounds(window, "board-card-pc");
        assert!(card.contains(&at), "the card is drawn in {target:?}");
        assert!((card.size.width - origin.size.width).abs() <= saseon::px(1.));
        assert_eq!(fixed.map(|key| bounds(window, key)), before);
        let nearer_edge = point(at.x + origin.size.width * 0.52, at.y);
        drag_to(window, nearer_edge);
        assert_eq!(
            bounds(window, "board-card-pc"),
            card,
            "the same cell keeps the same box"
        );
    }
    assert!(messages.try_iter().next().is_none());
}

#[saseon::test]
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

/// The cell a computer from the shelf is held over.
fn held_over(window: &mut VisualTestContext) -> Option<Cell> {
    window.update(|window, cx| {
        let screen = window
            .root::<DeskScreen>()
            .flatten()
            .expect("the window shows the desk");
        match &screen.read(cx).drag {
            Some(Drag::Shelf { over, .. }) => *over,
            _ => None,
        }
    })
}

#[saseon::test]
fn dragging_a_found_computer_onto_the_board_puts_it_in_that_cell(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let fixed = ["board", "shelf", "shelf-card-air", "inspector"];
    let before = fixed.map(|key| bounds(window, key));
    let at = center(window, cell(0, 0));

    press_card(window, "shelf-card-air");
    assert!(window.debug_bounds("board-put-A1").is_some());
    drag_to(window, at);
    assert_eq!(held_over(window), Some(cell(0, 0)));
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

#[saseon::test]
fn dropping_a_found_computer_on_a_filled_cell_sends_nothing(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let at = center(window, Cell::MIDDLE);

    press_card(window, "shelf-card-air");
    drag_to(window, at);
    assert!(window.debug_bounds("board-taken-C2").is_some());
    release(window, at);

    assert!(messages.try_iter().next().is_none());
    assert!(window.debug_bounds("board-put-A1").is_none());
}

#[saseon::test]
fn dropping_a_found_computer_outside_the_board_sends_nothing(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let outside = bounds(window, "inspector").center();
    let inside = center(window, cell(1, 0));

    press_card(window, "shelf-card-air");
    drag_to(window, inside);
    drag_to(window, outside);
    assert_eq!(held_over(window), None);
    release(window, outside);

    assert!(window.debug_bounds("board-put-A1").is_none());
    assert!(messages.try_iter().next().is_none());
}

#[saseon::test]
fn a_board_card_dropped_outside_the_board_goes_to_its_last_cell(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let outside = bounds(window, "inspector").center();
    let inside = center(window, cell(1, 0));

    press_card(window, "board-card-pc");
    drag_to(window, inside);
    drag_to(window, outside);
    assert!(
        bounds(window, "board-card-pc").contains(&inside),
        "the card waits in its last cell"
    );
    release(window, outside);

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::Move {
            computer: id("pc"),
            cell: cell(1, 0)
        }]
    );
}

#[saseon::test]
fn a_click_or_a_lost_drag_leaves_the_layout_alone(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let origin = bounds(window, "board-card-pc");
    let at = center(window, cell(0, 1));

    window.simulate_click(origin.center(), Modifiers::none());
    press_card(window, "board-card-pc");
    drag_to(window, at);
    window.simulate_mouse_move(at, None, Modifiers::none());
    assert_eq!(bounds(window, "board-card-pc"), origin);
    release(window, at);
    assert!(messages.try_iter().next().is_none());
}

#[saseon::test]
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

/// What the screen's toast says now, if anything.
fn toast_shown(window: &mut VisualTestContext) -> Option<ToastNews> {
    window.update(|window, cx| {
        let screen = window
            .root::<DeskScreen>()
            .flatten()
            .expect("the window shows the desk");
        screen.read(cx).toast_shown()
    })
}

#[saseon::test]
fn this_computer_stays_in_the_middle_without_a_word(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let origin = bounds(window, "board-card-studio");
    let at = center(window, cell(0, 2));

    press_card(window, "board-card-studio");
    drag_to(window, at);
    assert_eq!(bounds(window, "board-card-studio"), origin);
    release(window, at);
    window.simulate_click(origin.center(), Modifiers::none());
    window.simulate_keystrokes("left up");

    assert!(messages.try_iter().next().is_none());
    assert_eq!(toast_shown(window), None);
}

#[saseon::test]
fn a_card_arranged_on_the_other_computer_stays_and_says_where_it_moves(cx: &mut TestAppContext) {
    let (window, messages) = desk(cx);
    let origin = bounds(window, "board-card-tp");
    let at = center(window, cell(0, 2));

    press_card(window, "board-card-tp");
    drag_to(window, at);
    assert_eq!(bounds(window, "board-card-tp"), origin);
    release(window, at);
    window.simulate_click(origin.center(), Modifiers::none());
    window.simulate_keystrokes("left");

    assert!(messages.try_iter().next().is_none());
    assert_eq!(
        toast_shown(window),
        Some(ToastNews::Arranged {
            on: "thinkpad".into(),
        })
    );
}

/// Presses the card and lets it go where it was, as a click.
fn click_card(window: &mut VisualTestContext, key: &'static str) {
    let at = bounds(window, key).center();
    window.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    window.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
}

fn inspected(screen: &Entity<DeskScreen>, window: &mut VisualTestContext) -> String {
    screen.read_with(window, |screen, _| {
        screen
            .inspector
            .as_ref()
            .map_or_else(String::new, |inspector| inspector.name.to_string())
    })
}

fn asked(screen: &Entity<DeskScreen>, window: &mut VisualTestContext) -> Option<String> {
    screen.read_with(window, |screen, _| {
        screen.asking.as_ref().map(|ask| ask.title().to_string())
    })
}

/// Whether the question standing is asked in saseon's danger look; none while nothing is asked.
fn asked_in_danger(screen: &Entity<DeskScreen>, window: &mut VisualTestContext) -> Option<bool> {
    screen.read_with(window, |screen, _| {
        screen.question().map(|question| question.destroys)
    })
}

#[saseon::test]
fn a_card_pressed_is_the_one_the_inspector_describes(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    assert_eq!(inspected(&screen, window), "studio-mac");

    click_card(window, "board-card-pc");
    assert_eq!(inspected(&screen, window), "desk-pc");
    click_card(window, "board-card-tp");

    assert_eq!(inspected(&screen, window), "thinkpad");
    let selected = screen.read_with(window, |screen, _| {
        screen
            .board
            .cards
            .iter()
            .filter(|card| card.selected)
            .map(|card| card.name.to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(selected, ["thinkpad"]);
    assert!(
        messages.try_iter().next().is_none(),
        "choosing is the screen's own"
    );
}

/// Shows the desk again with sharing and this computer's permissions as given, as a new snapshot from the core would.
fn show_input(
    screen: &Entity<DeskScreen>,
    window: &mut VisualTestContext,
    sharing: Sharing,
    input: InputStatus,
) {
    screen.update(window, |desk, cx| {
        let mut snapshot = desk.snapshot.clone().expect("a desk is shown");
        snapshot.sharing = sharing;
        snapshot.input = input;
        desk.show(&snapshot, cx);
    });
    window.run_until_parked();
}

/// What the permissions on this computer read to assistive technology, line by line.
#[cfg(target_os = "macos")]
fn permission_lines(window: &mut VisualTestContext) -> Vec<String> {
    saseon::test::a11y_tree(window)
        .lines()
        .map(str::trim)
        .filter(|line| {
            [
                "Accessibility",
                "Input Monitoring",
                "This computer",
                "Permissions",
                "Restart",
            ]
            .iter()
            .any(|word| line.contains(word))
        })
        .map(str::to_owned)
        .collect()
}

/// Every state this computer's permissions can be shown in: sharing stopped, then each answer of the system.
const EVERY_INPUT: [(Sharing, InputStatus); 7] = [
    (Sharing::Stopped, InputStatus::Checking),
    (Sharing::On, InputStatus::Checking),
    (Sharing::On, InputStatus::Allowed),
    (Sharing::On, InputStatus::MissingAccessibility),
    (Sharing::On, InputStatus::MissingInputMonitoring),
    (Sharing::On, InputStatus::MissingBoth),
    (Sharing::On, InputStatus::Unavailable),
];

#[saseon::test]
fn the_airdrop_notice_follows_the_snapshot_and_only_asks_to_open_settings(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    let board = bounds(window, "board");
    for show in [false, true, false] {
        screen.update(window, |desk, cx| {
            let mut snapshot = desk.snapshot.clone().expect("a desk is shown");
            snapshot.sharing = Sharing::On;
            snapshot.airdrop_notice = show;
            desk.show(&snapshot, cx);
        });
        window.run_until_parked();
        assert_eq!(bounds(window, "board"), board);
        assert_eq!(window.debug_bounds("airdrop-notice").is_some(), show);
        if show {
            let button = bounds(window, "open-airdrop-settings");
            window.simulate_click(button.center(), Modifiers::none());
            assert_eq!(messages.try_recv(), Ok(Msg::OpenAirDropSettings));
        }
    }
}

#[cfg(target_os = "macos")]
#[saseon::test]
fn each_permission_button_asks_for_its_own_settings_pane_in_every_state(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    let before = bounds(window, "board");
    for (sharing, input) in EVERY_INPUT {
        show_input(&screen, window, sharing, input);
        assert_eq!(bounds(window, "board"), before, "{sharing:?} {input:?}");
        for (id, permission) in [
            ("open-accessibility", InputPermission::Accessibility),
            ("open-input-monitoring", InputPermission::InputMonitoring),
        ] {
            let button = bounds(window, id);
            window.simulate_click(button.center(), Modifiers::none());
            assert_eq!(
                messages.try_recv(),
                Ok(Msg::OpenInputSettings(permission)),
                "{sharing:?} {input:?}"
            );
        }
    }
}

/// macOS gives Accessibility to a Burrow that runs, and Input Monitoring only to one that starts after it was turned on.
#[cfg(target_os = "macos")]
#[saseon::test]
fn starting_again_is_offered_only_while_input_monitoring_is_off(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    for (sharing, input) in EVERY_INPUT {
        show_input(&screen, window, sharing, input);
        let offered = window.debug_bounds("start-again");
        let is_off = matches!(
            input,
            InputStatus::MissingInputMonitoring | InputStatus::MissingBoth
        );
        assert_eq!(offered.is_some(), is_off, "{sharing:?} {input:?}");
        if let Some(button) = offered {
            window.simulate_click(button.center(), Modifiers::none());
            assert_eq!(messages.try_recv(), Ok(Msg::StartAgain));
        }
    }
}

#[cfg(target_os = "macos")]
#[saseon::test]
fn the_permissions_follow_what_the_system_says_without_a_restart(cx: &mut TestAppContext) {
    let (screen, window, _) = opened(cx);
    assert_eq!(
        permission_lines(window),
        [
            r#"Group "Permissions on this computer""#,
            r#"Group "Accessibility: not checked while sharing is stopped""#,
            r"Label  value=Accessibility",
            r#"Button "Open Accessibility"  on_action=Click,Focus"#,
            r#"Group "Input Monitoring: not checked while sharing is stopped""#,
            r#"Label  value="Input Monitoring""#,
            r#"Button "Open Input Monitoring"  on_action=Click,Focus"#,
        ]
    );

    show_input(&screen, window, Sharing::On, InputStatus::MissingBoth);
    assert_eq!(
        permission_lines(window),
        [
            r#"Label  value="This computer can’t be controlled""#,
            r#"Label  value="In System Settings → Privacy & Security, turn on Burrow under Accessibility and Input Monitoring.""#,
            r#"Group "Permissions on this computer""#,
            r#"Group "Accessibility: off""#,
            r"Label  value=Accessibility",
            r#"Button "Open Accessibility"  on_action=Click,Focus"#,
            r#"Group "Input Monitoring: off""#,
            r#"Label  value="Input Monitoring""#,
            r#"Button "Open Input Monitoring"  on_action=Click,Focus"#,
            r#"Label  value="macOS counts Input Monitoring once Burrow starts again.""#,
            r#"Button "Restart Burrow"  on_action=Click,Focus"#,
        ]
    );

    // Back from System Settings: the core checks again and presents what it found.
    show_input(&screen, window, Sharing::On, InputStatus::Allowed);
    assert_eq!(
        permission_lines(window),
        [
            r#"Group "Permissions on this computer""#,
            r#"Group "Accessibility: on""#,
            r"Label  value=Accessibility",
            r#"Button "Open Accessibility"  on_action=Click,Focus"#,
            r#"Group "Input Monitoring: on""#,
            r#"Label  value="Input Monitoring""#,
            r#"Button "Open Input Monitoring"  on_action=Click,Focus"#,
        ]
    );
}

/// The other systems ask for no such permission, so there is nothing to show or open.
#[cfg(not(target_os = "macos"))]
#[saseon::test]
fn no_permissions_are_shown_where_the_system_asks_for_none(cx: &mut TestAppContext) {
    let (screen, window, _) = opened(cx);
    for (sharing, input) in EVERY_INPUT {
        show_input(&screen, window, sharing, input);
        assert_eq!(window.debug_bounds("permissions"), None);
        assert_eq!(window.debug_bounds("open-accessibility"), None);
    }
}

#[saseon::test]
fn remove_asks_first_and_yes_takes_the_computer_off(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    click_card(window, "board-card-pc");

    let remove = bounds(window, "inspector-remove");
    window.simulate_click(remove.center(), Modifiers::none());
    assert_eq!(asked(&screen, window).as_deref(), Some("Remove desk-pc?"));
    assert_eq!(asked_in_danger(&screen, window), Some(true));
    assert!(
        messages.try_iter().next().is_none(),
        "nothing comes off before the answer"
    );
    screen.update(window, |screen, cx| screen.answer(true, cx));

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::UndoPlace(id("pc"))]
    );
    assert_eq!(asked(&screen, window), None);
}

#[saseon::test]
fn remove_of_a_computer_arranged_on_the_other_ends_the_pairing(cx: &mut TestAppContext) {
    let (screen, window, _) = opened(cx);
    click_card(window, "board-card-tp");

    let remove = bounds(window, "inspector-remove");
    window.simulate_click(remove.center(), Modifiers::none());

    assert_eq!(
        asked(&screen, window).as_deref(),
        Some("End pairing with thinkpad?")
    );
    assert_eq!(asked_in_danger(&screen, window), Some(true));
}

#[test]
fn pairing_over_ssh_is_not_asked_in_the_danger_look() {
    let ask = |replace| {
        Asking::PairOverSsh(SshAsk {
            computer: id("pc"),
            title: "Pair with desk-pc over SSH?".into(),
            detail: "Burrow runs ssh with your SSH config and keys.".into(),
            yes: "Pair".into(),
            replace,
        })
    };

    assert!(!ask(false).destroys());
    assert!(!ask(true).destroys());
}

#[saseon::test]
fn cancel_takes_nothing_off(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    click_card(window, "board-card-pc");
    let remove = bounds(window, "inspector-remove");
    window.simulate_click(remove.center(), Modifiers::none());

    screen.update(window, |screen, cx| screen.answer(false, cx));

    assert_eq!(asked(&screen, window), None);
    assert!(messages.try_iter().next().is_none());
}

#[saseon::test]
fn this_computer_cannot_be_removed(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);

    let remove = bounds(window, "inspector-remove");
    window.simulate_click(remove.center(), Modifiers::none());

    assert_eq!(asked(&screen, window), None);
    assert!(messages.try_iter().next().is_none());
}

/// Shows the desk with able-tei, a connected Windows computer that said `there` of Remote Desktop, in A1.
fn show_windows(
    screen: &Entity<DeskScreen>,
    window: &mut VisualTestContext,
    there: RemoteDesktopThere,
) {
    screen.update(window, |desk, cx| {
        let mut snapshot = desk.snapshot.clone().expect("a desk is shown");
        let mut computer = computer_with_fingerprint(7, "able-tei");
        computer.os = Os::Windows;
        snapshot.desk.retain(|on_desk| on_desk.computer != computer);
        snapshot.desk.push(OnDesk {
            computer,
            cell: cell(0, 0),
            status: ComputerStatus::Connected,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        });
        snapshot.connections = vec![Connection {
            peer: Peer {
                fingerprint: fingerprint(7),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(0),
            },
            address: "192.168.0.40:24800".parse().expect("an address"),
            input: InputStatus::Allowed,
            remote_desktop: there,
            remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
        }];
        desk.show(&snapshot, cx);
    });
    window.run_until_parked();
}

#[saseon::test]
fn turning_on_remote_desktop_asks_first_and_waits_for_the_other_computer(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    let able_tei = computer_with_fingerprint(7, "able-tei").id;
    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off),
    );
    assert_eq!(
        window.debug_bounds("remote-desktop"),
        None,
        "this computer is the one chosen"
    );
    screen.update(window, |desk, cx| desk.choose(&able_tei, cx));
    window.run_until_parked();

    let turn_on = bounds(window, "remote-desktop-button").center();
    window.simulate_click(turn_on, Modifiers::none());
    assert_eq!(
        asked(&screen, window).as_deref(),
        Some("Turn on Remote Desktop to able-tei?")
    );
    assert!(
        messages.try_iter().next().is_none(),
        "nothing is turned on before the answer"
    );
    screen.update(window, |desk, cx| desk.answer(true, cx));
    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::TurnOnRemoteDesktop(able_tei)]
    );

    show_windows(&screen, window, RemoteDesktopThere::TurningOn);
    let turning_on = bounds(window, "remote-desktop-button").center();
    window.simulate_click(turning_on, Modifiers::none());
    assert_eq!(asked(&screen, window), None, "it is under way already");

    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::On),
    );
    let opened = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&opened);
    window.update(|_, cx| {
        cx.subscribe(&screen, move |_, open: &OpenRemoteDesktop, _| {
            heard.borrow_mut().push(open.computer.name.to_string());
        })
        .detach();
    });
    let open = bounds(window, "remote-desktop-button").center();
    window.simulate_click(open, Modifiers::none());
    assert_eq!(*opened.borrow(), ["able-tei"]);
    assert_eq!(asked(&screen, window), None, "opening asks nothing");
}

/// The desk opens with this computer chosen, and the other's screen is one press away all the same.
#[saseon::test]
fn a_screen_is_opened_without_choosing_its_card(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened(cx);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&opened);
    window.update(|_, cx| {
        cx.subscribe(&screen, move |_, open: &OpenRemoteDesktop, _| {
            heard.borrow_mut().push(open.computer.name.to_string());
        })
        .detach();
    });
    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::On),
    );

    press(window, "remote-desktop-offer-0");
    assert_eq!(*opened.borrow(), ["able-tei"]);

    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off),
    );
    press(window, "remote-desktop-offer-0");
    assert_eq!(
        asked(&screen, window).as_deref(),
        Some("Turn on Remote Desktop to able-tei?"),
        "turning it on is asked first"
    );
    assert_eq!(messages.try_iter().count(), 0);
}

#[saseon::test]
fn the_question_goes_when_it_was_turned_on_meanwhile(cx: &mut TestAppContext) {
    let (screen, window, _) = opened(cx);
    let able_tei = computer_with_fingerprint(7, "able-tei").id;
    let off = RemoteDesktopThere::Said(RemoteDesktopStatus::Off);
    show_windows(&screen, window, off);
    screen.update(window, |desk, cx| {
        desk.ask_to_turn_on_remote_desktop(&able_tei, cx);
    });
    assert!(asked(&screen, window).is_some());

    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::On),
    );

    assert_eq!(asked(&screen, window), None);
}

/// Mini stands on the desk at home alone, and this computer is at the office.
fn with_mini_elsewhere(snapshot: &mut Snapshot) {
    let mini = computer("mini", "mini-mac");
    let mut home = burrow_testkit::build::home();
    home.id = burrow_domain::PlaceId::new(2);
    home.computers = vec![mini.clone()];
    let place = Some(home.id);
    snapshot.places.push(home);
    snapshot.elsewhere = vec![burrow_app::Far {
        computer: mini,
        place,
        reach: burrow_app::Reach::OutOfReach,
    }];
}

#[saseon::test]
fn a_computer_of_another_place_is_described_and_its_pairing_ended_everywhere(
    cx: &mut TestAppContext,
) {
    let (screen, window, messages) = opened_with(cx, with_mini_elsewhere);
    press(window, "far-0-0");

    let tree = saseon::test::a11y_tree(window);
    assert!(tree.contains("Heading \"mini-mac\""), "{tree}");
    assert!(tree.contains("On the Home desk"), "{tree}");
    screen.read_with(window, |screen, _| {
        assert!(
            screen.board.cards.iter().all(|card| !card.selected),
            "no card on the board is the one described"
        );
    });

    press(window, "inspector-remove");
    screen.update(window, |screen, cx| {
        let asking = screen.asking.as_ref().map(Asking::title).cloned();
        assert_eq!(asking, Some("End pairing with mini-mac?".into()));
        screen.answer(true, cx);
    });

    assert_eq!(
        messages.try_iter().collect::<Vec<_>>(),
        [Msg::EndPairing(computer("mini", "mini-mac").id)]
    );
}

#[saseon::test]
fn outside_there_is_no_desk_and_the_network_can_be_made_a_place(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened_with(cx, |snapshot| {
        with_mini_elsewhere(snapshot);
        snapshot.whereabouts = burrow_domain::Whereabouts::Outside {
            network: Some(burrow_testkit::build::network(9)),
        };
    });
    assert_eq!(window.debug_bounds("board"), None);
    assert_eq!(window.debug_bounds("shelf"), None);
    assert!(window.debug_bounds("outside").is_some());
    let asked = std::rc::Rc::new(std::cell::Cell::new(0));
    let heard = std::rc::Rc::clone(&asked);
    let _subscription = window.update(|_, cx| {
        cx.subscribe(&screen, move |_, _: &MakeThisAPlace, _| {
            heard.set(heard.get() + 1);
        })
    });

    press(window, "make-a-place");

    assert_eq!(asked.get(), 1, "the window asks what the network is");
    assert_eq!(messages.try_iter().count(), 0);
}

/// Nothing tells such a network from another, so it cannot be a place.
#[saseon::test]
fn a_network_that_cannot_be_told_is_not_offered(cx: &mut TestAppContext) {
    let (screen, window, _messages) = opened_with(cx, |snapshot| {
        snapshot.whereabouts = burrow_domain::Whereabouts::Outside { network: None };
    });
    let asked = std::rc::Rc::new(std::cell::Cell::new(false));
    let heard = std::rc::Rc::clone(&asked);
    let _subscription = window
        .update(|_, cx| cx.subscribe(&screen, move |_, _: &MakeThisAPlace, _| heard.set(true)));

    press(window, "make-a-place");

    assert!(!asked.get());
}

/// The desk of the last place stays in sight until the next network is known, so a short loss moves nothing.
#[saseon::test]
fn the_desk_stays_while_the_network_is_found_out(cx: &mut TestAppContext) {
    let (_screen, window, _messages) = opened_with(cx, |snapshot| {
        snapshot.whereabouts = burrow_domain::Whereabouts::Between {
            last: Some(burrow_testkit::build::home().id),
        };
    });

    assert!(window.debug_bounds("board").is_some());
    assert_eq!(window.debug_bounds("outside"), None);
}

#[saseon::test]
fn outside_the_cards_take_the_board_and_the_shelf_until_the_desk_returns(cx: &mut TestAppContext) {
    let (screen, window, messages) = opened_with(cx, with_mini_elsewhere);
    let home = screen.read_with(window, |desk, _| desk.snapshot.clone().expect("the desk"));
    let board = bounds(window, "board");
    let shelf = bounds(window, "shelf");
    let mut outside = home.clone();
    outside.whereabouts = burrow_domain::Whereabouts::Outside { network: None };
    outside.tailscale = Some(burrow_domain::Tailscale::Off);
    outside.desk.truncate(1);
    outside.shelf.clear();
    screen.update(window, |desk, cx| desk.show(&outside, cx));
    window.run_until_parked();
    assert_eq!(bounds(window, "outside"), board);
    assert_eq!(bounds(window, "silent"), shelf);
    assert_eq!(window.debug_bounds("far-0-0"), None);
    let tree = saseon::test::a11y_tree(window);
    for label in [
        "No computer can be reached from here",
        "Tailscale is off on this computer.",
        "mini-mac, at Home, Not reachable",
        "Tailscale: Off",
    ] {
        assert!(tree.contains(label), "{tree}");
    }
    press(window, "outside-mini");
    assert!(saseon::test::a11y_tree(window).contains("Heading \"mini-mac\""));
    outside.elsewhere[0].reach = burrow_app::Reach::Tailscale { round_trip: None };
    outside.tailscale = Some(burrow_testkit::build::tailscale_on(1));
    screen.update(window, |desk, cx| desk.show(&outside, cx));
    window.run_until_parked();
    assert!(bounds(window, "outside-mini").bottom() <= board.bottom());
    let tree = saseon::test::a11y_tree(window);
    assert!(
        tree.contains("Remote Desktop opens Windows computers only."),
        "{tree}"
    );
    assert!(!tree.contains("No computer can be reached"), "{tree}");
    screen.update(window, |desk, cx| desk.show(&home, cx));
    window.run_until_parked();
    assert_eq!(bounds(window, "board"), board);
    assert_eq!(bounds(window, "shelf"), shelf);
    assert_eq!(window.debug_bounds("outside"), None);
    assert_eq!(window.debug_bounds("silent"), None);
    assert!(window.debug_bounds("far-0-0").is_some());
    assert!(saseon::test::a11y_tree(window).contains("Heading \"mini-mac\""));
    assert_eq!(messages.try_iter().count(), 0);
}

#[saseon::test]
fn outside_the_windows_card_opens_its_screen_or_asks_first_and_stops_on_disconnect(
    cx: &mut TestAppContext,
) {
    let (screen, window, messages) = opened(cx);
    show_windows(
        &screen,
        window,
        RemoteDesktopThere::Said(RemoteDesktopStatus::On),
    );
    let mut outside = screen.read_with(window, |desk, _| desk.snapshot.clone().expect("the desk"));
    outside.whereabouts = burrow_domain::Whereabouts::Outside { network: None };
    let computer = outside.desk.pop().expect("Windows on the desk").computer;
    let panel_button: &'static str = format!("far-remote-{}", computer.id.as_str()).leak();
    let button: &'static str = format!("outside-remote-{}", computer.id.as_str()).leak();
    let card: &'static str = format!("outside-{}", computer.id.as_str()).leak();
    outside.desk.truncate(1);
    outside.shelf.clear();
    outside.elsewhere = vec![burrow_app::Far {
        computer,
        place: None,
        reach: burrow_app::Reach::Tailscale { round_trip: None },
    }];
    outside.connections[0].address = "100.64.0.7:24800".parse().expect("an address");
    let opened = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&opened);
    let _subscription = window.update(|_, cx| {
        cx.subscribe(&screen, move |_, open: &OpenRemoteDesktop, _| {
            heard.borrow_mut().push(open.computer.name.to_string());
        })
    });
    let mut home = outside.clone();
    home.whereabouts = burrow_testkit::build::at_home();
    screen.update(window, |desk, cx| desk.show(&home, cx));
    window.run_until_parked();
    assert_eq!(window.debug_bounds("remote-desktop-offer-0"), None);
    press(window, panel_button);
    assert_eq!(*opened.borrow(), ["able-tei"]);
    assert!(screen.read_with(window, |desk, _| desk.chosen.is_none()));
    opened.borrow_mut().clear();
    screen.update(window, |desk, cx| desk.show(&outside, cx));
    window.run_until_parked();
    assert_eq!(window.debug_bounds("remote-desktop-offer-0"), None);
    let at = window
        .debug_bounds(button)
        .expect("Open on the card")
        .center();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert_eq!(*opened.borrow(), ["able-tei"]);
    let picked = window.debug_bounds(card).expect("the card").center();
    window.simulate_click(picked, Modifiers::none());
    window.run_until_parked();
    assert!(saseon::test::a11y_tree(window).contains("Heading \"able-tei\""));
    outside.connections[0].remote_desktop = RemoteDesktopThere::Said(RemoteDesktopStatus::Off);
    screen.update(window, |desk, cx| desk.show(&outside, cx));
    window.run_until_parked();
    assert_eq!(window.debug_bounds(button).expect("Turn on").center(), at);
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert_eq!(
        asked(&screen, window).as_deref(),
        Some("Turn on Remote Desktop to able-tei?")
    );
    outside.elsewhere[0].reach = burrow_app::Reach::Silent;
    outside.connections.clear();
    screen.update(window, |desk, cx| desk.show(&outside, cx));
    window.run_until_parked();
    assert_eq!(window.debug_bounds(button), None);
    assert_eq!(asked(&screen, window), None);
    assert_eq!(messages.try_iter().count(), 0);
}

#[saseon::test]
fn outside_four_cards_fit_in_two_rows_before_the_board_scrolls(cx: &mut TestAppContext) {
    let (_, window, _) = opened_with(cx, |snapshot| {
        snapshot.whereabouts = burrow_domain::Whereabouts::Outside { network: None };
        snapshot.elsewhere = ["a", "b", "c", "d", "e"]
            .map(|id| burrow_app::Far {
                computer: computer(id, id),
                place: None,
                reach: burrow_app::Reach::Tailscale { round_trip: None },
            })
            .into();
    });
    let board = bounds(window, "outside");
    let first = bounds(window, "outside-a");
    let second = bounds(window, "outside-b");
    let third = bounds(window, "outside-c");
    let fourth = bounds(window, "outside-d");
    assert_eq!(first.top(), second.top());
    assert!(first.right() < second.left());
    assert_eq!(first.left(), third.left());
    assert!(first.bottom() < third.top());
    assert_eq!(third.top(), fourth.top());
    assert!(fourth.bottom() < board.bottom());
    assert!(bounds(window, "silent").top() > board.bottom());
}
