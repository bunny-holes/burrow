//! The Transport contract. A started adapter listens on a port of its own and dials others; both ends of a
//! connection learn which fingerprint TLS proved at the other end, where it is, and which of them dialed, and each has a
//! pairing code of its own to show, made up anew for each connection. A code typed on one end is held against the one the
//! other shows once that one expects it, and both hear whether it was right. Closing a connection ends it on both sides, this one included;
//! closing one it does not know does nothing. A computer that stops closes its connections at once, and says nothing
//! more itself. Stopping what never started, or stopping
//! twice, does nothing. One that starts again listens on the port it had. A message sent on a connection reaches the computer at its other end, under that end's own
//! connection id, in the order it was sent; one sent on a connection the adapter does not know is dropped. A clipboard
//! reaches it only while it takes them.
//! One started for those who are reached over Tailscale is connected with nobody else, whichever of the two dials.
//! A Wi-Fi check answers under its own number, and finds no connection on loopback over Wi-Fi. Round trips are not
//! checked here: measuring one needs a clock, so `burrow-net`'s own tests do.
//!
//! Each check takes `join`, which makes one new adapter, not started, with the fingerprint it will prove.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::mpsc::Receiver;

use burrow_app::port::transport::{
    Callers, ConnectionId, Direction, Event, KeyExchange, Message, Pairing, Peer, Transport, Trust,
    Typed, Verdict, WifiCheck,
};
use burrow_domain::{
    Along, CLIPBOARD_LIMIT, Cell, ComputerName, Copied, Edge, Fingerprint, Gesture, GesturePhase,
    Input, KeyCode, Os, PairingCode, PortNumber, PortRange, Press,
};

use super::{ears, wait_for};
use crate::build::png;

/// An adapter to check, and the fingerprint it will prove to the computers it connects to.
pub struct Joined {
    pub transport: Box<dyn Transport>,
    pub fingerprint: Fingerprint,
}

/// Far from the automatic range, so the checks do not collide with a Burrow running on this computer, and wide
/// enough that every check running at once finds a port the others have not taken.
fn ports() -> PortRange {
    let number = |number| PortNumber::new(number).expect("a test port is not 0");
    PortRange::new(number(47800), number(47899)).expect("47800 is before 47899")
}

/// Where nobody answers: the discard port, which by convention has no listener.
fn nobody() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 9))
}

pub fn a_dialed_computer_and_the_dialer_learn_each_others_fingerprint(
    mut join: impl FnMut() -> Joined,
) {
    let (mut listener, mut dialer) = (start(join()), start(join()));
    let address = loopback(listener.port);

    dialer.transport.connect(address);

    let heard_by_listener = wait_to_connect(&listener.ears);
    assert_eq!(heard_by_listener.peer.fingerprint, dialer.fingerprint);
    assert_eq!(heard_by_listener.address, loopback(dialer.port));
    assert_eq!(heard_by_listener.direction, Direction::Accepted);
    let heard_by_dialer = wait_to_connect(&dialer.ears);
    assert_eq!(heard_by_dialer.peer.fingerprint, listener.fingerprint);
    assert_eq!(heard_by_dialer.address, address);
    assert_eq!(heard_by_dialer.direction, Direction::Dialed);
    listener.transport.stop();
    dialer.transport.stop();
}

/// A code is made up anew by each end for each connection. With six digits, a real adapter could pick one of these twice
/// a few times in a million runs.
pub fn each_end_of_each_connection_shows_a_code_of_its_own(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));
    let mut shown = Vec::new();

    for _ in 0..2 {
        dialer.transport.connect(loopback(listener.port));
        let on_listener = wait_to_connect(&listener.ears);
        let on_dialer = wait_to_connect(&dialer.ears);
        shown.extend([on_listener.peer.code, on_dialer.peer.code]);
        dialer.transport.close(on_dialer.connection);
        wait_to_close(&listener.ears, on_listener.connection);
        wait_to_close(&dialer.ears, on_dialer.connection);
    }

    for (at, code) in shown.iter().enumerate() {
        assert!(!shown[..at].contains(code), "{shown:?}");
    }
    listener.transport.stop();
    dialer.transport.stop();
}

/// One end of a connection, and the code it shows there.
struct End {
    computer: Started,
    connection: ConnectionId,
    shows: PairingCode,
}

