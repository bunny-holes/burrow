//! Which connections go over Wi-Fi now (#100): the interface the kernel sends each one's packets out of today, and
//! whether the system calls that interface Wi-Fi. Only macOS says which interface is Wi-Fi here, and only a Mac has
//! `AirDrop`, the reason to ask; elsewhere no connection is found on Wi-Fi and nothing is looked up.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use burrow_app::port::transport::ConnectionId;

/// What quinn says of one connection's way.
pub(crate) struct Path {
    /// The local address the handshake came in on. Kept from then, it does not follow the connection when it moves, and
    /// a connection this computer dialed has none.
    pub(crate) setup: Option<IpAddr>,
    /// Where the other computer is now, which follows a move. A link-local address keeps its scope.
    pub(crate) peer: SocketAddr,
}

/// One address of one interface, as the system lists them.
#[derive(Clone, Debug)]
struct Address {
    interface: String,
    /// The interface's index, which a link-local address's scope names.
    index: Option<u32>,
    ip: IpAddr,
}

/// Those of `paths` that go over Wi-Fi now. One whose way out cannot be told is left out.
pub(crate) fn over_wifi(
    paths: impl IntoIterator<Item = (ConnectionId, Path)>,
) -> Vec<ConnectionId> {
    let wifi = wifi_interfaces();
    if wifi.is_empty() {
        return Vec::new();
    }
    let addresses = match listed() {
        Ok(addresses) => addresses,
        Err(error) => {
            tracing::debug!(%error, "the interfaces could not be listed, so no connection is found on Wi-Fi");
            return Vec::new();
        }
    };
    paths
        .into_iter()
        .filter(|(connection, path)| {
            let interface =
                route_from(path.peer).and_then(|route| interface_of(route, path.setup, &addresses));
            if interface.is_none() {
                tracing::debug!(
                    ?connection,
                    "which interface the connection leaves by cannot be told"
                );
            }
            interface.is_some_and(|interface| wifi.iter().any(|wifi| wifi == interface))
        })
        .map(|(connection, _)| connection)
        .collect()
}

/// Every address of every interface, link-local ones too: `if-addrs` lists those only with its `link-local` feature.
fn listed() -> io::Result<Vec<Address>> {
    Ok(if_addrs::get_if_addrs()?
        .into_iter()
        .map(|listed| Address {
            ip: listed.ip(),
            index: listed.index,
            interface: listed.name,
        })
        .collect())
}

