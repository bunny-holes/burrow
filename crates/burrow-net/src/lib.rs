//! The connection between computers: TLS over QUIC, which proves each one by its fingerprint.
//!
//! Who to trust is for `burrow-app` to decide, by fingerprint. TLS here only proves that the other end holds the key
//! behind the certificate it showed, and says which fingerprint that key has and how the session keys were agreed.

#![forbid(unsafe_code)]

mod fingerprint;
mod identity;
mod peer;
mod tls;

#[cfg(test)]
mod tests;

pub use identity::{Identity, IdentityError};
pub use peer::{KeyExchange, Peer, PeerError, peer_of};
pub use tls::{ALPN, TlsError, client_config, server_config};
