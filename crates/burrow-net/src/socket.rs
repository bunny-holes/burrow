use std::io::{self, ErrorKind, IoSliceMut};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};

use burrow_app::port::transport::{self, Callers};
use burrow_domain::{PortNumber, PortRange, is_of_tailscale};
use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, Runtime as _, TokioRuntime, UdpPoller};
use socket2::{Domain, Protocol, Socket, Type};

use crate::quic::canonical;

/// The socket that one endpoint of QUIC listens on and dials from, and whom that endpoint hears.
///
/// Whoever is not to be heard is dropped here, before QUIC sees what they sent. QUIC answers some packets by itself, such
/// as one of a version it does not know, and an endpoint that was closed still does. So it would tell anybody who asks
/// that something listens here.
///
/// The socket is handed on from one endpoint to the next, so that the port stays.
#[derive(Debug)]
pub(crate) struct Listening {
    socket: Arc<dyn AsyncUdpSocket>,
    port: PortNumber,
    hears: Mutex<Hears>,
}

/// What an endpoint gets of what comes on its socket.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hears {
    From(Callers),
    /// It stopped. What comes is read and dropped, so that the next endpoint does not find it.
    Nobody,
    /// It does not read the socket any more: the next endpoint does, or reading failed.
    NoMore,
}

impl Hears {
    /// Whoever makes an address of Tailscale's up hears nothing either: the answer goes to Tailscale.
    fn includes(self, address: IpAddr) -> bool {
        match self {
            Self::From(Callers::Everyone) => true,
            Self::From(Callers::OverTailscale) => is_of_tailscale(address),
            Self::Nobody | Self::NoMore => false,
        }
    }
}

impl Listening {
    /// Listens for `callers` on the first free port of `ports`. Called from inside the runtime, which tells when something
    /// came.
    pub(crate) fn begin(ports: PortRange, callers: Callers) -> Result<Arc<Self>, transport::Error> {
        let (socket, port) = listen(ports)?;
        let socket = TokioRuntime
            .wrap_udp_socket(socket)
            .map_err(|error| transport::Error::Failed(error.to_string()))?;
        Ok(Self::on(socket, port, callers))
    }

    fn on(socket: Arc<dyn AsyncUdpSocket>, port: PortNumber, callers: Callers) -> Arc<Self> {
        Arc::new(Self {
            socket,
            port,
            hears: Mutex::new(Hears::From(callers)),
        })
    }

    pub(crate) fn port(&self) -> PortNumber {
        self.port
    }

    /// Its endpoint stopped: from now on nobody is heard. It still sends, as its closes have to go out.
    pub(crate) fn stop(&self) {
        let mut hears = self.hears();
        if *hears != Hears::NoMore {
            *hears = Hears::Nobody;
        }
    }

    /// The same socket for the next endpoint, which hears `callers`. None once reading it failed.
    pub(crate) fn hand_on(&self, callers: Callers) -> Option<Arc<Self>> {
        let mut hears = self.hears();
        if *hears == Hears::NoMore {
            return None;
        }
        *hears = Hears::NoMore;
        Some(Self::on(Arc::clone(&self.socket), self.port, callers))
    }

    // A poisoned lock still holds what it held.
    fn hears(&self) -> MutexGuard<'_, Hears> {
        self.hears.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AsyncUdpSocket for Listening {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Arc::clone(&self.socket).create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        self.socket.try_send(transmit)
    }

    /// What is dropped is handed over empty, which QUIC passes over. So a flood of it still counts against what QUIC reads
    /// in one go, and holds nothing else up.
    fn poll_recv(
        &self,
        cx: &mut Context<'_>,
        bufs: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        // Held while the socket is read. It wakes only the last who asked, which must never be this endpoint once the
        // socket was handed on.
        let mut hears = self.hears();
        if *hears == Hears::NoMore {
            return Poll::Pending;
        }
        let received = match ready!(self.socket.poll_recv(cx, bufs, meta)) {
            Ok(received) => received,
            Err(error) => {
                // QUIC reads on after this one, and gives the endpoint up after any other.
                if error.kind() != ErrorKind::ConnectionReset {
                    *hears = Hears::NoMore;
                }
                return Poll::Ready(Err(error));
            }
        };
        for one in &mut meta[..received] {
            if !hears.includes(canonical(one.addr).ip()) {
                one.len = 0;
            }
        }
        Poll::Ready(Ok(received))
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    fn max_transmit_segments(&self) -> usize {
        self.socket.max_transmit_segments()
    }

    fn max_receive_segments(&self) -> usize {
        self.socket.max_receive_segments()
    }

    fn may_fragment(&self) -> bool {
        self.socket.may_fragment()
    }
}

/// Binds the first free port of `ports`, on IPv6 and IPv4 at once (`PLAN.md` §4).
fn listen(ports: PortRange) -> Result<(UdpSocket, PortNumber), transport::Error> {
    let found = match first_free(ports, Domain::IPV6) {
        Err(Refused::NoSocket(error)) => {
            tracing::warn!("this computer has no IPv6, so it listens on IPv4 only: {error}");
            first_free(ports, Domain::IPV4)
        }
        other => other,
    };
    found.map_err(|refused| match refused {
        Refused::Taken => transport::Error::NoFreePort(ports),
        Refused::NoSocket(error) | Refused::Failed(error) => {
            transport::Error::Failed(error.to_string())
        }
    })
}

enum Refused {
    /// Another program holds the port.
    Taken,
    /// The OS makes no socket of this family.
    NoSocket(io::Error),
    Failed(io::Error),
}

fn first_free(ports: PortRange, domain: Domain) -> Result<(UdpSocket, PortNumber), Refused> {
    for port in ports.numbers() {
        match bind(domain, port) {
            Ok(socket) => return Ok((socket, port)),
            Err(Refused::Taken) => {}
            Err(other) => return Err(other),
        }
    }
    Err(Refused::Taken)
}

fn bind(domain: Domain, port: PortNumber) -> Result<UdpSocket, Refused> {
    let socket =
        Socket::new(domain, Type::DGRAM, Some(Protocol::UDP)).map_err(Refused::NoSocket)?;
    let any = if domain == Domain::IPV6 {
        // Off, so the one socket takes IPv4 too, as IPv4-mapped addresses.
        socket.set_only_v6(false).map_err(Refused::Failed)?;
        IpAddr::V6(Ipv6Addr::UNSPECIFIED)
    } else {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    };
    socket
        .bind(&SocketAddr::new(any, port.get()).into())
        .map_err(|error| match error.kind() {
            // Windows answers a port that Hyper-V and the like have reserved with a refusal of access.
            ErrorKind::AddrInUse | ErrorKind::PermissionDenied => Refused::Taken,
            _ => Refused::Failed(error),
        })?;
    Ok(socket.into())
}

#[cfg(test)]
mod tests {
    use std::task::Waker;

