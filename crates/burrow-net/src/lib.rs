//! The connection between computers: TLS over QUIC, which proves each one by its fingerprint.
//!
//! Who to trust is for `burrow-app` to decide, by fingerprint. TLS here only proves that the other end holds the key
//! behind the certificate it showed, and says which fingerprint that key has and how the session keys were agreed.

#![deny(unsafe_code)]

#[cfg(target_os = "macos")]
mod airdrop;
mod fingerprint;
mod identity;
mod pairing;
mod peer;
mod quic;
mod socket;
mod tls;
mod wire;

#[cfg(test)]
mod tests;

pub use identity::{Identity, IdentityError};
pub use quic::QuicTransport;
