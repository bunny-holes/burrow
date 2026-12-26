//! The window with a test as its core: what the user does reaches it, and what it shows is on the screen.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use burrow_app::port::remote_screen::{End, Picture, Pointer, Tile};
use burrow_app::remote_screen::Trouble;
use burrow_domain::{Computer, KeyCode, Os};
use burrow_testkit::build::computer;
use saseon::test::a11y_tree;
use saseon::theme::{Scheme, Theme, ThemeMode};
use saseon::{
    Keystroke, Modifiers, MouseButton, ScrollDelta, TestAppContext, TouchPhase, VisualTestContext,
    point, size,
};

use super::*;

/// The window's core, played by the test.
struct Core {
    screen: Entity<RemoteScreen>,
    told: Rc<RefCell<Vec<Msg>>>,
}

impl Core {
    /// Everything the window said since the last time, without what it measured.
    fn heard(&self, cx: &mut VisualTestContext) -> Vec<Msg> {
        let mut heard = self.heard_with_room(cx);
        heard.retain(|msg| !matches!(msg, Msg::Room(_)));
        heard
    }

    fn heard_with_room(&self, cx: &mut VisualTestContext) -> Vec<Msg> {
        cx.run_until_parked();
        self.told.take()
    }

    fn show(&self, snapshot: Snapshot, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            self.screen
                .update(cx, |screen, cx| screen.show(snapshot, window, cx));
        });
        cx.run_until_parked();
    }
}

fn snapshot(stage: Stage) -> Snapshot {
    Snapshot {
        computer: Computer {
            os: Os::Windows,
            ..computer("tei", "able-tei")
        },
        is_reachable: true,
        round_trip: Some(Duration::from_millis(3)),
        stage,
        typing: false,
    }
}

/// A screen of 200 by 100 pixels in one tile.
fn shown() -> Stage {
    let tile = Tile {
        left: 0,
        top: 0,
        width: 200,
        height: 100,
        pixels: [0x20, 0x20, 0x20, 0xff].repeat(200 * 100),
    };
    Stage::Shown {
        picture: Picture {
            width: 200,
            height: 100,
            tiles: [tile.into()].into(),
        },
        pointer: Pointer::Arrow,
    }
}

/// A window of 400 by 240 points: 200 under the strip, where the screen is twice as large as its pixels.
fn window(cx: &mut TestAppContext) -> (Core, VisualTestContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);
    cx.update(|cx| {
        saseon::init(cx);
        cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light));
    });
    let (screen, window) = saseon::test::open(cx, |window, cx| {
        RemoteScreen::new(
            snapshot(Stage::SignIn { trouble: None }),
            move |msg| heard.borrow_mut().push(msg),
            window,
            cx,
        )
    });
    window.simulate_resize(size(px(400.), px(240.)));
    window.run_until_parked();
    (Core { screen, told }, window)
}

/// The same with the screen shown and what is said over the first one closed.
fn window_with_a_screen(cx: &mut TestAppContext) -> (Core, VisualTestContext) {
    let (core, mut window) = window(cx);
    core.show(snapshot(shown()), &mut window);
    core.show(
        Snapshot {
            typing: true,
            ..snapshot(shown())
        },
        &mut window,
    );
    pass(&mut window);
    press(&mut window, "remote-got-it");
    pass(&mut window);
    core.heard(&mut window);
    (core, window)
}

/// Long enough for a notification to have come or gone.
fn pass(window: &mut VisualTestContext) {
    window.executor().advance_clock(Duration::from_secs(1));
    window.run_until_parked();
}

fn press(window: &mut VisualTestContext, selector: &'static str) {
    let at = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
        .center();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
}

fn key(usage: u16, press: Press) -> Msg {
    Msg::PutIn(ScreenInput::Key {
        key: KeyCode::from_usage(usage).expect("a key"),
        press,
    })
}

fn at(x: u16, y: u16) -> Msg {
    Msg::PutIn(ScreenInput::Point { x, y })
}

fn left(press: Press) -> Msg {
    Msg::PutIn(ScreenInput::Button {
        button: Button::Left,
        press,
    })
}

#[saseon::test]
fn who_signs_in_goes_to_the_core_and_the_password_leaves_its_field(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.heard(&mut window);

    window.simulate_input("ada");
    window.simulate_keystrokes("enter");
    window.simulate_input("correct horse");
    window.simulate_keystrokes("enter");

    assert_eq!(
        core.heard(&mut window),
        [Msg::SignIn(SignIn {
            user: "ada".to_owned(),
            password: Password::new("correct horse".to_owned()),
        })]
    );
    core.screen.read_with(&window, |screen, cx| {
        assert_eq!(screen.password.read(cx).value(), "");
        assert_eq!(screen.user.read(cx).value(), "ada");
    });
}