impl End {
    fn check_code(&mut self, code: PairingCode) {
        self.computer.transport.check_code(self.connection, code);
    }

    fn expect_code(&mut self) {
        self.computer.transport.expect_code(self.connection);
    }

    /// The next verdict heard here. Fails when it is about the other part of a check.
    fn verdict(&self, part: Typed) -> Verdict {
        wait_for(
            &self.computer.ears,
            "a verdict on a code",
            |event| match event {
                Event::CodeChecked {
                    connection,
                    typed,
                    verdict,
                } => {
                    assert_eq!((connection, typed), (self.connection, part));
                    Some(verdict)
                }
                _ => None,
            },
        )
    }
}

/// The two ends of a new connection, the one that dialed first.
fn two_ends(mut join: impl FnMut() -> Joined) -> [End; 2] {
    let (mut dialer, listener) = (start(join()), start(join()));
    dialer.transport.connect(loopback(listener.port));
    [dialer, listener].map(|computer| {
        let stood = wait_to_connect(&computer.ears);
        End {
            computer,
            connection: stood.connection,
            shows: stood.peer.code,
        }
    })
}

/// What each end hears of a code typed on the one and shown on the other.
fn verdicts(typed_on: &End, shown_on: &End) -> [Verdict; 2] {
    [
        typed_on.verdict(Typed::Here),
        shown_on.verdict(Typed::There),
    ]
}

/// What each end hears of `code`, once it is typed on the one and expected by the other.
fn checked(typed_on: &mut End, code: PairingCode, shown_on: &mut End) -> [Verdict; 2] {
    shown_on.expect_code();
    typed_on.check_code(code);
    verdicts(typed_on, shown_on)
}

/// The code typed last on `typed_on` has no verdict yet. Some typed after it the other way round, which are expected,
/// have theirs first, one after another: time enough for one that does not wait.
fn assert_no_verdict_yet(typed_on: &mut End, shown_on: &mut End) {
    for _ in 0..3 {
        let back = checked(shown_on, typed_on.shows, typed_on);
        assert_eq!(back, [Verdict::Right; 2]);
    }
}

/// Either end can show the code, whichever dialed, and a wrong one before does not spoil the right one.
pub fn both_ends_hear_whether_the_code_one_shows_was_typed_on_the_other(
    join: impl FnMut() -> Joined,
) {
    let [mut dialer, mut listener] = two_ends(join);
    let [dialer_shows, listener_shows] = [dialer.shows, listener.shows];

    // Its own code is not the one the other shows.
    let own = checked(&mut dialer, dialer_shows, &mut listener);
    assert_eq!(own, [Verdict::Wrong; 2]);
    let right = checked(&mut dialer, listener_shows, &mut listener);
    assert_eq!(right, [Verdict::Right; 2]);
    let back = checked(&mut listener, dialer_shows, &mut dialer);
    assert_eq!(back, [Verdict::Right; 2]);

    listener.computer.transport.stop();
    dialer.computer.transport.stop();
}

/// A computer that nobody placed must not learn the code by trying them all.
pub fn a_code_has_no_verdict_until_the_end_that_shows_it_expects_one(join: impl FnMut() -> Joined) {
    let [mut dialer, mut listener] = two_ends(join);

    dialer.check_code(listener.shows);
    assert_no_verdict_yet(&mut dialer, &mut listener);

    listener.expect_code();
    assert_eq!(verdicts(&dialer, &listener), [Verdict::Right; 2]);

    listener.computer.transport.stop();
    dialer.computer.transport.stop();
}

/// The end that shows the code counts a wrong one before the next has a verdict.
pub fn expecting_a_code_is_good_for_one(join: impl FnMut() -> Joined) {
    let [mut dialer, mut listener] = two_ends(join);
    let [dialer_shows, listener_shows] = [dialer.shows, listener.shows];

    // Said twice before one was typed, it is said once.
    listener.expect_code();
    let wrong = checked(&mut dialer, dialer_shows, &mut listener);
    assert_eq!(wrong, [Verdict::Wrong; 2]);

    dialer.check_code(listener_shows);
    assert_no_verdict_yet(&mut dialer, &mut listener);

    listener.expect_code();
    assert_eq!(verdicts(&dialer, &listener), [Verdict::Right; 2]);

    listener.computer.transport.stop();
    dialer.computer.transport.stop();
}

