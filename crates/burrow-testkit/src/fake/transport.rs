//! A `Transport` that runs in memory, so several computers run in one test.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::transport::{
    Callers, ConnectionId, Direction, Error, Event, KeyExchange, Message, Peer, Transport, Typed,
    Verdict, WifiCheck,
};
use burrow_domain::{Copied, Fingerprint, PairingCode, PortNumber, PortRange, is_of_tailscale};

use super::lock;

/// The network a set of `FakeTransport` share: which port each listens on, and the connections between them. A
/// computer is reached by port alone, at whatever address it was dialed: dialed at one of Tailscale's, the connection
/// goes over Tailscale for both ends.
#[derive(Clone, Default)]
pub struct Wire {
    network: Arc<Mutex<Network>>,
}

impl Wire {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells both ends of every connection that stands that its round trip took `round_trip`, from the calling thread.
    /// The fake has no clock, so the test decides when a round trip is measured.
    pub fn measure(&self, round_trip: Duration) {
        let network = lock(&self.network);
        for link in &network.links {
            for end in [link.dialer, link.acceptor] {
                network.deliver(
                    end.computer,
                    Event::RoundTrip {
                        connection: end.connection,
                        round_trip,
                    },
                );
            }
        }
    }

    /// Another computer on this wire, not started, that proves `fingerprint` to the computers it connects to.
    pub fn join(&self, fingerprint: Fingerprint) -> FakeTransport {
        let mut network = lock(&self.network);
        let index = network.computers.len();
        network.computers.push(Computer {
            fingerprint,
            next_connection: 0,
            port: None,
            listening: None,
        });
        FakeTransport {
            network: Arc::clone(&self.network),
            index,
            over_wifi: false,
        }
    }
}

/// A `Transport` on a `Wire`. Events go to the sink from the thread that called the method that caused them.
pub struct FakeTransport {
    network: Arc<Mutex<Network>>,
    index: usize,
    over_wifi: bool,
}

/// Every computer that ever joined, by the index `join` gave it, and the connections standing between them.
#[derive(Default)]
struct Network {
    computers: Vec<Computer>,
    links: Vec<Link>,
    /// How many pairing codes were ever made up, so each is another one.
    codes_made: u32,
}

struct Computer {
    fingerprint: Fingerprint,
    next_connection: u64,
    /// The one it listens on, or did last. It is no other computer's until this one is dropped.
    port: Option<PortNumber>,
    listening: Option<Listening>,
}

impl Computer {
    fn listens_on(&self) -> Option<PortNumber> {
        self.port.filter(|_| self.listening.is_some())
    }
}

struct Listening {
    callers: Callers,
    sink: Sink<Event>,
}

/// One connection, as each of its two ends numbers it.
struct Link {
    dialer: End,
    acceptor: End,
    /// The code each end shows, the dialer's first.
    shown: [Shown; 2],
    for_dialer: Clipboards,
    for_acceptor: Clipboards,
}

/// The code one end of a connection shows for its user to type on the other.
struct Shown {
    by: End,
    to: End,
    code: PairingCode,
    /// Whether the end that shows it expects one to be typed.
    expected: bool,
    /// Typed on the other end and not checked yet, the oldest first.
    typed: VecDeque<PairingCode>,
}

impl Shown {
    fn new(by: End, to: End, code: PairingCode) -> Self {
        Self {
            by,
            to,
            code,
            expected: false,
            typed: VecDeque::new(),
        }
    }

    /// The verdict on the code typed first, when one is expected.
    fn check(&mut self) -> Option<Verdict> {
        if !self.expected {
            return None;
        }
        let typed = self.typed.pop_front()?;
        self.expected = false;
        Some(if typed == self.code {
            Verdict::Right
        } else {
            Verdict::Wrong
        })
    }
}

/// The clipboards on their way to one end of a connection.
#[derive(Default)]
struct Clipboards {
    /// Whether that end takes them.
    taken: bool,
    /// The newest one, until it does.
    waiting: Option<Copied>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct End {
    computer: usize,
    connection: ConnectionId,
}

impl Transport for FakeTransport {
    fn start(
        &mut self,
        ports: PortRange,
        callers: Callers,
        sink: Sink<Event>,
    ) -> Result<PortNumber, Error> {
        self.stop();
        let mut network = lock(&self.network);
        let had = network.computers[self.index].port;
        let port = had
            .filter(|port| ports.contains(*port))
            .or_else(|| ports.numbers().find(|port| !network.is_taken(*port)))
            .ok_or(Error::NoFreePort(ports))?;
        let computer = &mut network.computers[self.index];
        computer.port = Some(port);
        computer.listening = Some(Listening { callers, sink });
        Ok(port)
    }

