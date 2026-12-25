use std::fmt;

use serde::{Deserialize, Serialize};

/// A network this computer was on, as a hash of the router it is known by. What was hashed stays with the adapter that
/// found it, since a router's address can place a home on a map. This says only whether two networks are the same one, so
/// it can be kept in a file and told to the window.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct NetworkId([u8; NetworkId::LENGTH]);

impl NetworkId {
    /// How many bytes of the hash are kept: enough that no two networks a person meets are taken for one.
    pub const LENGTH: usize = 16;

    /// What a system is on that never says which network it is: all of them are one there. No hash is this.
    pub const UNTOLD: Self = Self([0; Self::LENGTH]);

    pub const fn from_hash(hash: [u8; Self::LENGTH]) -> Self {
        Self(hash)
    }

    /// A network as `Display` writes it, in either case; `None` for anything else.
    pub fn from_hex(digits: &str) -> Option<Self> {
        let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
        if !rest.is_empty() || pairs.len() != Self::LENGTH {
            return None;
        }
        let mut hash = [0; Self::LENGTH];
        for (byte, pair) in hash.iter_mut().zip(pairs) {
            let digits = str::from_utf8(pair)
                .ok()
                .filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()))?;
            *byte = u8::from_str_radix(digits, 16).ok()?;
        }
        Some(Self(hash))
    }
}

/// Its digits in lowercase hex.
impl fmt::Display for NetworkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_reads_back_from_its_hex_and_nothing_else_does() {
        let network = NetworkId::from_hash(std::array::from_fn(|n| {
            u8::try_from(n * 16).expect("below 256")
        }));
        let hex = network.to_string();

        assert_eq!(hex, "00102030405060708090a0b0c0d0e0f0");
        assert_eq!(NetworkId::from_hex(&hex), Some(network));
        assert_eq!(NetworkId::from_hex(&hex.to_uppercase()), Some(network));
        for other in [
            "",
            &hex[..30],
            &format!("{hex}00"),
            &hex.replacen("00", "0g", 1),
            &hex.replacen("00", "+0", 1),
            &"é".repeat(16),
        ] {
            assert_eq!(NetworkId::from_hex(other), None, "{other:?}");
        }
    }
}