/// What the end that typed the right code says next must find the other knowing it was right.
pub fn the_end_that_shows_the_code_hears_the_verdict_before_what_the_other_says_next(
    join: impl FnMut() -> Joined,
) {
    let [mut dialer, mut listener] = two_ends(join);

    listener.expect_code();
    dialer.check_code(listener.shows);
    let _ = dialer.verdict(Typed::Here);
    let on_dialer = dialer.connection;
    dialer.computer.transport.send(on_dialer, Message::Accepted);

    let first = wait_for(
        &listener.computer.ears,
        "a verdict or a message",
        |event| match event {
            Event::CodeChecked { .. } | Event::Received { .. } => Some(event),
            _ => None,
        },
    );
    assert!(matches!(first, Event::CodeChecked { .. }), "{first:?}");

    listener.computer.transport.stop();
    dialer.computer.transport.stop();
}

pub fn a_code_on_a_connection_it_does_not_know_is_dropped(join: impl FnMut() -> Joined) {
    with_connection(join, |from, on_from, to, on_to| {
        let unknown = ConnectionId::new(u64::MAX);
        to.transport.expect_code(unknown);
        from.transport
            .check_code(unknown, crate::build::pairing_code(7));

        from.transport.send(on_from, Message::Leave);
        let next = wait_for(&to.ears, "a message, and no verdict", |event| match event {
            Event::CodeChecked { .. } | Event::Received { .. } => Some(event),
            _ => None,
        });
        assert_eq!(
            next,
            Event::Received {
                connection: on_to,
                message: Message::Leave
            }
        );
    });
}

pub fn the_keys_are_agreed_post_quantum(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));

    dialer.transport.connect(loopback(listener.port));

    let heard_by_listener = wait_to_connect(&listener.ears);
    let heard_by_dialer = wait_to_connect(&dialer.ears);
    assert_eq!(
        heard_by_listener.peer.key_exchange,
        KeyExchange::PostQuantum
    );
    assert_eq!(heard_by_dialer.peer.key_exchange, KeyExchange::PostQuantum);
    listener.transport.stop();
    dialer.transport.stop();
}

pub fn each_computer_listens_on_its_own_port_in_the_range(mut join: impl FnMut() -> Joined) {
    let (mut first, mut second) = (start(join()), start(join()));

    assert_ne!(first.port, second.port);
    for port in [first.port, second.port] {
        assert!(
            ports().numbers().any(|number| number == port),
            "{port:?} is outside {}",
            ports()
        );
    }
    first.transport.stop();
    second.transport.stop();
}

pub fn dialing_where_nobody_listens_is_unreachable(mut join: impl FnMut() -> Joined) {
    let mut dialer = start(join());

    dialer.transport.connect(nobody());

    let reason = wait_for(&dialer.ears, "the dial to end", |event| match event {
        Event::Unreachable { address, reason } if address == nobody() => Some(reason),
        _ => None,
    });
    assert!(!reason.is_empty(), "the log needs to know why");
    dialer.transport.stop();
}

pub fn a_computer_that_stops_is_closed_on_the_other_side(mut join: impl FnMut() -> Joined) {
    let (mut stopping, mut staying) = (start(join()), start(join()));
    staying.transport.connect(loopback(stopping.port));
    wait_to_connect(&stopping.ears);
    let connection = wait_to_connect(&staying.ears).connection;

    stopping.transport.stop();

    wait_to_close(&staying.ears, connection);
    assert!(
        stopping
            .ears
            .try_iter()
            .all(|event| !matches!(event, Event::Closed { .. })),
        "a computer that stopped says nothing more"
    );
    staying.transport.stop();
}

pub fn a_closed_connection_ends_on_both_sides(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));
    dialer.transport.connect(loopback(listener.port));
    let heard_by_listener = wait_to_connect(&listener.ears);
    let heard_by_dialer = wait_to_connect(&dialer.ears);

    dialer.transport.close(heard_by_dialer.connection);

    wait_to_close(&dialer.ears, heard_by_dialer.connection);
    wait_to_close(&listener.ears, heard_by_listener.connection);
    listener.transport.stop();
    dialer.transport.stop();
}

pub fn closing_a_connection_it_does_not_know_does_nothing(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));

    listener.transport.close(ConnectionId::new(u64::MAX));

    assert!(
        listener.ears.try_recv().is_err(),
        "nothing happened to hear"
    );
    dialer.transport.connect(loopback(listener.port));
    wait_to_connect(&listener.ears);
    wait_to_connect(&dialer.ears);
    listener.transport.stop();
    dialer.transport.stop();
}

