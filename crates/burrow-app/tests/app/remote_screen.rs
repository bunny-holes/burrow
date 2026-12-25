//! The window with the screen of another computer (#130): when it opens, with what, and what goes there. Mostly `update`
//! only; the last tests run its loop with fakes.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use burrow_app::port::remote_screen::{
    End, Event, Host, Password, Picture, Pointer, ScreenInput, SignIn, Tile,
};
use burrow_app::port::transport::{KeyExchange, Peer};
use burrow_app::remote_screen::{
    self, Effect, Msg, Ports, ScreenPresenter, Snapshot, Stage, State, There, Trouble, update,
};
use burrow_app::{
    CertificateThere, Changed, ComputerStatus, Connection, Far, InputStatus, OnDesk, Reach,
    RemoteDesktopThere, mailbox,
};
use burrow_domain::{
    Arranger, Button, Cell, CertificateDigest, ComputerId, KeyCode, Press, RemoteDesktopStatus,
    ScreenSize,
};
use burrow_testkit::build::{at, computer, computer_with_fingerprint, fingerprint, pairing_code};
use burrow_testkit::contract::remote_screen::OtherComputer as _;
use burrow_testkit::{FakeRemoteScreen, ManualClock};

const CERTIFICATE: CertificateDigest = CertificateDigest::from_sha256([0xc5; 32]);
const THERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2)), 3389);

/// What the desk shows of computer 2, connected with Remote Desktop on, once it answered `certificate`.
fn on(certificate: CertificateThere) -> burrow_app::Snapshot {
    let mut desk =
        burrow_app::State::new(computer("local", "This computer"), fingerprint(1)).snapshot();
    desk.desk.push(OnDesk {
        computer: computer_with_fingerprint(2, "able-tei"),
        cell: Cell::new(3, 1).expect("on the board"),
        arranger: Arranger::ThisComputer,
        status: ComputerStatus::Connected,
        round_trips: vec![Duration::from_millis(9), Duration::from_millis(3)],
        disagreement: None,
        ssh_host: None,
        namesake: None,
    });
    desk.connections.push(Connection {
        peer: Peer {
            fingerprint: fingerprint(2),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(123_456),
        },
        // Burrow's own port, not that of Remote Desktop.
        address: SocketAddr::new(THERE.ip(), 24800),
        input: InputStatus::Allowed,
        remote_desktop: RemoteDesktopThere::Said(RemoteDesktopStatus::On),
        remote_desktop_certificate: certificate,
    });
    desk
}

fn told(desk: &burrow_app::Snapshot) -> Msg {
    Msg::Desk(There::of(
        desk,
        &ComputerId::from_fingerprint(fingerprint(2)),
    ))
}

fn said(certificate: CertificateThere) -> Msg {
    told(&on(certificate))
}

/// The desk while the two are not connected.
fn away() -> Msg {
    let mut desk = on(CertificateThere::NotAsked);
    set_status(&mut desk, ComputerStatus::Offline);
    desk.connections.clear();
    told(&desk)
}

fn set_status(desk: &mut burrow_app::Snapshot, status: ComputerStatus) {
    desk.desk.last_mut().expect("computer 2").status = status;
}

fn window() -> State {
    State::new(computer_with_fingerprint(2, "able-tei"), size(1280, 800))
}

fn size(width: u32, height: u32) -> ScreenSize {
    ScreenSize::nearest(width, height, 100)
}

fn step(window: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    let mut effects = Vec::new();
    let _ = update(window, at(secs), msg, &mut effects);
    effects
}

fn changed(window: &mut State, secs: u64, msg: Msg) -> Changed {
    update(window, at(secs), msg, &mut Vec::new())
}

fn ada() -> SignIn {
    SignIn {
        user: "ada".to_owned(),
        password: Password::new("correct horse".to_owned()),
    }
}

fn opens(size: ScreenSize) -> Effect {
    Effect::Open {
        host: Host {
            address: THERE,
            certificate: CERTIFICATE,
        },
        sign_in: ada(),
        size,
    }
}

fn trouble(state: &State) -> Option<Trouble> {
    match state.snapshot().stage {
        Stage::SignIn { trouble } => trouble,
        other => panic!("{other:?} asks nobody to sign in"),
    }
}

