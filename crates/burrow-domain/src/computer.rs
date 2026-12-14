use std::fmt;
use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

use crate::fingerprint::Fingerprint;

/// Who a computer is, as it tells the network: its fingerprint written in hex (`from_fingerprint`). An id the
/// network claims is checked only for its shape (`from_claim`): it is shown, never believed.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ComputerId(String);

/// Read back only in the shape `from_claim` takes: what is read may come from another process.
impl TryFrom<String> for ComputerId {
    type Error = &'static str;

    fn try_from(claim: String) -> Result<Self, Self::Error> {
        Self::from_claim(&claim).ok_or("not the shape of a computer id")
    }
}

impl From<ComputerId> for String {
    fn from(id: ComputerId) -> Self {
        id.0
    }
}

impl ComputerId {
    /// The longest id: a SHA-256 fingerprint written in hex.
    const MAX_LEN: usize = 64;

    /// An id as another computer claims it, or `None` when it cannot be one: empty, too long, or anything but ASCII
    /// letters, digits and `-`.
    pub fn from_claim(claim: &str) -> Option<Self> {
        let fits = (1..=Self::MAX_LEN).contains(&claim.len())
            && claim
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        fits.then(|| Self(claim.to_owned()))
    }

    /// The id this computer tells nearby: its fingerprint in lowercase hex. An id heard over mDNS is still a claim;
    /// only a connection proves the fingerprint.
    pub fn from_fingerprint(fingerprint: Fingerprint) -> Self {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let hex = fingerprint
            .as_bytes()
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 0xf])
            .map(|nibble| char::from(DIGITS[usize::from(nibble)]))
            .collect();
        Self(hex)
    }

    /// Whether this id is `fingerprint` written as `from_fingerprint` writes it. Compares in place, so it allocates
    /// nothing: the core asks it for every pointer event.
    pub fn is_fingerprint(&self, fingerprint: Fingerprint) -> bool {
        let digits = self.0.as_bytes();
        let bytes = fingerprint.as_bytes();
        let (pairs, rest) = digits.as_chunks::<2>();
        rest.is_empty()
            && pairs.len() == bytes.len()
            && bytes
                .iter()
                .zip(pairs)
                .all(|(byte, pair)| *pair == [lower_hex(byte >> 4), lower_hex(byte & 0xf)])
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn lower_hex(nibble: u8) -> u8 {
    b"0123456789abcdef"[usize::from(nibble)]
}

/// A computer's name as people see it, cleaned: it comes off the network and becomes an OS notification's title.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ComputerName(String);

/// Read back cleaned as `from_claim` cleans it: what is read may come from another process.
impl TryFrom<String> for ComputerName {
    type Error = &'static str;

    fn try_from(claim: String) -> Result<Self, Self::Error> {
        Self::from_claim(&claim).ok_or("an empty computer name")
    }
}

impl From<ComputerName> for String {
    fn from(name: ComputerName) -> Self {
        name.0
    }
}

impl ComputerName {
    /// As long as an mDNS name may be.
    pub const MAX_CHARS: usize = 63;

    /// A name as claimed, without control characters, trimmed and cut to `MAX_CHARS`. `None` when nothing is left.
    pub fn from_claim(claim: &str) -> Option<Self> {
        let visible: String = claim.chars().filter(|c| !c.is_control()).collect();
        let name: String = visible.trim().chars().take(Self::MAX_CHARS).collect();
        let name = name.trim_end();
        (!name.is_empty()).then(|| Self(name.to_owned()))
    }

    /// The name of a computer that gave none worth showing.
    pub fn unnamed() -> Self {
        Self("computer".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComputerName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Os {
    Mac,
    Windows,
    Linux,
    /// One this version does not know, from a newer or a stranger Burrow.
    Other,
}

/// A computer: this one, or one on the network.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Computer {
    pub id: ComputerId,
    pub name: ComputerName,
    pub os: Os,
}

/// A computer heard nearby, and where it was heard. One computer may answer on several addresses.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Nearby {
    pub computer: Computer,
    /// Where that computer waits for connections, as its record says: the port it told, on each address it was heard
    /// on. An IPv6 link-local address carries the interface it was heard on as its scope id.
    pub addresses: Vec<SocketAddr>,
}

impl Nearby {
    /// Where to dial this computer, in the order to try: IPv4 first, then IPv6, then IPv6 link-local, each sorted and
    /// without repeats. A link-local address reaches the computer only through the interface it was heard on, so it is
    /// tried last, and left out when it came without that interface as its scope. The rest is what the network claims,
    /// so what cannot be dialed at all (unspecified and multicast addresses, port 0) is left out too.
    pub fn addresses_to_dial(&self) -> Vec<SocketAddr> {
        let mut dialable: Vec<SocketAddr> = self
            .addresses
            .iter()
            .copied()
            .filter(|address| can_be_dialed(*address))
            .collect();
        // `false` sorts before `true`, so IPv4 comes first and link-local last.
        dialable.sort_by_key(|address| (address.is_ipv6(), is_link_local(*address), *address));
        dialable.dedup();
        dialable
    }
}

fn can_be_dialed(address: SocketAddr) -> bool {
    let ip = address.ip();
    let unscoped =
        matches!(address, SocketAddr::V6(v6) if v6.scope_id() == 0) && is_link_local(address);
    !(unscoped || ip.is_unspecified() || ip.is_multicast() || address.port() == 0)
}

fn is_link_local(address: SocketAddr) -> bool {
    matches!(address, SocketAddr::V6(v6) if v6.ip().is_unicast_link_local())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn an_id_is_ascii_letters_digits_and_dashes() {
        assert!(ComputerId::from_claim("3f9a-01bc").is_some());
        assert!(ComputerId::from_claim(&"a".repeat(64)).is_some());
        assert!(ComputerId::from_claim("").is_none());
        assert!(ComputerId::from_claim(&"a".repeat(65)).is_none());
        assert!(ComputerId::from_claim("has space").is_none());
        assert!(ComputerId::from_claim("ünï").is_none());
    }

    #[test]
    fn a_fingerprint_makes_an_id_of_64_lowercase_hex_digits() {
        let bytes: [u8; 32] = std::array::from_fn(|n| u8::try_from(n).expect("0..32 fits a byte"));
        let id = ComputerId::from_fingerprint(Fingerprint::from_sha256(bytes));

        assert_eq!(
            id.as_str(),
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        );
        assert_eq!(ComputerId::from_claim(id.as_str()), Some(id));
    }

    #[test]
    fn an_id_is_a_fingerprint_only_when_it_is_that_fingerprint_in_hex() {
        let fingerprint = Fingerprint::from_sha256([0xab; 32]);
        let id = ComputerId::from_fingerprint(fingerprint);

        assert!(id.is_fingerprint(fingerprint));
        assert!(!id.is_fingerprint(Fingerprint::from_sha256([0xac; 32])));
        let studio = ComputerId::from_claim("studio").expect("a test id is valid");
        assert!(!studio.is_fingerprint(fingerprint));
        let shouted =
            ComputerId::from_claim(&id.as_str().to_uppercase()).expect("hex is a valid id");
        assert!(
            !shouted.is_fingerprint(fingerprint),
            "only lowercase is a fingerprint"
        );
        let cut = ComputerId::from_claim(&id.as_str()[..63]).expect("63 digits are a valid id");
        assert!(!cut.is_fingerprint(fingerprint), "63 digits are not 64");
    }

    #[test]
    fn a_name_loses_control_characters_and_outer_spaces() {
        let name = ComputerName::from_claim("  desk\u{7}-pc\n ").expect("letters are left");
        assert_eq!(name.as_str(), "desk-pc");
    }

    #[test]
    fn a_long_name_is_cut_and_an_empty_one_is_refused() {
        let long = "가".repeat(100);
        let name = ComputerName::from_claim(&long).expect("letters are left");
        assert_eq!(name.as_str().chars().count(), ComputerName::MAX_CHARS);
        assert!(ComputerName::from_claim(" \t\u{1b} ").is_none());
    }

    #[test]
    fn addresses_to_dial_put_ipv4_first_and_link_local_last_and_leave_out_what_cannot_be_dialed() {
        let socket = |text: &str| -> SocketAddr {
            text.parse().expect("a test address is an IP and a port")
        };
        let nearby = Nearby {
            computer: Computer {
                id: ComputerId::from_claim("air").expect("a test id is valid"),
                name: ComputerName::unnamed(),
                os: Os::Mac,
            },
            addresses: [
                "[fe80::1%4]:24801",
                "[2001:db8::1]:24801",
                "[fe80::2]:24801",
                "192.168.0.40:24801",
                "0.0.0.0:24801",
                "224.0.0.251:24801",
                "[ff02::fb]:24801",
                "192.168.0.41:0",
                "192.168.0.40:24801",
            ]
            .map(socket)
            .to_vec(),
        };

        let expected = [
            "192.168.0.40:24801",
            "[2001:db8::1]:24801",
            "[fe80::1%4]:24801",
        ]
        .map(socket);
        assert_eq!(nearby.addresses_to_dial(), expected);
    }

    proptest! {
        #[test]
        fn a_cleaned_name_is_short_visible_and_trimmed(claim in any::<String>()) {
            if let Some(name) = ComputerName::from_claim(&claim) {
                let name = name.as_str();
                prop_assert!(name.chars().count() <= ComputerName::MAX_CHARS);
                prop_assert!(!name.chars().any(char::is_control));
                prop_assert_eq!(name, name.trim());
                prop_assert!(!name.is_empty());
            }
        }
    }
}