    fn connect(&mut self, address: SocketAddr) {
        lock(&self.network).connect(self.index, address);
    }

    fn close(&mut self, connection: ConnectionId) {
        lock(&self.network).close(End {
            computer: self.index,
            connection,
        });
    }

    fn send(&mut self, connection: ConnectionId, message: Message) {
        self.deliver_to_other_end(connection, |connection| Event::Received {
            connection,
            message,
        });
    }

    fn check_code(&mut self, connection: ConnectionId, code: PairingCode) {
        let here = self.end(connection);
        lock(&self.network).on_code(
            |shown| shown.to == here,
            |shown| shown.typed.push_back(code),
        );
    }

    fn expect_code(&mut self, connection: ConnectionId) {
        let here = self.end(connection);
        lock(&self.network).on_code(|shown| shown.by == here, |shown| shown.expected = true);
    }

    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied) {
        let mut network = lock(&self.network);
        let Some(to) = network.other_end(self.end(connection)) else {
            return;
        };
        let Some(clipboards) = network.clipboards_for(to) else {
            return;
        };
        if clipboards.taken {
            network.deliver_clipboard(to, copied);
        } else {
            clipboards.waiting = Some(copied);
        }
    }

    fn take_clipboards(&mut self, connection: ConnectionId) {
        let here = self.end(connection);
        let mut network = lock(&self.network);
        let Some(clipboards) = network.clipboards_for(here) else {
            return;
        };
        clipboards.taken = true;
        if let Some(copied) = clipboards.waiting.take() {
            network.deliver_clipboard(here, copied);
        }
    }

    fn refuse_clipboards(&mut self, connection: ConnectionId) {
        let here = self.end(connection);
        if let Some(clipboards) = lock(&self.network).clipboards_for(here) {
            clipboards.taken = false;
        }
    }

    /// Answers on the calling thread: every connection asked about that stands goes over Wi-Fi when this computer was
    /// made `over_wifi`, and none does otherwise.
    fn check_wifi(&mut self, check: WifiCheck, connections: Vec<ConnectionId>) {
        let network = lock(&self.network);
        let over_wifi = connections
            .into_iter()
            .filter(|&connection| {
                self.over_wifi
                    && network
                        .other_end(End {
                            computer: self.index,
                            connection,
                        })
                        .is_some()
            })
            .collect();
        network.deliver(self.index, Event::WifiChecked { check, over_wifi });
    }

    fn stop(&mut self) {
        lock(&self.network).stop(self.index);
    }
}

impl FakeTransport {
    /// Every connection of this computer goes over Wi-Fi, as `check_wifi` says.
    #[must_use]
    pub fn over_wifi(mut self) -> Self {
        self.over_wifi = true;
        self
    }

    fn end(&self, connection: ConnectionId) -> End {
        End {
            computer: self.index,
            connection,
        }
    }

    fn deliver_to_other_end(
        &self,
        connection: ConnectionId,
        event: impl FnOnce(ConnectionId) -> Event,
    ) {
        let network = lock(&self.network);
        if let Some(other) = network.other_end(End {
            computer: self.index,
            connection,
        }) {
            network.deliver(other.computer, event(other.connection));
        }
    }
}

impl Drop for FakeTransport {
    fn drop(&mut self) {
        self.stop();
        lock(&self.network).computers[self.index].port = None;
    }
}

impl Network {
    fn is_taken(&self, port: PortNumber) -> bool {
        self.computers
            .iter()
            .any(|computer| computer.port == Some(port))
    }

    fn computer_listening_on(&self, port: PortNumber) -> Option<usize> {
        self.computers
            .iter()
            .position(|computer| computer.listens_on() == Some(port))
    }