fn picture() -> Picture {
    let tile = Tile {
        left: 0,
        top: 0,
        width: 1,
        height: 1,
        pixels: vec![0, 0, 0, 0xff],
    };
    Picture {
        width: 1,
        height: 1,
        tiles: [tile.into()].into(),
    }
}

/// A window whose screen is shown.
fn shown() -> State {
    let mut state = window();
    step(
        &mut state,
        0,
        said(CertificateThere::Said(Some(CERTIFICATE))),
    );
    step(&mut state, 0, Msg::SignIn(ada()));
    step(&mut state, 0, Msg::Screen(Event::SignedIn));
    step(&mut state, 0, Msg::Screen(Event::Shows(picture())));
    step(&mut state, 0, Msg::Typing(true));
    state
}

fn key(key: KeyCode, press: Press) -> ScreenInput {
    ScreenInput::Key { key, press }
}

fn t(press: Press) -> ScreenInput {
    key(KeyCode::from_usage(0x17).expect("a key"), press)
}

#[test]
fn the_certificate_is_asked_for_while_the_user_types() {
    let mut state = window();
    assert_eq!(step(&mut state, 0, away()), []);

    assert_eq!(
        step(&mut state, 1, said(CertificateThere::NotAsked)),
        [Effect::AskDesk]
    );
    assert_eq!(step(&mut state, 1, said(CertificateThere::Asked)), []);
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    assert_eq!(step(&mut state, 2, said(answer)), []);

    assert_eq!(
        step(&mut state, 9, Msg::SignIn(ada())),
        [opens(size(1280, 800))]
    );
    assert_eq!(state.snapshot().stage, Stage::SigningIn);
}

#[test]
fn a_certificate_from_the_last_window_is_asked_for_again() {
    let mut state = window();

    let before = CertificateThere::Said(Some(CERTIFICATE));
    assert_eq!(step(&mut state, 0, said(before)), [Effect::AskDesk]);
}

#[test]
fn it_opens_as_soon_as_the_certificate_is_there() {
    let mut state = window();
    step(&mut state, 0, said(CertificateThere::NotAsked));

    assert_eq!(step(&mut state, 1, Msg::SignIn(ada())), []);
    assert_eq!(state.snapshot().stage, Stage::SigningIn);
    assert_eq!(step(&mut state, 2, said(CertificateThere::Asked)), []);
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    assert_eq!(step(&mut state, 3, said(answer)), [opens(size(1280, 800))]);
}

#[test]
fn nobody_signs_in_without_a_certificate() {
    let mut state = window();
    step(&mut state, 0, said(CertificateThere::Asked));
    step(&mut state, 1, Msg::SignIn(ada()));

    // It could not read one, and is asked again for the next try.
    assert_eq!(
        step(&mut state, 2, said(CertificateThere::Said(None))),
        [Effect::AskDesk]
    );
    assert_eq!(trouble(&state), Some(Trouble::NoCertificate));

    // It says nothing at all.
    step(&mut state, 3, said(CertificateThere::Asked));
    step(&mut state, 4, Msg::SignIn(ada()));
    assert_eq!(state.wake_at(), Some(at(14)));
    assert_eq!(changed(&mut state, 13, Msg::Woke), Changed::No);
    assert_eq!(changed(&mut state, 14, Msg::Woke), Changed::Yes);
    assert_eq!(trouble(&state), Some(Trouble::NoCertificate));
    assert_eq!(state.wake_at(), None);
}

#[test]
fn a_question_that_got_lost_is_asked_again() {
    let mut state = window();
    step(&mut state, 0, said(CertificateThere::NotAsked));
    step(&mut state, 1, Msg::SignIn(ada()));

    // The connection it went over broke, and another stands.
    assert_eq!(step(&mut state, 2, away()), []);
    assert_eq!(
        step(&mut state, 3, said(CertificateThere::NotAsked)),
        [Effect::AskDesk]
    );

    // The desk never said that it asks: the next try does not rely on it.
    step(&mut state, 11, Msg::Woke);
    assert_eq!(trouble(&state), Some(Trouble::NoCertificate));
    assert_eq!(step(&mut state, 12, Msg::SignIn(ada())), [Effect::AskDesk]);
}

#[test]
fn signing_in_needs_the_other_computer_on_the_desk() {
    let mut state = window();
    step(&mut state, 0, away());

    assert_eq!(step(&mut state, 1, Msg::SignIn(ada())), []);
    assert_eq!(trouble(&state), Some(Trouble::NotConnected));
}