    use super::*;

    /// A socket on which five bytes came from each of these addresses, or which fails.
    #[derive(Debug)]
    struct Socket(Result<Vec<SocketAddr>, ErrorKind>);

    impl AsyncUdpSocket for Socket {
        fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
            unreachable!("nothing is sent here")
        }

        fn try_send(&self, _: &Transmit) -> io::Result<()> {
            unreachable!("nothing is sent here")
        }

        fn poll_recv(
            &self,
            _: &mut Context<'_>,
            _: &mut [IoSliceMut<'_>],
            meta: &mut [RecvMeta],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(match &self.0 {
                Ok(from) => {
                    for (one, addr) in meta.iter_mut().zip(from) {
                        (one.addr, one.len, one.stride) = (*addr, 5, 5);
                    }
                    Ok(from.len())
                }
                Err(kind) => Err((*kind).into()),
            })
        }

        fn local_addr(&self) -> io::Result<SocketAddr> {
            unreachable!("nobody asks")
        }
    }

    const ADDRESSES: [&str; 5] = [
        "100.64.0.7:24800",
        "192.168.0.7:24800",
        "[fd7a:115c:a1e0::7]:24800",
        // As the dual-stack socket writes IPv4 addresses.
        "[::ffff:100.64.0.7]:24800",
        "[::ffff:192.168.0.7]:24800",
    ];

    fn listening(callers: Callers, socket: Socket) -> Arc<Listening> {
        let port = PortNumber::new(24800).expect("not 0");
        Listening::on(Arc::new(socket), port, callers)
    }

    fn heard_from_each(callers: Callers) -> Arc<Listening> {
        let from = ADDRESSES.map(|address| address.parse().expect("a test address"));
        listening(callers, Socket(Ok(from.to_vec())))
    }

    fn read(listening: &Listening, meta: &mut [RecvMeta]) -> Poll<io::Result<usize>> {
        listening.poll_recv(&mut Context::from_waker(Waker::noop()), &mut [], meta)
    }

    /// How many bytes QUIC gets from each address. None when it does not read the socket.
    fn hears(listening: &Listening) -> Option<[usize; ADDRESSES.len()]> {
        let mut meta = [RecvMeta::default(); ADDRESSES.len()];
        match read(listening, &mut meta) {
            Poll::Pending => None,
            Poll::Ready(count) => {
                assert_eq!(count.expect("it reads"), ADDRESSES.len());
                Some(meta.map(|one| one.len))
            }
        }
    }

    #[test]
    fn only_who_sends_from_tailscale_is_heard_outside_of_every_place() {
        let outside = heard_from_each(Callers::OverTailscale);
        assert_eq!(hears(&outside), Some([5, 0, 5, 5, 0]));
        assert_eq!(hears(&heard_from_each(Callers::Everyone)), Some([5; 5]));
    }

    #[test]
    fn one_that_stopped_drops_what_comes_until_the_next_reads_the_socket() {
        let stopped = heard_from_each(Callers::Everyone);
        stopped.stop();
        assert_eq!(hears(&stopped), Some([0; 5]));

        let next = stopped.hand_on(Callers::Everyone).expect("it is there");

        assert_eq!(hears(&stopped), None, "it would take what is for the next");
        stopped.stop();
        assert_eq!(hears(&stopped), None);
        assert_eq!(hears(&next), Some([5; 5]));
        assert_eq!(next.port(), stopped.port());
        assert!(stopped.hand_on(Callers::Everyone).is_none(), "it has none");
    }

    #[test]
    fn a_socket_that_failed_is_not_handed_on() {
        let after = |kind| {
            let listening = listening(Callers::Everyone, Socket(Err(kind)));
            let read = read(&listening, &mut []);
            assert!(matches!(read, Poll::Ready(Err(error)) if error.kind() == kind));
            listening.stop();
            listening.hand_on(Callers::Everyone)
        };
        assert!(after(ErrorKind::NetworkDown).is_none());
        // Windows says so of a port nobody listens on, and reads on.
        assert!(after(ErrorKind::ConnectionReset).is_some());
    }
}