pub fn messages_reach_the_other_computer_in_the_order_sent(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));
    dialer.transport.connect(loopback(listener.port));
    let heard_by_listener = wait_to_connect(&listener.ears);
    let heard_by_dialer = wait_to_connect(&dialer.ears);
    let key = KeyCode::from_usage(0x04).expect("0x04 is a key");
    let sent = [
        Message::Pair {
            name: ComputerName::from_claim("Studio Mac").expect("a name"),
            os: Os::Mac,
            cell: Cell::new(3, 1).expect("on the board"),
            trust: Trust::WaitsForCode,
        },
        Message::Accepted,
        Message::Access(burrow_domain::InputStatus::Allowed),
        Message::RemoteDesktop(burrow_domain::RemoteDesktopStatus::Off),
        Message::TurnOnRemoteDesktop,
        Message::TriedRemoteDesktop(burrow_domain::RemoteDesktopStatus::On),
        Message::Probe(42),
        Message::Progress {
            probe: 42,
            put_in: false,
        },
        Message::Taken {
            cell: Cell::new(3, 1).expect("on the board"),
            by: ComputerName::from_claim("macpro-xiyo").expect("a name"),
        },
        Message::Enter {
            edge: Edge::Left,
            along: Along::START,
        },
        Message::Input(Input::Motion { dx: 3.5, dy: -1.0 }),
        Message::Input(Input::Key {
            key,
            press: Press::Down,
        }),
        Message::Input(Input::KeyRepeat { key }),
        Message::Input(Input::Key {
            key,
            press: Press::Up,
        }),
        Message::Input(Input::Gesture(Gesture::Magnify {
            phase: GesturePhase::Began,
            delta: 0.0,
        })),
        Message::Input(Input::Gesture(Gesture::Magnify {
            phase: GesturePhase::Changed,
            delta: -0.125,
        })),
        Message::Input(Input::Gesture(Gesture::Magnify {
            phase: GesturePhase::Cancelled,
            delta: 0.0,
        })),
        Message::ReachedEdge {
            edge: Edge::Right,
            along: Along::new(0.375).expect("a fraction"),
        },
        Message::Leave,
    ];

    for message in &sent {
        dialer
            .transport
            .send(heard_by_dialer.connection, message.clone());
    }

    for message in sent {
        let heard = wait_to_receive(&listener.ears, heard_by_listener.connection);
        assert_eq!(heard, message);
    }
    for reply in [Message::Decline, Message::Unpair] {
        listener
            .transport
            .send(heard_by_listener.connection, reply.clone());
        assert_eq!(
            wait_to_receive(&dialer.ears, heard_by_dialer.connection),
            reply
        );
    }
    listener.transport.stop();
    dialer.transport.stop();
}

pub fn a_message_to_a_connection_it_does_not_know_is_dropped(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));

    listener
        .transport
        .send(ConnectionId::new(u64::MAX), Message::Leave);

    dialer.transport.connect(loopback(listener.port));
    let heard_by_listener = wait_to_connect(&listener.ears);
    let heard_by_dialer = wait_to_connect(&dialer.ears);
    let after = Message::Input(Input::Motion { dx: 1.0, dy: 2.0 });
    dialer
        .transport
        .send(heard_by_dialer.connection, after.clone());
    assert_eq!(
        wait_to_receive(&listener.ears, heard_by_listener.connection),
        after
    );
    listener.transport.stop();
    dialer.transport.stop();
}

/// Loopback is no Wi-Fi: a check answers under its own number and names none of the connections asked about, neither
/// the one that stands on loopback nor one the adapter does not know.
pub fn a_wifi_check_answers_under_its_number_and_loopback_is_no_wifi(join: impl FnMut() -> Joined) {
    with_connection(join, |dialer, on_dialer, listener, on_listener| {
        for (computer, connection, check) in [
            (dialer, on_dialer, WifiCheck::new(7)),
            (listener, on_listener, WifiCheck::new(8)),
        ] {
            computer
                .transport
                .check_wifi(check, vec![connection, ConnectionId::new(u64::MAX)]);
            let over_wifi =
                wait_for(
                    &computer.ears,
                    "the Wi-Fi check to answer",
                    |event| match event {
                        Event::WifiChecked {
                            check: answered,
                            over_wifi,
                        } if answered == check => Some(over_wifi),
                        _ => None,
                    },
                );
            assert_eq!(over_wifi, []);
        }
    });
}