/// Only one that is paired, connected and has it on is known at all.
#[test]
fn what_an_unpaired_computer_or_one_without_it_says_is_nothing() {
    let id = ComputerId::from_fingerprint(fingerprint(2));
    let nothing = There::of(&on(CertificateThere::NotAsked), &computer("x", "x").id);
    let answer = CertificateThere::Said(Some(CERTIFICATE));

    let mut waiting = on(answer);
    set_status(&mut waiting, ComputerStatus::Waiting(pairing_code(123_456)));
    assert_eq!(There::of(&waiting, &id), nothing);

    let mut off = on(answer);
    off.connections[0].remote_desktop = RemoteDesktopThere::Said(RemoteDesktopStatus::Off);
    assert_eq!(There::of(&off, &id), nothing);

    assert_ne!(There::of(&on(answer), &id), nothing);
}

/// Linked over Tailscale it is on no desk here, or on this one and somewhere else now.
#[test]
fn a_computer_linked_over_tailscale_is_opened_at_its_address_there() {
    let id = ComputerId::from_fingerprint(fingerprint(2));
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    let round_trip = Some(Duration::from_millis(18));
    let mut desk = on(answer);
    let there = desk.desk.last().expect("computer 2").computer.clone();
    let far = |reach| Far {
        computer: there.clone(),
        place: None,
        reach,
    };
    set_status(&mut desk, ComputerStatus::Offline);
    desk.connections[0].address = SocketAddr::from(([100, 64, 0, 2], 24800));
    let nothing = There::of(&desk, &id);

    desk.elsewhere = vec![far(Reach::Tailscale { round_trip })];
    let mut linked = window();
    step(&mut linked, 0, told(&desk));

    assert_eq!(
        step(&mut linked, 1, Msg::SignIn(ada())).len(),
        1,
        "it connects"
    );
    assert_ne!(There::of(&desk, &id), nothing);
    desk.desk.pop();
    assert_ne!(There::of(&desk, &id), nothing);
    let unreached = [Reach::Silent, Reach::OutOfReach, Reach::NoWay];
    for reach in unreached.into_iter().chain([Reach::Nearby]) {
        desk.elsewhere = vec![far(reach)];
        assert_eq!(There::of(&desk, &id), nothing, "{reach:?}");
    }
}

#[test]
fn the_window_says_how_it_ended_and_asks_again() {
    for end in [
        End::NoAnswer,
        End::WrongSignIn,
        End::NotAllowed,
        End::EndedThere,
        End::Failed("it broke".to_owned()),
    ] {
        let mut state = shown();

        assert_eq!(
            step(&mut state, 1, Msg::Screen(Event::Ended(end.clone()))),
            []
        );

        assert_eq!(trouble(&state), Some(Trouble::Ended(end)));
        assert!(!state.snapshot().typing);
        assert_eq!(
            step(&mut state, 2, Msg::SignIn(ada())),
            [opens(size(1280, 800))]
        );
    }
}

/// Its system makes a new certificate now and then, so the next try asks which it is.
#[test]
fn another_certificate_is_asked_about() {
    let mut state = window();
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    step(&mut state, 0, said(answer));
    step(&mut state, 0, Msg::SignIn(ada()));
    step(&mut state, 0, said(CertificateThere::Asked));
    step(&mut state, 0, said(answer));

    assert_eq!(
        step(
            &mut state,
            1,
            Msg::Screen(Event::Ended(End::AnotherComputer))
        ),
        [Effect::AskDesk]
    );
    assert_eq!(trouble(&state), Some(Trouble::Ended(End::AnotherComputer)));
}

#[test]
fn the_screen_goes_on_when_the_desk_loses_the_other_computer() {
    let mut state = shown();

    assert_eq!(step(&mut state, 1, away()), []);

    let snapshot = state.snapshot();
    assert!(!snapshot.is_reachable);
    assert_eq!(snapshot.round_trip, None);
    assert_eq!(
        snapshot.stage,
        Stage::Shown {
            picture: picture(),
            pointer: Pointer::Arrow
        }
    );
    assert_eq!(
        step(&mut state, 2, Msg::PutIn(t(Press::Down))),
        [Effect::PutIn(t(Press::Down))]
    );
}

