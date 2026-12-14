use std::fmt;

/// A computer's identity as TLS proves it: the SHA-256 of its certificate's public key (`PLAN.md` §1). Only the
/// connection makes one from a finished handshake; a fingerprint that mDNS or a frame claims is shown, never believed.
/// Ordered by its bytes, so two computers agree which of them is smaller.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    pub const fn from_sha256(digest: [u8; 32]) -> Self {
        Self(digest)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// A fingerprint written as 64 hex digits, in either case; `None` for anything else. What is written is a claim
    /// until a connection proves it.
    pub fn from_hex(digits: &str) -> Option<Self> {
        let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
        if !rest.is_empty() || pairs.len() != 32 {
            return None;
        }
        let mut bytes = [0; 32];
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (hex_value(*high)? << 4) | hex_value(*low)?;
        }
        Some(Self(bytes))
    }
}

/// Its 64 digits in lowercase hex, as a computer's id is written.
impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

fn hex_value(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).map(|value| value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_are_ordered_by_their_bytes() {
        let mut small = [0_u8; 32];
        small[31] = 1;
        let mut large = [0_u8; 32];
        large[0] = 1;
        assert!(Fingerprint::from_sha256(small) < Fingerprint::from_sha256(large));
        assert!(Fingerprint::from_sha256(large) > Fingerprint::from_sha256(small));
    }

    #[test]
    fn a_fingerprint_reads_back_from_its_hex_in_either_case() {
        let fingerprint = Fingerprint::from_sha256(std::array::from_fn(|n| {
            u8::try_from(n * 8).expect("below 256")
        }));
        let hex = fingerprint.to_string();
        assert_eq!(hex.len(), 64);
        assert_eq!(hex, hex.to_lowercase());
        assert_eq!(Fingerprint::from_hex(&hex), Some(fingerprint));
        assert_eq!(
            Fingerprint::from_hex(&hex.to_uppercase()),
            Some(fingerprint)
        );
        assert_eq!(Fingerprint::from_hex(&hex[..62]), None);
        assert_eq!(Fingerprint::from_hex(&format!("{hex}00")), None);
        assert_eq!(Fingerprint::from_hex(&hex.replacen('0', "g", 1)), None);
        assert_eq!(Fingerprint::from_hex(&"é".repeat(32)), None);
    }

    #[test]
    fn a_fingerprint_keeps_its_bytes() {
        let digest = [7_u8; 32];
        assert_eq!(Fingerprint::from_sha256(digest).as_bytes(), &digest);
    }
}
