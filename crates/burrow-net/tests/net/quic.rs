//! What the QUIC adapter does that the Transport contract does not ask of every adapter: the IPv6 side of its one
//! socket, and the ports other programs hold. They need UDP sockets, so CI runs them with the ignored tests.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::transport::{Callers, ConnectionId, Error, Event, Transport};
use burrow_domain::{PortNumber, PortRange};
use burrow_net::{Identity, QuicTransport};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::runtime::{Builder, Runtime};

/// Long enough for any machine CI runs on; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime starts")
    })
}

fn transport() -> QuicTransport {
    let identity = Identity::generate().expect("an identity is made");
    QuicTransport::new(identity, runtime().handle().clone())
}

fn range(first: u16, last: u16) -> PortRange {
    let number = |number| PortNumber::new(number).expect("a test port is not 0");
    PortRange::new(number(first), number(last)).expect("a test range does not run backwards")
}

fn ears() -> (Sink<Event>, Receiver<Event>) {
    let (sender, ears) = mpsc::channel();
    let sink = Sink::new(move |event| {
        // The test may have ended and dropped its ears; then nobody needs to hear.
        let _ = sender.send(event);
    });
    (sink, ears)
}

fn wait_to_connect(ears: &Receiver<Event>) -> ConnectionId {
    loop {
        match ears.recv_timeout(PATIENCE) {
            Ok(Event::Connected { connection, .. }) => return connection,
            Ok(_) => {}
            Err(error) => panic!("waited {PATIENCE:?} for a handshake to end: {error}"),
        }
    }
}

/// A dual-stack UDP socket like Burrow's own, held for the test, on a port the OS chose that leaves room for ten more
/// above it. Dual-stack because Windows lets a dual-stack bind share a port an IPv6-only socket holds.
fn hold_a_port() -> (Socket, u16) {
    loop {
        let socket =
            Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP)).expect("a UDP socket");
        socket
            .set_only_v6(false)
            .expect("the socket takes IPv4 too");
        socket
            .bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)).into())
            .expect("the OS gives a port");
        let port = socket
            .local_addr()
            .expect("a bound socket has an address")
            .as_socket()
            .expect("an IPv6 socket has an IP address")
            .port();
        if port <= u16::MAX - 10 {
            return (socket, port);
        }
    }
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_computer_can_be_dialed_over_ipv6() {
    let (mut listener, mut dialer) = (transport(), transport());
    let (listener_sink, listener_ears) = ears();
    let (dialer_sink, dialer_ears) = ears();
    let ports = range(47900, 47949);
    let port = listener
        .start(ports, Callers::Everyone, listener_sink)
        .expect("a port in the range is free");
    dialer
        .start(ports, Callers::Everyone, dialer_sink)
        .expect("a port in the range is free");

    dialer.connect(SocketAddr::from((Ipv6Addr::LOCALHOST, port.get())));

    wait_to_connect(&listener_ears);
    wait_to_connect(&dialer_ears);
    listener.stop();
    dialer.stop();
}