#[test]
fn it_says_how_far_the_other_computer_is() {
    let mut state = window();
    step(&mut state, 0, said(CertificateThere::NotAsked));

    let snapshot = state.snapshot();
    assert!(snapshot.is_reachable);
    assert_eq!(snapshot.round_trip, Some(Duration::from_millis(3)));
}

#[test]
fn nothing_is_put_in_before_the_screen_is_there() {
    let mut state = window();
    step(
        &mut state,
        0,
        said(CertificateThere::Said(Some(CERTIFICATE))),
    );
    step(&mut state, 0, Msg::SignIn(ada()));

    assert_eq!(step(&mut state, 1, Msg::PutIn(t(Press::Down))), []);
    assert_eq!(step(&mut state, 1, Msg::CtrlAltDel), []);
}

#[test]
fn what_is_down_is_lifted_when_the_keyboard_leaves_the_screen() {
    let mut state = shown();
    let left = |press| ScreenInput::Button {
        button: Button::Left,
        press,
    };
    for input in [
        key(KeyCode::LEFT_SHIFT, Press::Down),
        t(Press::Down),
        // Held, it says so again.
        t(Press::Down),
        left(Press::Down),
    ] {
        assert_eq!(
            step(&mut state, 1, Msg::PutIn(input)),
            [Effect::PutIn(input)]
        );
    }

    assert_eq!(
        step(&mut state, 2, Msg::Typing(false)),
        [
            left(Press::Up),
            t(Press::Up),
            key(KeyCode::LEFT_SHIFT, Press::Up)
        ]
        .map(Effect::PutIn)
    );
    assert_eq!(
        step(&mut state, 3, Msg::PutIn(t(Press::Up))),
        [],
        "it is up there already"
    );
}

/// macOS does not say that a key came up while Command was down, so what was typed with it comes up with it.
#[test]
fn what_was_typed_with_command_comes_up_with_it() {
    let mut state = shown();
    for down in [
        key(KeyCode::LEFT_SHIFT, Press::Down),
        key(KeyCode::LEFT_META, Press::Down),
        t(Press::Down),
    ] {
        step(&mut state, 1, Msg::PutIn(down));
    }

    let up = key(KeyCode::LEFT_META, Press::Up);
    assert_eq!(
        step(&mut state, 2, Msg::PutIn(up)),
        [t(Press::Up), up].map(Effect::PutIn)
    );
    // Shift says itself when it comes up.
    assert_eq!(
        step(&mut state, 3, Msg::Typing(false)),
        [Effect::PutIn(key(KeyCode::LEFT_SHIFT, Press::Up))]
    );
}

/// The four left modifiers give captured input back everywhere in Burrow.
#[test]
fn the_four_left_modifiers_give_the_keyboard_back() {
    let mut state = shown();
    for modifier in [KeyCode::LEFT_META, KeyCode::LEFT_ALT, KeyCode::LEFT_SHIFT] {
        let down = key(modifier, Press::Down);
        assert_eq!(step(&mut state, 1, Msg::PutIn(down)), [Effect::PutIn(down)]);
    }
    assert!(state.snapshot().typing);

    let last = Msg::PutIn(key(KeyCode::LEFT_CONTROL, Press::Down));
    assert_eq!(
        step(&mut state, 1, last),
        [KeyCode::LEFT_SHIFT, KeyCode::LEFT_ALT, KeyCode::LEFT_META]
            .map(|modifier| Effect::PutIn(key(modifier, Press::Up)))
    );
    assert!(!state.snapshot().typing);
}

#[test]
fn ctrl_alt_del_is_pressed_and_lifted() {
    let mut state = shown();
    step(&mut state, 1, Msg::PutIn(t(Press::Down)));

    let (control, alt) = (KeyCode::LEFT_CONTROL, KeyCode::LEFT_ALT);
    assert_eq!(
        step(&mut state, 2, Msg::CtrlAltDel),
        [
            t(Press::Up),
            key(control, Press::Down),
            key(alt, Press::Down),
            key(KeyCode::DELETE, Press::Down),
            key(KeyCode::DELETE, Press::Up),
            key(alt, Press::Up),
            key(control, Press::Up),
        ]
        .map(Effect::PutIn)
    );
}

