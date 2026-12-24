//! A `Transport` that runs in memory, so several computers run in one test.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::transport::{
    ConnectionId, Direction, Error, Event, KeyExchange, Message, Peer, Transport, WifiCheck,
};
use burrow_domain::{Copied, Fingerprint, PairingCode, PortNumber, PortRange};

use super::lock;

/// The network a set of `FakeTransport` share: which port each listens on, and the connections between them. A
/// computer is reached by port alone, at whatever address it was dialed.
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
    /// How many connections were ever made, so each has a pairing code of its own.
    links_made: u32,
}

struct Computer {
    fingerprint: Fingerprint,
    next_connection: u64,
    listening: Option<Listening>,
}

struct Listening {
    port: PortNumber,
    sink: Sink<Event>,
}

/// One connection, as each of its two ends numbers it.
struct Link {
    dialer: End,
    acceptor: End,
    for_dialer: Clipboards,
    for_acceptor: Clipboards,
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
    fn start(&mut self, ports: PortRange, sink: Sink<Event>) -> Result<PortNumber, Error> {
        self.stop();
        let mut network = lock(&self.network);
        let port = ports
            .numbers()
            .find(|port| !network.is_listened_on(*port))
            .ok_or(Error::NoFreePort(ports))?;
        network.computers[self.index].listening = Some(Listening { port, sink });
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
    }
}

impl Network {
    fn is_listened_on(&self, port: PortNumber) -> bool {
        self.computer_listening_on(port).is_some()
    }

    fn computer_listening_on(&self, port: PortNumber) -> Option<usize> {
        self.computers.iter().position(|computer| {
            computer
                .listening
                .as_ref()
                .is_some_and(|listening| listening.port == port)
        })
    }

    fn connect(&mut self, from: usize, address: SocketAddr) {
        let Some(dialing_port) = self.computers[from]
            .listening
            .as_ref()
            .map(|listening| listening.port)
        else {
            return;
        };
        let Some(to) =
            PortNumber::new(address.port()).and_then(|port| self.computer_listening_on(port))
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
        self.links.push(Link {
            dialer,
            acceptor,
            for_dialer: Clipboards::default(),
            for_acceptor: Clipboards::default(),
        });
        self.links_made += 1;
        let code = self.code(from, to);
        self.deliver(
            dialer.computer,
            Event::Connected {
                connection: dialer.connection,
                peer: self.peer(to, code),
                direction: Direction::Dialed,
                address,
            },
        );
        self.deliver(
            acceptor.computer,
            Event::Connected {
                connection: acceptor.connection,
                peer: self.peer(from, code),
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

    /// The same at both ends of a connection and another on the next one, like the real code; made from the two
    /// fingerprints and the connection's number, with no hashing, as nothing here needs to be hard to guess.
    fn code(&self, from: usize, to: usize) -> PairingCode {
        const BOUND: u32 = 1_000_000;
        let [a, b] = [from, to].map(|computer| self.computers[computer].fingerprint);
        let mut mixed = [0; 32];
        for (byte, (a, b)) in mixed.iter_mut().zip(a.as_bytes().iter().zip(b.as_bytes())) {
            *byte = a ^ b;
        }
        let [first, second, third, fourth, ..] = mixed;
        let number = (u32::from_be_bytes([first, second, third, fourth]) % BOUND
            + self.links_made % BOUND)
            % BOUND;
        mixed[..4].copy_from_slice(&number.to_be_bytes());
        PairingCode::from_digest(&mixed)
    }

    fn deliver(&self, computer: usize, event: Event) {
        if let Some(listening) = &self.computers[computer].listening {
            listening.sink.send(event);
        }
    }
}