/// macOS gives its loopback interface, always the first, the link-local address `fe80::1`.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_computer_dialed_over_ipv6_link_local_stands_on_the_address_dialed() {
    use std::net::SocketAddrV6;

    let (mut listener, mut dialer) = (transport(), transport());
    let (listener_sink, listener_ears) = ears();
    let (dialer_sink, dialer_ears) = ears();
    let ports = range(47900, 47949);
    let port = listener
        .start(ports, Callers::Everyone, listener_sink)
        .expect("a port in the range is free");
    dialer
        .start(ports, Callers::Everyone, dialer_sink)
        .expect("a port in the range is free");
    let loopback = 1;
    let link_local = SocketAddr::from(SocketAddrV6::new(
        Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
        port.get(),
        0,
        loopback,
    ));

    dialer.connect(link_local);

    let stands_on = loop {
        match dialer_ears.recv_timeout(PATIENCE) {
            Ok(Event::Connected { address, .. }) => break address,
            Ok(_) => {}
            Err(error) => panic!("waited {PATIENCE:?} for a handshake to end: {error}"),
        }
    };
    assert_eq!(
        stands_on, link_local,
        "the interface stays with the address"
    );
    wait_to_connect(&listener_ears);
    listener.stop();
    dialer.stop();
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_dropped_transport_tells_the_other_computer_before_its_runtime_ends() {
    // Shorter than the quiet limit (5 s): hearing it sooner means the close itself arrived.
    const HEARD_BY: Duration = Duration::from_secs(3);
    let leaving_runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime starts");
    let mut listener = transport();
    let mut leaving = QuicTransport::new(
        Identity::generate().expect("an identity is made"),
        leaving_runtime.handle().clone(),
    );
    let (listener_sink, listener_ears) = ears();
    let (leaving_sink, leaving_ears) = ears();
    let ports = range(47900, 47949);
    let port = listener
        .start(ports, Callers::Everyone, listener_sink)
        .expect("a port in the range is free");
    leaving
        .start(ports, Callers::Everyone, leaving_sink)
        .expect("a port in the range is free");
    leaving.connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port.get())));
    wait_to_connect(&listener_ears);
    wait_to_connect(&leaving_ears);

    drop(leaving);
    leaving_runtime.shutdown_background();

    loop {
        match listener_ears.recv_timeout(HEARD_BY) {
            Ok(Event::Closed { .. }) => break,
            Ok(_) => {}
            Err(error) => panic!("no close was heard within {HEARD_BY:?}: {error}"),
        }
    }
    listener.stop();
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_port_another_program_holds_is_skipped() {
    let (_held, held) = hold_a_port();
    let mut computer = transport();
    let (sink, _ears) = ears();

    let port = computer
        .start(range(held, held + 10), Callers::Everyone, sink)
        .expect("one of the ten ports above the held one is free");

    assert_ne!(port.get(), held);
    computer.stop();
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_range_whose_every_port_is_held_has_no_free_port() {
    let (_held, held) = hold_a_port();
    let mut computer = transport();
    let (sink, _ears) = ears();
    let only = range(held, held);

    let result = computer.start(only, Callers::Everyone, sink);

    assert_eq!(result, Err(Error::NoFreePort(only)));
}

/// A QUIC packet of a version nobody has, as whoever looks for QUIC on a network sends it: a server names the versions it
/// has in its answer, without a connection.
fn of_no_version() -> Vec<u8> {
    let mut packet = vec![0xc0, 0x1a, 0x2a, 0x3a, 0x4a, 8];
    packet.extend([1; 8]);
    packet.push(8);
    packet.extend([2; 8]);
    packet.resize(1200, 0);
    packet
}

/// Whether a stranger on this computer gets an answer from the port.
fn is_answered(port: PortNumber) -> bool {
    let stranger = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("a socket");
    stranger
        .set_read_timeout(Some(Duration::from_millis(500)))
        .expect("a limit");
    stranger
        .send_to(&of_no_version(), (Ipv4Addr::LOCALHOST, port.get()))
        .expect("sent");
    stranger.recv(&mut [0; 1500]).is_ok()
}

/// The place it left is no better: what stood there closes, and nobody else hears a word.
#[test]
#[ignore = "needs UDP sockets on loopback"]
fn outside_of_every_place_nobody_learns_that_this_computer_listens() {
    let ports = range(47930, 47949);
    let mut computer = transport();
    let mut listen = |callers| {
        let (sink, _ears) = ears();
        let started = computer.start(ports, callers, sink);
        started.expect("a port is free")
    };

    let at_a_place = listen(Callers::Everyone);
    assert!(is_answered(at_a_place), "QUIC answers it by itself");
    let outside = listen(Callers::OverTailscale);
    assert!(!is_answered(outside));
    assert!(!is_answered(at_a_place));

    computer.stop();
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_computer_that_stopped_answers_nobody() {
    let mut computer = transport();
    let (sink, _ears) = ears();
    let port = computer
        .start(range(47930, 47949), Callers::Everyone, sink)
        .expect("a port is free");
    assert!(is_answered(port), "it listens");

    computer.stop();

    assert!(!is_answered(port));
}

/// What `connection` told about its round trip until `until`.
/// The next address of the computer waits behind one that does not answer (#144), so a dial ends well before the five
/// seconds after which a connection that stood is taken for gone.
#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_dial_nobody_answers_ends_before_a_connection_would_be_taken_for_gone() {
    // Held and never read, so what is sent there gets no answer of any kind.
    let (_silent, port) = hold_a_port();
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut dialer = transport();
    let (sink, ears) = ears();
    dialer
        .start(range(port + 1, port + 10), Callers::Everyone, sink)
        .expect("a port above the held one is free");

    let since = Instant::now();
    dialer.connect(address);

    match ears.recv_timeout(PATIENCE) {
        Ok(Event::Unreachable { address: at, .. }) => assert_eq!(at, address),
        other => panic!("nobody answers there, but this was heard: {other:?}"),
    }
    let took = since.elapsed();
    assert!(took < Duration::from_secs(4), "it took {took:?}");
}

fn round_trips_until(
    ears: &Receiver<Event>,
    connection: ConnectionId,
    until: Instant,
) -> Vec<Duration> {
    let mut told = Vec::new();
    while let Ok(event) = ears.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if let Event::RoundTrip {
            connection: on,
            round_trip,
        } = event
            && on == connection
        {
            told.push(round_trip);
        }
    }
    told
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_standing_connection_tells_its_round_trip_about_every_second() {
    // Three keep-alives fit, with room for a slow machine to miss one.
    const LISTENED_FOR: Duration = Duration::from_millis(3500);
    // A second and a half is longer than the interval between two round trips.
    const QUIET_FOR: Duration = Duration::from_millis(1500);
    let (mut listener, mut dialer) = (transport(), transport());
    let (listener_sink, listener_ears) = ears();
    let (dialer_sink, dialer_ears) = ears();
    let ports = range(47900, 47949);
    let port = listener
        .start(ports, Callers::Everyone, listener_sink)
        .expect("a port in the range is free");
    dialer
        .start(ports, Callers::Everyone, dialer_sink)
        .expect("a port in the range is free");
    dialer.connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port.get())));
    let heard_by_listener = wait_to_connect(&listener_ears);
    let heard_by_dialer = wait_to_connect(&dialer_ears);

    let until = Instant::now() + LISTENED_FOR;
    let by_listener = round_trips_until(&listener_ears, heard_by_listener, until);
    let by_dialer = round_trips_until(&dialer_ears, heard_by_dialer, until);

    for (end, told) in [("listener", &by_listener), ("dialer", &by_dialer)] {
        assert!(told.len() >= 2, "the {end} heard {told:?}");
        for round_trip in told {
            assert!(
                *round_trip > Duration::ZERO && *round_trip < Duration::from_secs(1),
                "the {end} heard {round_trip:?} on loopback"
            );
        }
    }

    dialer.close(heard_by_dialer);
    for (ears, connection) in [
        (&listener_ears, heard_by_listener),
        (&dialer_ears, heard_by_dialer),
    ] {
        loop {
            match ears.recv_timeout(PATIENCE) {
                Ok(Event::Closed { connection: closed }) if closed == connection => break,
                Ok(_) => {}
                Err(error) => panic!("waited {PATIENCE:?} for the close: {error}"),
            }
        }
    }
    let after = Instant::now() + QUIET_FOR;
    let late_for_listener = round_trips_until(&listener_ears, heard_by_listener, after);
    let late_for_dialer = round_trips_until(&dialer_ears, heard_by_dialer, after);
    assert!(
        late_for_listener.is_empty() && late_for_dialer.is_empty(),
        "heard {late_for_listener:?} and {late_for_dialer:?} after the close"
    );
    listener.stop();
    dialer.stop();
}