#[test]
fn the_screen_takes_the_size_of_the_window() {
    let mut state = window();
    let room = size(1600, 900);
    assert_eq!(step(&mut state, 0, Msg::Room(room)), []);
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    step(&mut state, 0, said(answer));
    assert_eq!(step(&mut state, 1, Msg::SignIn(ada())), [opens(room)]);

    let larger = size(1920, 1080);
    assert_eq!(
        step(&mut state, 2, Msg::Room(larger)),
        [Effect::Resize(larger)],
        "also while it signs in"
    );
    step(&mut state, 3, Msg::Screen(Event::SignedIn));
    assert_eq!(step(&mut state, 3, Msg::Room(larger)), []);
    assert_eq!(step(&mut state, 3, Msg::Room(room)), [Effect::Resize(room)]);
}

/// The window's loop on a thread of its own with the other computer played by the fake.
struct Running {
    window: burrow_app::Outbox<Msg>,
    desk: burrow_app::Inbox,
    shown: Receiver<Snapshot>,
    there: FakeRemoteScreen,
    clock: ManualClock,
    thread: thread::JoinHandle<()>,
}

struct Sent(mpsc::Sender<Snapshot>);

impl ScreenPresenter for Sent {
    fn present(&mut self, snapshot: Snapshot) {
        // The test may have seen enough.
        let _ = self.0.send(snapshot);
    }
}

fn running() -> Running {
    let there = FakeRemoteScreen::of(
        Host {
            address: THERE,
            certificate: CERTIFICATE,
        },
        ada(),
    );
    let (window, inbox) = mailbox();
    let (to_desk, desk) = mailbox();
    let (sent, shown) = mpsc::channel();
    let clock = ManualClock::default();
    let ports = Ports {
        screen: Box::new(there.clone()),
        presenter: Box::new(Sent(sent)),
        clock: Box::new(clock.clone()),
        desk: to_desk,
    };
    let state = self::window();
    let thread = thread::spawn(move || remote_screen::run(state, ports, &inbox));
    Running {
        window,
        desk,
        shown,
        there,
        clock,
        thread,
    }
}

impl Running {
    fn wait_for(&self, what: &str, is_it: impl Fn(&Stage) -> bool) {
        loop {
            let snapshot = self
                .shown
                .recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|error| panic!("{what} never came: {error}"));
            if is_it(&snapshot.stage) {
                return;
            }
        }
    }
}

#[test]
fn the_loop_asks_the_desk_opens_the_screen_and_closes_it() {
    let window = running();
    window.window.send(said(CertificateThere::NotAsked));
    assert_eq!(
        window.desk.receive(),
        burrow_app::Msg::OpenRemoteDesktop(ComputerId::from_fingerprint(fingerprint(2)))
    );
    let answer = CertificateThere::Said(Some(CERTIFICATE));
    window.window.send(said(answer));
    window.window.send(Msg::SignIn(SignIn {
        user: "ada".to_owned(),
        password: Password::new("not this one".to_owned()),
    }));
    window.wait_for("the refusal", |stage| {
        *stage
            == Stage::SignIn {
                trouble: Some(Trouble::Ended(End::WrongSignIn)),
            }
    });

    window.window.send(Msg::SignIn(ada()));
    window.wait_for("the screen", |stage| matches!(stage, Stage::Shown { .. }));
    window.window.send(Msg::Typing(true));
    window.window.send(Msg::PutIn(t(Press::Down)));
    window.window.send(Msg::Close);

    window.thread.join().expect("the loop ends with its window");
    assert_eq!(window.there.inputs(1), [t(Press::Down)]);
    assert!(!window.there.is_open());
}

#[test]
fn the_loop_wakes_for_a_certificate_that_does_not_come() {
    let window = running();
    window.window.send(said(CertificateThere::Asked));
    window.window.send(Msg::SignIn(ada()));
    window.wait_for("waiting", |stage| *stage == Stage::SigningIn);

    window.clock.set(at(60));
    // Anything makes it look at the clock; in the app the time itself does.
    window.window.send(Msg::Room(size(900, 700)));

    window.wait_for("giving up", |stage| {
        *stage
            == Stage::SignIn {
                trouble: Some(Trouble::NoCertificate),
            }
    });
    window.window.send(Msg::Close);
    window.thread.join().expect("the loop ends with its window");
}