#[saseon::test]
fn nobody_signs_in_without_a_name(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.heard(&mut window);

    press(&mut window, "remote-sign-in-go");

    assert_eq!(core.heard(&mut window), []);
}

/// Assistive technology reads a password field, and never what is in it.
#[saseon::test]
fn the_password_is_never_read_out(cx: &mut TestAppContext) {
    let (_core, mut window) = window(cx);
    window.simulate_keystrokes("enter");
    window.simulate_input("correct horse");
    window.run_until_parked();

    let tree = a11y_tree(&mut window);
    assert!(tree.contains("PasswordInput \"Password\""), "{tree}");
    assert!(!tree.contains("correct horse"), "{tree}");
}

#[saseon::test]
fn a_try_that_failed_says_why_and_takes_the_password_again(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.show(snapshot(Stage::SigningIn), &mut window);
    core.show(
        snapshot(Stage::SignIn {
            trouble: Some(Trouble::Ended(End::WrongSignIn)),
        }),
        &mut window,
    );

    assert!(a11y_tree(&mut window).contains("The user name or the password is wrong."));
    window.simulate_input("again");
    core.screen.read_with(&window, |screen, cx| {
        assert_eq!(screen.password.read(cx).value(), "again");
    });
}

#[saseon::test]
fn the_core_hears_how_much_room_the_window_has(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    let device = window.update(|window, _| window.scale_factor());
    let room = |width: f32, height: f32| {
        Msg::Room(ScreenSize::nearest(
            (width * device) as u32,
            (height * device) as u32,
            (device * 100.) as u32,
        ))
    };
    assert_eq!(
        core.heard_with_room(&mut window).last(),
        Some(&room(400., 200.))
    );

    window.simulate_resize(size(px(600.), px(340.)));
    assert_eq!(core.heard_with_room(&mut window), [room(600., 300.)]);

    // At its actual size the other computer keeps the screen it has.
    window.simulate_resize(size(px(900.), px(340.)));
    core.show(snapshot(shown()), &mut window);
    press(&mut window, "remote-got-it");
    press(&mut window, "remote-actual");
    core.heard_with_room(&mut window);
    window.simulate_resize(size(px(800.), px(340.)));
    assert_eq!(core.heard_with_room(&mut window), []);
    press(&mut window, "remote-fit");
    assert_eq!(core.heard_with_room(&mut window), [room(800., 300.)]);
}

#[saseon::test]
fn the_keyboard_types_on_the_screen_once_it_is_shown(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.heard(&mut window);

    core.show(snapshot(shown()), &mut window);
    assert_eq!(core.heard(&mut window), [Msg::Typing(true)]);

    window.simulate_keystrokes("a");
    let up = Keystroke::parse("a").expect("a keystroke");
    window.simulate_event(KeyUpEvent { keystroke: up });
    assert_eq!(
        core.heard(&mut window),
        [key(0x04, Press::Down), key(0x04, Press::Up)]
    );
}

/// A shortcut of the app or the system's menus is a shortcut there while the keyboard is there.
#[saseon::test]
fn shortcuts_go_to_the_screen_too(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);

    window.simulate_modifiers_change(Modifiers {
        platform: true,
        ..Modifiers::default()
    });
    window.simulate_keystrokes("cmd-w tab escape");
    window.simulate_modifiers_change(Modifiers::none());

    assert_eq!(
        core.heard(&mut window),
        [
            key(0xe3, Press::Down),
            key(0x1a, Press::Down),
            key(0x2b, Press::Down),
            key(0x29, Press::Down),
            key(0xe3, Press::Up),
        ]
    );
    assert!(window.debug_bounds("remote-screen").is_some());
}

