use std::net::Ipv4Addr;

use aws_lc_rs::hmac::{self, HMAC_SHA256, Key};
use burrow_app::port::store::IdentityKey;
use burrow_domain::NetworkId;

/// What the key for the networks is made for. Changing it makes every network a new one.
const PURPOSE: &[u8] = b"burrow: which network, 1";

/// Names networks by their routers. The key is this computer's own: the few bytes of a router's address are soon guessed
/// from a plain hash, and with one key for all, two computers' files would say whether they were in one place.
#[derive(Clone)]
pub(crate) struct Naming(Key);

impl Naming {
    pub(crate) fn of(identity: &IdentityKey) -> Self {
        let identity = Key::new(HMAC_SHA256, identity.as_bytes());
        Self(Key::new(
            HMAC_SHA256,
            hmac::sign(&identity, PURPOSE).as_ref(),
        ))
    }

    /// The network behind the router with these addresses. Both count: one router can stand on two networks, and routers
    /// that stand in for others have one hardware address in every building.
    pub(crate) fn network_behind(&self, address: Ipv4Addr, hardware_address: [u8; 6]) -> NetworkId {
        let mut router = [0; 10];
        router[..4].copy_from_slice(&address.octets());
        router[4..].copy_from_slice(&hardware_address);
        let hash = hmac::sign(&self.0, &router);
        let (kept, _) = hash
            .as_ref()
            .split_first_chunk()
            .expect("SHA-256 is longer than what is kept of it");
        NetworkId::from_hash(*kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
    const HARDWARE: [u8; 6] = [0x02, 0x00, 0x5e, 0x10, 0x20, 0x30];

    fn naming(identity: u8) -> Naming {
        Naming::of(&IdentityKey::new(vec![identity; 48]))
    }

    /// Kept places name their networks by it, so it must not change from one build to the next.
    #[test]
    fn a_network_has_the_same_id_in_every_build() {
        assert_eq!(
            naming(7).network_behind(ADDRESS, HARDWARE).to_string(),
            "aa74d3039f34bfd89455d28191456f8f"
        );
    }

    #[test]
    fn another_router_or_the_same_one_at_another_address_is_another_network() {
        let here = naming(7).network_behind(ADDRESS, HARDWARE);

        assert_ne!(
            naming(7).network_behind(ADDRESS, [0x02, 0x00, 0x5e, 0x10, 0x20, 0x31]),
            here
        );
        assert_ne!(
            naming(7).network_behind(Ipv4Addr::new(198, 51, 100, 1), HARDWARE),
            here
        );
    }

    #[test]
    fn the_same_network_has_another_id_on_another_computer() {
        assert_ne!(
            naming(7).network_behind(ADDRESS, HARDWARE),
            naming(8).network_behind(ADDRESS, HARDWARE)
        );
    }
}
