use std::io::{self, ErrorKind, IoSliceMut};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};

use burrow_app::port::transport::{self, Callers};
use burrow_domain::{PortNumber, PortRange, is_of_tailscale};
use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};
use socket2::{Domain, Protocol, Socket, Type};

use crate::quic::canonical;

/// `socket`, on which only `callers` are heard.
pub(crate) fn heard_by(
    callers: Callers,
    socket: Arc<dyn AsyncUdpSocket>,
) -> Arc<dyn AsyncUdpSocket> {
    match callers {
        Callers::Everyone => socket,
        Callers::OverTailscale => Arc::new(OverTailscale(socket)),
    }
}

/// A socket that is deaf to whoever does not send from an address of Tailscale's. What they send is dropped before QUIC
/// sees it, as QUIC answers some packets by itself, such as one of a version it does not know, and so would tell anybody
/// who asks that something listens here. Who makes such an address up hears nothing either: the answer goes to Tailscale.
#[derive(Debug)]
struct OverTailscale(Arc<dyn AsyncUdpSocket>);

impl AsyncUdpSocket for OverTailscale {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Arc::clone(&self.0).create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        self.0.try_send(transmit)
    }

    /// What is dropped is handed on empty, which QUIC passes over. So a flood of it still counts against what QUIC reads
    /// in one go, and holds nothing else up.
    fn poll_recv(
        &self,
        cx: &mut Context<'_>,
        bufs: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        let received = ready!(self.0.poll_recv(cx, bufs, meta))?;
        for one in &mut meta[..received] {
            if !is_of_tailscale(canonical(one.addr).ip()) {
                one.len = 0;
            }
        }
        Poll::Ready(Ok(received))
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.local_addr()
    }

    fn max_transmit_segments(&self) -> usize {
        self.0.max_transmit_segments()
    }

    fn max_receive_segments(&self) -> usize {
        self.0.max_receive_segments()
    }

    fn may_fragment(&self) -> bool {
        self.0.may_fragment()
    }
}

/// Binds the first free port of `ports`, on IPv6 and IPv4 at once (`PLAN.md` §4).
pub(crate) fn listen(ports: PortRange) -> Result<(UdpSocket, PortNumber), transport::Error> {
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

    /// A socket on which five bytes came from each of these addresses.
    #[derive(Debug)]
    struct Heard(Vec<SocketAddr>);

    impl AsyncUdpSocket for Heard {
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
            for (one, addr) in meta.iter_mut().zip(&self.0) {
                (one.addr, one.len, one.stride) = (*addr, 5, 5);
            }
            Poll::Ready(Ok(self.0.len()))
        }

        fn local_addr(&self) -> io::Result<SocketAddr> {
            unreachable!("nobody asks")
        }
    }

    /// How many bytes QUIC gets from each address.
    fn hears(callers: Callers, addresses: &[&str]) -> Vec<usize> {
        let addresses = addresses.iter();
        let heard: Vec<SocketAddr> = addresses
            .map(|address| address.parse().expect("a test address"))
            .collect();
        let mut meta = vec![RecvMeta::default(); heard.len()];
        let socket = heard_by(callers, Arc::new(Heard(heard)));

        let read = socket.poll_recv(&mut Context::from_waker(Waker::noop()), &mut [], &mut meta);

        assert!(matches!(read, Poll::Ready(Ok(count)) if count == meta.len()));
        meta.iter().map(|one| one.len).collect()
    }

    #[test]
    fn only_who_sends_from_tailscale_is_heard_outside_of_every_place() {
        let addresses = [
            "100.64.0.7:24800",
            "192.168.0.7:24800",
            "[fd7a:115c:a1e0::7]:24800",
            // As the dual-stack socket writes IPv4 addresses.
            "[::ffff:100.64.0.7]:24800",
            "[::ffff:192.168.0.7]:24800",
        ];

        assert_eq!(hears(Callers::OverTailscale, &addresses), [5, 0, 5, 5, 0]);
        assert_eq!(hears(Callers::Everyone, &addresses), [5; 5]);
    }
}