#[saseon::test]
fn the_pointer_is_on_the_pixel_under_it_and_its_buttons_go_there(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);

    // Two points for each pixel, 40 below the window's top.
    window.simulate_mouse_move(point(px(100.), px(140.)), None, Modifiers::none());
    assert_eq!(core.heard(&mut window), [at(50, 50)]);

    window.simulate_mouse_down(
        point(px(100.), px(140.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(core.heard(&mut window), [at(50, 50), left(Press::Down)]);
    // Dragged over the strip and past the window, the nearest pixel is meant, and it comes up there.
    window.simulate_mouse_move(
        point(px(900.), px(10.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(core.heard(&mut window), [at(199, 0)]);
    window.simulate_mouse_up(
        point(px(900.), px(10.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(core.heard(&mut window), [at(199, 0), left(Press::Up)]);

    // With no button down the strip is this computer's.
    window.simulate_mouse_move(point(px(300.), px(10.)), None, Modifiers::none());
    assert_eq!(core.heard(&mut window), []);
}

#[saseon::test]
fn the_wheel_turns_there(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);

    window.simulate_event(ScrollEvent {
        position: point(px(100.), px(140.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });

    assert_eq!(
        core.heard(&mut window),
        [Msg::PutIn(ScreenInput::Wheel { dx: 0, dy: -120 })]
    );
}

#[saseon::test]
fn the_keys_that_give_the_keyboard_back_take_it_to_the_strip(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);

    // The core saw the four modifiers.
    core.show(snapshot(shown()), &mut window);

    assert_eq!(core.heard(&mut window), [Msg::Typing(false)]);
    window.update(|window, cx| {
        let screen = core.screen.read(cx);
        assert!(!screen.screen_focus.is_focused(window));
        assert!(screen.strip_focus.is_focused(window));
    });
    window.simulate_keystrokes("a");
    assert_eq!(core.heard(&mut window), [], "it types here again");

    // Pressing the screen gives it back, and it is there before the button is.
    window.simulate_mouse_down(
        point(px(100.), px(140.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(
        core.heard(&mut window),
        [Msg::Typing(true), at(50, 50), left(Press::Down)]
    );
}

#[saseon::test]
fn the_keyboard_leaves_with_the_window(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);

    window.deactivate_window();
    assert_eq!(core.heard(&mut window), [Msg::Typing(false)]);
    window.update(|window, _| window.activate_window());
    assert_eq!(core.heard(&mut window), [Msg::Typing(true)]);
}

const TOLD: &str = "Your keyboard now types on able-tei.";

#[saseon::test]
fn how_to_get_the_keyboard_back_is_said_once(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.show(snapshot(shown()), &mut window);
    pass(&mut window);
    assert!(a11y_tree(&mut window).contains(TOLD));
    core.heard(&mut window);

    press(&mut window, "remote-got-it");
    pass(&mut window);
    assert!(!a11y_tree(&mut window).contains(TOLD));
    // Nothing of that press was one on the other computer, and the keyboard is there again.
    let heard = core.heard(&mut window);
    assert!(
        heard.iter().all(|msg| matches!(msg, Msg::Typing(_))),
        "{heard:?}"
    );
    window.update(|window, cx| {
        assert!(core.screen.read(cx).screen_focus.is_focused(window));
    });

    let ended = Stage::SignIn {
        trouble: Some(Trouble::Ended(End::EndedThere)),
    };
    core.show(snapshot(ended), &mut window);
    core.show(snapshot(shown()), &mut window);
    pass(&mut window);
    assert!(!a11y_tree(&mut window).contains(TOLD));
}

/// Whoever found the keys needs no telling, and the keyboard stays where they took it.
#[saseon::test]
fn what_is_said_goes_with_the_keyboard(cx: &mut TestAppContext) {
    let (core, mut window) = window(cx);
    core.show(snapshot(shown()), &mut window);
    let typing = Snapshot {
        typing: true,
        ..snapshot(shown())
    };
    core.show(typing, &mut window);
    pass(&mut window);
    assert!(a11y_tree(&mut window).contains(TOLD));

    core.show(snapshot(shown()), &mut window);
    pass(&mut window);

    assert!(!a11y_tree(&mut window).contains(TOLD));
    window.update(|window, cx| {
        assert!(core.screen.read(cx).strip_focus.is_focused(window));
    });
}

#[saseon::test]
fn ctrl_alt_del_is_a_button_and_says_that_it_was_sent(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);
    window.simulate_resize(size(px(900.), px(440.)));

    press(&mut window, "remote-ctrl-alt-del");
    assert!(core.heard(&mut window).contains(&Msg::CtrlAltDel));
    assert!(a11y_tree(&mut window).contains("Button \"Sent\""));

    window.executor().advance_clock(SENT_FOR);
    window.run_until_parked();
    assert!(a11y_tree(&mut window).contains("Button \"Ctrl+Alt+Del\""));
}

#[saseon::test]
fn closing_the_window_closes_the_screen(cx: &mut TestAppContext) {
    let (core, mut window) = window_with_a_screen(cx);
    let Core { screen, told } = core;
    drop(screen);

    window.update(|window, _| window.remove_window());
    window.run_until_parked();

    assert_eq!(told.borrow().last(), Some(&Msg::Close));
}
