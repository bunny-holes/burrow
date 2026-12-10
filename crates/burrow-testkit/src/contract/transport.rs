//! The Transport contract. A started adapter listens on a port of its own and dials others; both ends of a
//! connection learn which fingerprint TLS proved at the other end and where it is. A computer that stops closes its
//! connections at once, and says nothing more itself. Stopping what never started, or stopping twice, does nothing.
//!
//! Each check takes `join`, which makes one new adapter, not started, with the fingerprint it will prove.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::mpsc::Receiver;

use burrow_app::port::transport::{ConnectionId, Event, KeyExchange, Peer, Transport};
use burrow_domain::{Fingerprint, PortNumber, PortRange};

use super::{ears, wait_for};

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

    let (_, seen_by_listener, from) = wait_to_connect(&listener.ears);
    assert_eq!(seen_by_listener.fingerprint, dialer.fingerprint);
    assert_eq!(from, loopback(dialer.port));
    let (_, seen_by_dialer, to) = wait_to_connect(&dialer.ears);
    assert_eq!(seen_by_dialer.fingerprint, listener.fingerprint);
    assert_eq!(to, address);
    listener.transport.stop();
    dialer.transport.stop();
}

pub fn the_keys_are_agreed_post_quantum(mut join: impl FnMut() -> Joined) {
    let (mut listener, mut dialer) = (start(join()), start(join()));

    dialer.transport.connect(loopback(listener.port));

    let (_, seen_by_listener, _) = wait_to_connect(&listener.ears);
    let (_, seen_by_dialer, _) = wait_to_connect(&dialer.ears);
    assert_eq!(seen_by_listener.key_exchange, KeyExchange::PostQuantum);
    assert_eq!(seen_by_dialer.key_exchange, KeyExchange::PostQuantum);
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
    let (connection, _, _) = wait_to_connect(&staying.ears);

    stopping.transport.stop();

    wait_for(
        &staying.ears,
        "the connection to close",
        |event| match event {
            Event::Closed { connection: closed } if closed == connection => Some(()),
            _ => None,
        },
    );
    assert!(
        stopping
            .ears
            .try_iter()
            .all(|event| !matches!(event, Event::Closed { .. })),
        "a computer that stopped says nothing more"
    );
    staying.transport.stop();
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
    let Joined {
        mut transport,
        fingerprint,
    } = joined;
    let (sink, ears) = ears();
    let port = transport
        .start(ports(), sink)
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

/// Waits for a handshake to end, whichever side dialed.
fn wait_to_connect(ears: &Receiver<Event>) -> (ConnectionId, Peer, SocketAddr) {
    wait_for(ears, "a handshake to end", |event| match event {
        Event::Connected {
            connection,
            peer,
            address,
        } => Some((connection, peer, address)),
        _ => None,
    })
}