/// Outside of every place a computer is there for those it reaches over Tailscale and for nobody else, whichever dials.
pub fn one_that_is_there_over_tailscale_alone_is_connected_with_nobody_else(
    mut join: impl FnMut() -> Joined,
) {
    let mut outside = start_for(Callers::OverTailscale, join());
    let mut other = start(join());

    let (to_it, from_it) = (loopback(outside.port), loopback(other.port));
    for (dialer, address) in [(&mut other, to_it), (&mut outside, from_it)] {
        dialer.transport.connect(address);
        let missed = wait_for(&dialer.ears, "the dial to fail", |event| match event {
            Event::Unreachable { address, .. } => Some(address),
            Event::Connected { .. } => panic!("connected, and not over Tailscale"),
            _ => None,
        });
        assert_eq!(missed, address);
    }
    outside.transport.stop();
    other.transport.stop();
}

/// A computer that is far away knows no other port than the one it was told, so it stays through every stop, though others
/// start meanwhile. What is dialed there reaches the start that listens now.
pub fn one_that_starts_again_listens_on_the_port_it_had(mut join: impl FnMut() -> Joined) {
    let (mut again, mut dialer) = (start(join()), start(join()));
    let port = again.port;
    let mut others = Vec::new();

    for stops_first in [true, false, true] {
        // The connection has still to end on this side when it starts again.
        dialer.transport.connect(loopback(port));
        wait_to_connect(&again.ears);
        let connection = wait_to_connect(&dialer.ears).connection;
        if stops_first {
            again.transport.stop();
            others.push(start(join()));
        }

        let (sink, ears) = ears();
        let started = again.transport.start(ports(), Callers::Everyone, sink);

        assert_eq!(started, Ok(port));
        again.ears = ears;
        wait_to_close(&dialer.ears, connection);
    }
    dialer.transport.connect(loopback(port));
    wait_to_connect(&again.ears);
    wait_to_connect(&dialer.ears);
    for other in &mut others {
        assert_ne!(other.port, port);
        other.transport.stop();
    }
    again.transport.stop();
    dialer.transport.stop();
}

pub fn stopping_what_never_started_does_nothing(mut join: impl FnMut() -> Joined) {
    let mut transport = join().transport;
    transport.stop();
    transport.stop();
}

pub fn stopping_twice_does_nothing(mut join: impl FnMut() -> Joined) {
    let mut computer = start(join());
    computer.transport.stop();
    computer.transport.stop();
}

struct Started {
    transport: Box<dyn Transport>,
    fingerprint: Fingerprint,
    port: PortNumber,
    ears: Receiver<Event>,
}

fn start(joined: Joined) -> Started {
    start_for(Callers::Everyone, joined)
}

fn start_for(callers: Callers, joined: Joined) -> Started {
    let Joined {
        mut transport,
        fingerprint,
    } = joined;
    let (sink, ears) = ears();
    let port = transport
        .start(ports(), callers, sink)
        .expect("a port in the range is free");
    Started {
        transport,
        fingerprint,
        port,
        ears,
    }
}

fn loopback(port: PortNumber) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port.get()))
}

/// What one computer heard when a handshake ended.
struct Handshake {
    connection: ConnectionId,
    peer: Peer,
    direction: Direction,
    address: SocketAddr,
}

/// Waits for a handshake to end, whichever side dialed.
fn wait_to_connect(ears: &Receiver<Event>) -> Handshake {
    wait_for(ears, "a handshake to end", |event| match event {
        Event::Connected {
            connection,
            peer,
            direction,
            address,
        } => Some(Handshake {
            connection,
            peer,
            direction,
            address,
        }),
        _ => None,
    })
}

/// Waits for the next message that arrives on `connection`.
fn wait_to_receive(ears: &Receiver<Event>, connection: ConnectionId) -> Message {
    wait_for(ears, "a message to arrive", |event| match event {
        Event::Received {
            connection: on,
            message,
        } if on == connection => Some(message),
        _ => None,
    })
}