    fn connect(&mut self, from: usize, address: SocketAddr) {
        let Some(dialing_port) = self.computers[from].listens_on() else {
            return;
        };
        let hears = |computer: usize| {
            let listening = self.computers[computer].listening.as_ref();
            is_of_tailscale(address.ip())
                || listening.is_some_and(|listening| listening.callers == Callers::Everyone)
        };
        let Some(to) = PortNumber::new(address.port())
            .and_then(|port| self.computer_listening_on(port))
            .filter(|&to| hears(from) && hears(to))
        else {
            self.deliver(
                from,
                Event::Unreachable {
                    address,
                    reason: "nobody listens there".into(),
                },
            );
            return;
        };
        let dialer = self.new_end(from);
        let acceptor = self.new_end(to);
        let shown = [
            Shown::new(dialer, acceptor, self.fresh_code()),
            Shown::new(acceptor, dialer, self.fresh_code()),
        ];
        let [dialer_shows, acceptor_shows] = [shown[0].code, shown[1].code];
        self.links.push(Link {
            dialer,
            acceptor,
            shown,
            for_dialer: Clipboards::default(),
            for_acceptor: Clipboards::default(),
        });
        self.deliver(
            dialer.computer,
            Event::Connected {
                connection: dialer.connection,
                peer: self.peer(to, dialer_shows),
                direction: Direction::Dialed,
                address,
            },
        );
        self.deliver(
            acceptor.computer,
            Event::Connected {
                connection: acceptor.connection,
                peer: self.peer(from, acceptor_shows),
                direction: Direction::Accepted,
                address: SocketAddr::new(address.ip(), dialing_port.get()),
            },
        );
    }

    fn close(&mut self, end: End) {
        let Some(at) = self
            .links
            .iter()
            .position(|link| link.dialer == end || link.acceptor == end)
        else {
            return;
        };
        let link = self.links.remove(at);
        self.close_both_ends(&link);
    }

    fn other_end(&self, from: End) -> Option<End> {
        self.links.iter().find_map(|link| {
            if link.dialer == from {
                Some(link.acceptor)
            } else if link.acceptor == from {
                Some(link.dialer)
            } else {
                None
            }
        })
    }

    fn clipboards_for(&mut self, end: End) -> Option<&mut Clipboards> {
        self.links.iter_mut().find_map(|link| {
            if link.dialer == end {
                Some(&mut link.for_dialer)
            } else if link.acceptor == end {
                Some(&mut link.for_acceptor)
            } else {
                None
            }
        })
    }

    fn deliver_clipboard(&self, to: End, copied: Copied) {
        self.deliver(
            to.computer,
            Event::ClipboardReceived {
                connection: to.connection,
                copied,
            },
        );
    }

    fn stop(&mut self, computer: usize) {
        // First, so that this computer hears nothing of the closes it causes.
        if self.computers[computer].listening.take().is_none() {
            return;
        }
        let links = std::mem::take(&mut self.links);
        for link in links {
            if link.dialer.computer == computer || link.acceptor.computer == computer {
                self.close_both_ends(&link);
            } else {
                self.links.push(link);
            }
        }
    }

    /// A computer that stopped has no sink, so it hears nothing.
    fn close_both_ends(&self, link: &Link) {
        for end in [link.dialer, link.acceptor] {
            self.deliver(
                end.computer,
                Event::Closed {
                    connection: end.connection,
                },
            );
        }
    }

    fn new_end(&mut self, computer: usize) -> End {
        let next = &mut self.computers[computer].next_connection;
        let connection = ConnectionId::new(*next);
        *next += 1;
        End {
            computer,
            connection,
        }
    }

    fn peer(&self, computer: usize, code: PairingCode) -> Peer {
        Peer {
            fingerprint: self.computers[computer].fingerprint,
            key_exchange: KeyExchange::PostQuantum,
            code,
        }
    }

    /// Changes what one end shows, or what was typed for it, and tells both ends the verdict that comes of it.
    fn on_code(&mut self, of: impl Fn(&Shown) -> bool, change: impl FnOnce(&mut Shown)) {
        let shown = self.links.iter_mut().flat_map(|link| &mut link.shown);
        let Some(shown) = shown.into_iter().find(|shown| of(shown)) else {
            return;
        };
        change(shown);
        let Some(verdict) = shown.check() else {
            return;
        };
        // The end that shows the code hears it first.
        for (end, typed) in [(shown.by, Typed::There), (shown.to, Typed::Here)] {
            self.deliver(
                end.computer,
                Event::CodeChecked {
                    connection: end.connection,
                    typed,
                    verdict,
                },
            );
        }
    }

    /// Another code each time, for each end of each connection, like the real one; counted up, as nothing here needs to be
    /// hard to guess.
    fn fresh_code(&mut self) -> PairingCode {
        self.codes_made += 1;
        PairingCode::from_random((482_000 + self.codes_made).to_be_bytes())
    }

    fn deliver(&self, computer: usize, event: Event) {
        if let Some(listening) = &self.computers[computer].listening {
            listening.sink.send(event);
        }
    }
}
