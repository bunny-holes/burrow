//! The Tailscale already on the computers (#185). Burrow contains none: it says how the one here is, and dials the paired
//! computers that are not nearby through it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use serde::{Deserialize, Serialize};

use crate::port_number::PortNumber;

/// How the Tailscale on this computer is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tailscale {
    /// On, with this computer's addresses there.
    On(TailscaleAddresses),
    /// On this computer, and off or signed out.
    Off,
    NotInstalled,
}

impl Tailscale {
    pub fn is_on(self) -> bool {
        matches!(self, Self::On(_))
    }
}

/// The addresses of one computer on a Tailscale network: one of each family, or one alone when the network leaves the
/// other family out. Never another address: where a computer says it answers is a claim, and none is to make this one
/// dial whatever it likes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TailscaleAddresses {
    ipv4: Option<Ipv4Addr>,
    ipv6: Option<Ipv6Addr>,
}

impl TailscaleAddresses {
    /// The first of each family that Tailscale hands out. None when there is none among `addresses`.
    pub fn from_claim(addresses: impl IntoIterator<Item = IpAddr>) -> Option<Self> {
        let mut found = Self {
            ipv4: None,
            ipv6: None,
        };
        for address in addresses.into_iter().filter(|one| is_of_tailscale(*one)) {
            match address {
                IpAddr::V4(address) => found.ipv4 = found.ipv4.or(Some(address)),
                IpAddr::V6(address) => found.ipv6 = found.ipv6.or(Some(address)),
            }
        }
        (found.ipv4.is_some() || found.ipv6.is_some()).then_some(found)
    }

    pub fn ipv4(self) -> Option<Ipv4Addr> {
        self.ipv4
    }

    pub fn ipv6(self) -> Option<Ipv6Addr> {
        self.ipv6
    }

    /// IPv4 first. At least one.
    pub fn iter(self) -> impl Iterator<Item = IpAddr> {
        let ipv4 = self.ipv4.map(IpAddr::V4);
        ipv4.into_iter().chain(self.ipv6.map(IpAddr::V6))
    }
}

/// Where a computer answers over Tailscale: its addresses there, and the port it listens on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TailscaleWay {
    pub addresses: TailscaleAddresses,
    pub port: PortNumber,
}

impl TailscaleWay {
    /// In the order to dial them.
    pub fn addresses_to_dial(self) -> Vec<SocketAddr> {
        let port = self.port.get();
        let addresses = self.addresses.iter();
        addresses
            .map(|address| SocketAddr::new(address, port))
            .collect()
    }
}

/// Whether Tailscale hands out addresses like this one: in `100.64.0.0/10` or `fd7a:115c:a1e0::/48`. The IPv6 range is
/// its own. The IPv4 one is also what a provider's NAT hands out, so on a computer without Tailscale it says nothing.
pub fn is_of_tailscale(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            let [first, second, ..] = address.octets();
            first == 100 && second & 0b1100_0000 == 64
        }
        IpAddr::V6(address) => address.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("an address")
    }

    fn claimed(addresses: &[&str]) -> Option<Vec<IpAddr>> {
        let claim = addresses.iter().map(|address| ip(address));
        TailscaleAddresses::from_claim(claim).map(|addresses| addresses.iter().collect())
    }

    #[test]
    fn only_addresses_that_tailscale_hands_out_are_taken() {
        assert_eq!(
            claimed(&["192.168.0.7", "fd7a:115c:a1e0::7", "100.101.102.103"]),
            Some(vec![ip("100.101.102.103"), ip("fd7a:115c:a1e0::7")]),
            "IPv4 first, and the one of the home network left out"
        );
        assert_eq!(claimed(&["8.8.8.8", "::1", "fd00::7"]), None);
        assert_eq!(claimed(&[]), None);
    }

    #[test]
    fn one_of_each_family_is_taken_and_no_more() {
        assert_eq!(
            claimed(&["100.64.0.1", "100.64.0.2", "100.64.0.3"]),
            Some(vec![ip("100.64.0.1")])
        );
    }

    #[test]
    fn the_ranges_end_where_they_end() {
        for inside in ["100.64.0.0", "100.127.255.255", "fd7a:115c:a1e0:ffff::1"] {
            assert!(is_of_tailscale(ip(inside)), "{inside}");
        }
        for outside in [
            "100.63.255.255",
            "100.128.0.0",
            "101.64.0.1",
            "fd7a:115c:a1e1::1",
            "::ffff:100.64.0.1",
        ] {
            assert!(!is_of_tailscale(ip(outside)), "{outside}");
        }
    }

    #[test]
    fn it_is_dialed_at_each_address_on_the_port_it_told() {
        let claim = ["100.64.0.7", "fd7a:115c:a1e0::7"].map(ip);
        let way = TailscaleWay {
            addresses: TailscaleAddresses::from_claim(claim).expect("Tailscale's"),
            port: PortNumber::new(24801).expect("not 0"),
        };

        assert_eq!(
            way.addresses_to_dial(),
            claim.map(|address| SocketAddr::new(address, 24801))
        );
    }
}
