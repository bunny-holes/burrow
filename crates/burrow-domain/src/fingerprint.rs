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
    fn a_fingerprint_keeps_its_bytes() {
        let digest = [7_u8; 32];
        assert_eq!(Fingerprint::from_sha256(digest).as_bytes(), &digest);
    }
}
