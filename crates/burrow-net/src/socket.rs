use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use burrow_app::port::transport;
use burrow_domain::{PortNumber, PortRange};
use socket2::{Domain, Protocol, Socket, Type};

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