fn wait_to_close(ears: &Receiver<Event>, connection: ConnectionId) {
    wait_for(ears, "the connection to close", |event| match event {
        Event::Closed { connection: closed } if closed == connection => Some(()),
        _ => None,
    });
}

/// Runs a check with the two computers and the id each gives their shared connection. Each takes the clipboards of the
/// other.
fn with_connection(
    join: impl FnMut() -> Joined,
    check: impl FnOnce(&mut Started, ConnectionId, &mut Started, ConnectionId),
) {
    with_strangers(join, |dialer, on_dialer, listener, on_listener| {
        dialer.transport.set_pairing(on_dialer, Pairing::OnDesk);
        listener.transport.set_pairing(on_listener, Pairing::OnDesk);
        check(dialer, on_dialer, listener, on_listener);
    });
}

/// As `with_connection`, but neither takes the clipboards of the other yet.
fn with_strangers(
    mut join: impl FnMut() -> Joined,
    check: impl FnOnce(&mut Started, ConnectionId, &mut Started, ConnectionId),
) {
    let (mut dialer, mut listener) = (start(join()), start(join()));
    dialer.transport.connect(loopback(listener.port));
    let on_dialer = wait_to_connect(&dialer.ears).connection;
    let on_listener = wait_to_connect(&listener.ears).connection;
    check(&mut dialer, on_dialer, &mut listener, on_listener);
    listener.transport.stop();
    dialer.transport.stop();
}

fn next_clipboard(ears: &Receiver<Event>) -> (ConnectionId, Copied) {
    wait_for(ears, "a clipboard to arrive", |event| match event {
        Event::ClipboardReceived { connection, copied } => Some((connection, copied)),
        _ => None,
    })
}

fn check_clipboards(join: impl FnMut() -> Joined, sent: &[Copied]) {
    with_connection(join, |from, on_dialer, to, on_listener| {
        for copied in sent {
            from.transport.send_clipboard(on_dialer, copied.clone());
        }
        for expected in sent {
            let (on, heard) = next_clipboard(&to.ears);
            assert_eq!(on, on_listener);
            assert_eq!(&heard, expected);
        }
    });
}

pub fn a_clipboard_arrives_on_the_other_end(join: impl FnMut() -> Joined) {
    check_clipboards(join, &[Copied::from_text("hi")]);
}

pub fn a_clipboard_at_the_limit_arrives_whole(join: impl FnMut() -> Joined) {
    check_clipboards(join, &[Copied::from_text("x".repeat(CLIPBOARD_LIMIT))]);
}

pub fn a_picture_arrives_whole(join: impl FnMut() -> Joined) {
    check_clipboards(join, &[picture(3 * CLIPBOARD_LIMIT)]);
}

/// A picture of this many bytes, no two stretches of it alike.
fn picture(bytes: usize) -> Copied {
    let mut png = png(1, 1);
    png.extend((0_u32..).flat_map(u32::to_le_bytes).take(bytes - png.len()));
    Copied::from_png(png).expect("it starts as a PNG does")
}

pub fn the_newest_clipboard_arrives_and_none_older_after_it(join: impl FnMut() -> Joined) {
    with_connection(join, |from, on_dialer, to, on_listener| {
        let mut sent = vec![picture(8 * CLIPBOARD_LIMIT)];
        sent.extend(["one", "two", "three"].map(Copied::from_text));
        for copied in &sent {
            from.transport.send_clipboard(on_dialer, copied.clone());
        }
        let mut left = sent.iter();
        loop {
            let (on, heard) = next_clipboard(&to.ears);
            assert_eq!(on, on_listener);
            assert!(
                left.any(|copied| *copied == heard),
                "none is told twice or after a newer one"
            );
            if Some(&heard) == sent.last() {
                break;
            }
        }
    });
}

pub fn a_clipboard_too_big_arrives_as_its_size(join: impl FnMut() -> Joined) {
    check_clipboards(
        join,
        &[Copied::TooBig {
            bytes: CLIPBOARD_LIMIT as u64 + 1,
        }],
    );
}

