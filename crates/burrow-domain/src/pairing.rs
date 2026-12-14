use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// How long this computer asks its user to pair with another before the ask ends as declined.
pub const PAIRING_PATIENCE: Duration = Duration::from_secs(120);

/// How many wrong codes end an ask as declined.
pub const PAIRING_TRIES: u8 = 3;

/// The six digits that prove one connection joins the two computers the user sees (`PLAN.md` §1): the computer that
/// placed the other shows it, and the user types it on the other.
/// Both ends work it out on their own from what their connection proved, so it never crosses the network. It is no
/// secret: it tells a connection apart from one a computer in the middle made, not who may pair.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct PairingCode(u32);

/// Read back only below a million: what is read may come from another process.
impl TryFrom<u32> for PairingCode {
    type Error = &'static str;

    fn try_from(number: u32) -> Result<Self, Self::Error> {
        if number < Self::BOUND {
            Ok(Self(number))
        } else {
            Err("a pairing code past six digits")
        }
    }
}

impl From<PairingCode> for u32 {
    fn from(code: PairingCode) -> Self {
        code.0
    }
}

impl PairingCode {
    /// How many digits it has.
    pub const DIGITS: usize = 6;
    const BOUND: u32 = 1_000_000;

    /// The code a digest stands for: its first four bytes, big-endian, as a number below a million. Both ends of a
    /// connection hash the same bytes, so they read the same code.
    pub fn from_digest(digest: &[u8; 32]) -> Self {
        let [a, b, c, d, ..] = *digest;
        Self(u32::from_be_bytes([a, b, c, d]) % Self::BOUND)
    }

    /// A code as the user typed it: six digits and nothing else.
    pub fn from_typed(typed: &str) -> Option<Self> {
        if typed.len() != Self::DIGITS || !typed.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        typed.parse().ok().map(Self)
    }

    /// Its digits, in the order they are read.
    pub fn digits(self) -> [u8; Self::DIGITS] {
        let mut rest = self.0;
        let mut digits = [0; Self::DIGITS];
        for digit in digits.iter_mut().rev() {
            // Below ten, so it fits a byte.
            *digit = (rest % 10) as u8;
            rest /= 10;
        }
        digits
    }
}

/// Two groups of three, as people read a code out: `482 913`.
impl fmt::Display for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:03} {:03}", self.0 / 1000, self.0 % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_code_is_the_first_four_bytes_of_its_digest_below_a_million() {
        let mut digest = [0xff; 32];
        digest[..4].copy_from_slice(&1_482_913_u32.to_be_bytes());

        let code = PairingCode::from_digest(&digest);

        assert_eq!(code.to_string(), "482 913");
        assert_eq!(code.digits(), [4, 8, 2, 9, 1, 3]);
    }

    #[test]
    fn a_small_code_keeps_its_leading_zeros() {
        let mut digest = [0; 32];
        digest[3] = 7;

        let code = PairingCode::from_digest(&digest);

        assert_eq!(code.to_string(), "000 007");
        assert_eq!(code.digits(), [0, 0, 0, 0, 0, 7]);
        assert_eq!(PairingCode::from_typed("000007"), Some(code));
    }

    #[test]
    fn only_six_digits_are_a_typed_code() {
        assert!(PairingCode::from_typed("482913").is_some());
        for typed in [
            "",
            "48291",
            "4829134",
            "482 913",
            "48291a",
            "+48291",
            "４８２９１３",
        ] {
            assert_eq!(PairingCode::from_typed(typed), None, "{typed:?}");
        }
    }

    proptest! {
        #[test]
        fn a_code_typed_as_its_digits_is_the_same_code(digest in any::<[u8; 32]>()) {
            let code = PairingCode::from_digest(&digest);
            let typed: String = code.digits().iter().map(|digit| char::from(b'0' + digit)).collect();

            prop_assert_eq!(PairingCode::from_typed(&typed), Some(code));
            prop_assert_eq!(code.to_string().replace(' ', ""), typed);
        }
    }
}