/// The address the kernel would send from to `peer` now, with its scope. Connecting a UDP socket picks the route and
/// sends nothing.
fn route_from(peer: SocketAddr) -> Option<SocketAddr> {
    let unspecified: IpAddr = match peer {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let socket = UdpSocket::bind((unspecified, 0)).ok()?;
    socket.connect(peer).ok()?;
    socket.local_addr().ok()
}

/// The interface a connection's packets leave by now. `route` is the address the kernel sends from to the other
/// computer's address of now; `setup` is the one the handshake came in on. When the two differ, the connection moved
/// and nobody can tell which way it takes: none. A link-local address can stand on several interfaces at once (AWDL and
/// its low-latency twin share one), so only its scope names the interface, and without a scope that names one of those
/// that have the address, none. Any other address names the interface that has it, when only one has.
fn interface_of(route: SocketAddr, setup: Option<IpAddr>, addresses: &[Address]) -> Option<&str> {
    let ip = route.ip().to_canonical();
    if setup.is_some_and(|setup| setup.to_canonical() != ip) {
        return None;
    }
    let mut having = addresses
        .iter()
        .filter(|address| address.ip.to_canonical() == ip);
    if let SocketAddr::V6(route) = route
        && route.ip().is_unicast_link_local()
    {
        let scope = Some(route.scope_id()).filter(|scope| *scope != 0)?;
        return having
            .find(|address| address.index == Some(scope))
            .map(|address| address.interface.as_str());
    }
    let first = having.next()?;
    having
        .all(|other| other.interface == first.interface)
        .then_some(first.interface.as_str())
}

/// The BSD names of the interfaces System Configuration calls IEEE 802.11.
#[cfg(target_os = "macos")]
fn wifi_interfaces() -> Vec<String> {
    use system_configuration::network_configuration::{SCNetworkInterfaceType, get_interfaces};

    get_interfaces()
        .iter()
        .filter(|interface| {
            matches!(
                interface.interface_type(),
                Some(SCNetworkInterfaceType::IEEE80211)
            )
        })
        .filter_map(|interface| interface.bsd_name())
        .map(|name| name.to_string())
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn wifi_interfaces() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use std::net::{SocketAddrV4, SocketAddrV6};

    use super::*;

    fn address(interface: &str, index: u32, ip: &str) -> Address {
        Address {
            interface: interface.to_owned(),
            index: Some(index),
            ip: ip.parse().expect("a test address"),
        }
    }

    fn v4(ip: &str) -> SocketAddr {
        SocketAddrV4::new(ip.parse().expect("a test IPv4 address"), 0).into()
    }

    fn v6(ip: &str, scope: u32) -> SocketAddr {
        SocketAddrV6::new(ip.parse().expect("a test IPv6 address"), 0, 0, scope).into()
    }

    fn ip(ip: &str) -> IpAddr {
        ip.parse().expect("a test address")
    }

    /// Wi-Fi and Ethernet with an address each, and AWDL and its low-latency twin sharing one link-local address.
    fn this_mac() -> Vec<Address> {
        vec![
            address("lo0", 1, "127.0.0.1"),
            address("en0", 16, "192.0.2.20"),
            address("en0", 16, "2001:db8::20"),
            address("en0", 16, "fe80::20"),
            address("en7", 9, "198.51.100.7"),
            address("en7", 9, "fe80::7"),
            address("awdl0", 17, "fe80::a"),
            address("llw0", 18, "fe80::a"),
        ]
    }

    #[test]
    fn an_address_names_the_interface_that_has_it() {
        let addresses = this_mac();
        assert_eq!(
            interface_of(v4("192.0.2.20"), None, &addresses),
            Some("en0")
        );
        assert_eq!(
            interface_of(v4("198.51.100.7"), None, &addresses),
            Some("en7")
        );
        assert_eq!(
            interface_of(v6("2001:db8::20", 0), None, &addresses),
            Some("en0")
        );
    }

    #[test]
    fn an_ipv4_address_seen_through_ipv6_is_the_ipv4_one() {
        let mut addresses = this_mac();
        assert_eq!(
            interface_of(v4("192.0.2.20"), Some(ip("::ffff:192.0.2.20")), &addresses),
            Some("en0")
        );
        addresses.push(address("en0", 16, "::ffff:198.51.100.9"));
        assert_eq!(
            interface_of(v4("198.51.100.9"), None, &addresses),
            Some("en0")
        );
    }

    #[test]
    fn a_link_local_address_is_told_apart_by_its_scope() {
        let addresses = this_mac();
        assert_eq!(
            interface_of(v6("fe80::a", 17), None, &addresses),
            Some("awdl0")
        );
        assert_eq!(
            interface_of(v6("fe80::a", 18), None, &addresses),
            Some("llw0")
        );
        assert_eq!(
            interface_of(v6("fe80::20", 16), None, &addresses),
            Some("en0")
        );
        assert_eq!(
            interface_of(v6("fe80::20", 16), Some(ip("fe80::20")), &addresses),
            Some("en0")
        );
    }

    #[test]
    fn a_link_local_address_whose_scope_names_none_of_its_interfaces_names_none() {
        let addresses = this_mac();
        // Without a scope, the address alone would pick one of the two at random.
        assert_eq!(interface_of(v6("fe80::a", 0), None, &addresses), None);
        // Even an address only one interface has is not taken without a scope.
        assert_eq!(interface_of(v6("fe80::20", 0), None, &addresses), None);
        assert_eq!(interface_of(v6("fe80::20", 9), None, &addresses), None);
        assert_eq!(interface_of(v6("fe80::a", 42), None, &addresses), None);
    }

    #[test]
    fn a_route_that_differs_from_the_handshake_names_none() {
        let addresses = this_mac();
        // The connection came in on Wi-Fi and moved to Ethernet since: quinn's address is the old one.
        assert_eq!(
            interface_of(v4("198.51.100.7"), Some(ip("192.0.2.20")), &addresses),
            None
        );
        assert_eq!(
            interface_of(v6("fe80::7", 9), Some(ip("fe80::20")), &addresses),
            None
        );
        // A dialed connection has no address from its handshake: the route alone decides.
        assert_eq!(
            interface_of(v4("198.51.100.7"), None, &addresses),
            Some("en7")
        );
    }

    #[test]
    fn an_address_no_interface_has_or_two_have_names_none() {
        let mut addresses = this_mac();
        assert_eq!(interface_of(v4("203.0.113.1"), None, &addresses), None);
        assert_eq!(interface_of(v6("2001:db8::99", 0), None, &addresses), None);
        assert_eq!(interface_of(v4("192.0.2.20"), None, &[]), None);
        addresses.push(address("bridge0", 30, "192.0.2.20"));
        assert_eq!(interface_of(v4("192.0.2.20"), None, &addresses), None);
    }

    /// The real route and the real list of interfaces: the way to this computer's own loopback leaves by loopback.
    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn the_way_to_loopback_leaves_by_loopback() {
        let addresses = listed().expect("the interfaces are listed");
        let loopback = addresses
            .iter()
            .find(|address| address.ip == IpAddr::from(Ipv4Addr::LOCALHOST))
            .expect("loopback has 127.0.0.1")
            .interface
            .clone();
        let route =
            route_from(SocketAddr::from((Ipv4Addr::LOCALHOST, 9))).expect("a route to loopback");
        assert_eq!(
            interface_of(route, None, &addresses),
            Some(loopback.as_str())
        );
    }

    /// macOS gives loopback a link-local address, which `if-addrs` lists only with its `link-local` feature, and the
    /// route to it carries loopback's scope.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn the_way_to_a_link_local_address_on_loopback_is_found_by_its_scope() {
        let addresses = listed().expect("the interfaces are listed");
        let on_loopback = addresses
            .iter()
            .find(|address| {
                address.interface == "lo0"
                    && matches!(address.ip, IpAddr::V6(ip) if ip.is_unicast_link_local())
            })
            .expect("lo0 has a link-local address, listed");
        let IpAddr::V6(ip) = on_loopback.ip else {
            unreachable!("found as IPv6");
        };
        let scope = on_loopback.index.expect("lo0 has an index");
        let route =
            route_from(SocketAddrV6::new(ip, 9, 0, scope).into()).expect("a route on loopback");
        assert!(
            matches!(route, SocketAddr::V6(route) if route.scope_id() == scope),
            "{route}"
        );
        assert_eq!(interface_of(route, None, &addresses), Some("lo0"));
    }
}