pub fn a_clipboard_does_not_hold_up_messages(join: impl FnMut() -> Joined) {
    with_connection(join, |dialer, on_dialer, listener, on_listener| {
        let copied = Copied::from_text("x".repeat(CLIPBOARD_LIMIT));
        listener
            .transport
            .send_clipboard(on_listener, copied.clone());
        listener.transport.send(on_listener, Message::Leave);

        let next = || {
            wait_for(
                &dialer.ears,
                "a message or clipboard",
                |event| match event {
                    Event::ClipboardReceived { .. } | Event::Received { .. } => Some(event),
                    _ => None,
                },
            )
        };
        let heard = [next(), next()];
        assert!(heard.contains(&Event::ClipboardReceived {
            connection: on_dialer,
            copied
        }));
        assert!(heard.contains(&Event::Received {
            connection: on_dialer,
            message: Message::Leave
        }));
    });
}

pub fn a_clipboard_to_a_closed_connection_is_dropped(join: impl FnMut() -> Joined) {
    with_connection(join, |from, closed, to, on_listener| {
        from.transport.close(closed);
        wait_to_close(&from.ears, closed);
        wait_to_close(&to.ears, on_listener);

        from.transport.connect(loopback(to.port));
        let fresh = wait_to_connect(&from.ears).connection;
        let other = wait_to_connect(&to.ears).connection;
        to.transport.set_pairing(other, Pairing::OnDesk);
        from.transport
            .send_clipboard(closed, Copied::from_text("old"));
        let expected = Copied::from_text("new");
        from.transport.send_clipboard(fresh, expected.clone());
        assert_eq!(next_clipboard(&to.ears), (other, expected));
    });
}

/// Trades messages both ways for a while, as a clipboard sent before would have come by then. Fails when one is told.
fn no_clipboard_comes(
    from: &mut Started,
    on_from: ConnectionId,
    to: &mut Started,
    on_to: ConnectionId,
) {
    for number in 0..50 {
        from.transport.send(on_from, Message::Probe(number));
        let heard = wait_for(
            &to.ears,
            "a message, and no clipboard",
            |event| match event {
                Event::Received { message, .. } => Some(message),
                Event::ClipboardReceived { .. } => panic!("a clipboard was told that is not taken"),
                _ => None,
            },
        );
        assert_eq!(heard, Message::Probe(number));
        to.transport.send(on_to, Message::Probe(number));
        assert_eq!(wait_to_receive(&from.ears, on_from), Message::Probe(number));
    }
}

/// Of those copied meanwhile only the newest is worth anything, as ever.
pub fn a_clipboard_waits_until_the_other_end_takes_it(join: impl FnMut() -> Joined) {
    with_strangers(join, |from, on_from, to, on_to| {
        for text in ["old", "new"] {
            from.transport
                .send_clipboard(on_from, Copied::from_text(text));
        }
        no_clipboard_comes(from, on_from, to, on_to);

        to.transport.set_pairing(on_to, Pairing::OnDesk);

        assert_eq!(next_clipboard(&to.ears), (on_to, Copied::from_text("new")));
    });
}

pub fn computers_paired_elsewhere_exchange_messages_without_sharing_clipboards(
    join: impl FnMut() -> Joined,
) {
    with_strangers(join, |from, on_from, to, on_to| {
        from.transport.set_pairing(on_from, Pairing::Elsewhere);
        to.transport.set_pairing(on_to, Pairing::Elsewhere);
        from.transport
            .send_clipboard(on_from, Copied::from_text("kept on the desk"));
        no_clipboard_comes(from, on_from, to, on_to);
    });
}

pub fn no_clipboard_comes_once_they_are_refused_again(join: impl FnMut() -> Joined) {
    with_connection(join, |from, on_from, to, on_to| {
        from.transport
            .send_clipboard(on_from, Copied::from_text("one"));
        assert_eq!(next_clipboard(&to.ears), (on_to, Copied::from_text("one")));

        to.transport.set_pairing(on_to, Pairing::Unpaired);
        from.transport
            .send_clipboard(on_from, picture(3 * CLIPBOARD_LIMIT));

        no_clipboard_comes(from, on_from, to, on_to);
    });
}

pub fn taking_clipboards_of_a_connection_it_does_not_know_does_nothing(
    join: impl FnMut() -> Joined,
) {
    with_connection(join, |from, on_from, to, on_to| {
        let unknown = ConnectionId::new(u64::MAX);
        to.transport.set_pairing(unknown, Pairing::Unpaired);
        to.transport.set_pairing(unknown, Pairing::OnDesk);

        from.transport
            .send_clipboard(on_from, Copied::from_text("hi"));

        assert_eq!(next_clipboard(&to.ears), (on_to, Copied::from_text("hi")));
    });
}
