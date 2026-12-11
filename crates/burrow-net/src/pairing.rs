//! The pairing code of a connection (`PLAN.md` §1). Both ends work it out on their own from the two fingerprints and a
//! random number each end picked for this connection, so the code never crosses the network.
//!
//! The dialer promises its number, by sending its SHA-256, before it hears the other's, and shows it only after. Neither
//! end can then pick its number, or its key, to steer the code: a computer in the middle, which has to finish one
//! connection with each side, gets one chance in a million that the two codes the users compare are the same.

use aws_lc_rs::digest;
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use burrow_domain::{Fingerprint, PairingCode};

/// How many bytes a number and a promise have.
pub(crate) const LENGTH: usize = 32;

/// The random number one end picked for one connection. Never logged: with the other it makes the code.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nonce([u8; LENGTH]);

/// A dialer's promise of its number: the number's SHA-256.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Promise([u8; LENGTH]);

impl Nonce {
    /// A new number for a new connection.
    pub(crate) fn fresh() -> Result<Self, NoRandom> {
        let mut bytes = [0; LENGTH];
        SystemRandom::new().fill(&mut bytes).map_err(|_| NoRandom)?;
        Ok(Self(bytes))
    }

    pub(crate) const fn from_bytes(bytes: [u8; LENGTH]) -> Self {
        Self(bytes)
    }

    pub(crate) const fn as_bytes(&self) -> &[u8; LENGTH] {
        &self.0
    }

    pub(crate) fn promise(&self) -> Promise {
        Promise(sha256(&[&self.0]))
    }

    /// Whether this is the number `promise` was made for.
    pub(crate) fn keeps(&self, promise: &Promise) -> bool {
        self.promise() == *promise
    }
}

impl Promise {
    pub(crate) const fn from_bytes(bytes: [u8; LENGTH]) -> Self {
        Self(bytes)
    }

    pub(crate) const fn as_bytes(&self) -> &[u8; LENGTH] {
        &self.0
    }
}

/// The code both ends of one connection read: the SHA-256 of the two fingerprints, smaller first so both ends hash
/// them in the same order, then the dialer's number, then the other end's.
pub(crate) fn code(
    fingerprints: [Fingerprint; 2],
    dialer: &Nonce,
    acceptor: &Nonce,
) -> PairingCode {
    let [smaller, larger] = if fingerprints[0] <= fingerprints[1] {
        fingerprints
    } else {
        [fingerprints[1], fingerprints[0]]
    };
    PairingCode::from_digest(&sha256(&[
        smaller.as_bytes(),
        larger.as_bytes(),
        &dialer.0,
        &acceptor.0,
    ]))
}

fn sha256(parts: &[&[u8; LENGTH]]) -> [u8; LENGTH] {
    let mut context = digest::Context::new(&digest::SHA256);
    for part in parts {
        context.update(part.as_slice());
    }
    context
        .finish()
        .as_ref()
        .try_into()
        .expect("SHA-256 is 32 bytes long")
}

#[derive(Debug, thiserror::Error)]
#[error("the system gave no random number")]
pub(crate) struct NoRandom;

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint(byte: u8) -> Fingerprint {
        Fingerprint::from_sha256([byte; LENGTH])
    }

    fn nonce(byte: u8) -> Nonce {
        Nonce::from_bytes([byte; LENGTH])
    }

    #[test]
    fn both_ends_read_the_same_code_whichever_fingerprint_they_hold_first() {
        let (this, that) = (fingerprint(1), fingerprint(2));

        assert_eq!(
            code([this, that], &nonce(3), &nonce(4)),
            code([that, this], &nonce(3), &nonce(4))
        );
    }

    #[test]
    fn the_code_is_the_sha256_of_the_fingerprints_and_the_numbers() {
        let mut bytes = Vec::new();
        for part in [[1; LENGTH], [2; LENGTH], [3; LENGTH], [4; LENGTH]] {
            bytes.extend_from_slice(&part);
        }
        let digest = digest::digest(&digest::SHA256, &bytes);

        assert_eq!(
            code([fingerprint(2), fingerprint(1)], &nonce(3), &nonce(4)),
            PairingCode::from_digest(digest.as_ref().try_into().expect("32 bytes"))
        );
    }

    #[test]
    fn the_same_computers_read_another_code_on_another_connection() {
        let fingerprints = [fingerprint(1), fingerprint(2)];

        assert_ne!(
            code(fingerprints, &nonce(3), &nonce(4)),
            code(fingerprints, &nonce(3), &nonce(5))
        );
        assert_ne!(
            code(fingerprints, &nonce(3), &nonce(4)),
            code(fingerprints, &nonce(4), &nonce(3))
        );
    }

    #[test]
    fn a_number_keeps_only_its_own_promise() {
        let number = nonce(7);

        assert!(number.keeps(&number.promise()));
        assert!(!nonce(8).keeps(&number.promise()));
        assert_eq!(
            number.promise().as_bytes().as_slice(),
            digest::digest(&digest::SHA256, &[7; LENGTH]).as_ref()
        );
    }

    #[test]
    fn every_connection_picks_a_new_number() {
        let first = Nonce::fresh().expect("random");
        let second = Nonce::fresh().expect("random");

        assert!(first != second);
    }
}
