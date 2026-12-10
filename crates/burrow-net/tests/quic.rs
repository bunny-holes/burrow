//! What the QUIC adapter does that the Transport contract does not ask of every adapter: the IPv6 side of its one
//! socket, and the ports other programs hold. They need UDP sockets, so CI runs them with the ignored tests.

use std::net::{Ipv6Addr, SocketAddr};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::transport::{Error, Event, Transport};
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

fn wait_to_connect(ears: &Receiver<Event>) {
    loop {
        match ears.recv_timeout(PATIENCE) {
            Ok(Event::Connected { .. }) => return,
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
        .start(ports, listener_sink)
        .expect("a port in the range is free");
    dialer
        .start(ports, dialer_sink)
        .expect("a port in the range is free");

    dialer.connect(SocketAddr::from((Ipv6Addr::LOCALHOST, port.get())));

    wait_to_connect(&listener_ears);
    wait_to_connect(&dialer_ears);
    listener.stop();
    dialer.stop();
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_port_another_program_holds_is_skipped() {
    let (_held, held) = hold_a_port();
    let mut computer = transport();
    let (sink, _ears) = ears();

    let port = computer
        .start(range(held, held + 10), sink)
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

    let result = computer.start(only, sink);

    assert_eq!(result, Err(Error::NoFreePort(only)));
}
