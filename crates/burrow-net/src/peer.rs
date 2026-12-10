use burrow_app::port::transport::{KeyExchange, Peer};
use rustls::NamedGroup;
use rustls::pki_types::CertificateDer;

use crate::fingerprint::fingerprint_of;
use crate::tls::ALPN;

/// Who is on the other end of a finished handshake, and how its keys were agreed, from what the handshake left behind.
pub(crate) fn peer_from(
    certificates: Option<&[CertificateDer<'_>]>,
    group: Option<NamedGroup>,
    protocol: Option<&[u8]>,
) -> Result<Peer, PeerError> {
    let group = group.ok_or(PeerError::Unfinished)?;
    let certificate = certificates
        .and_then(<[_]>::first)
        .ok_or(PeerError::NoCertificate)?;
    if protocol != Some(ALPN) {
        return Err(PeerError::OtherProtocol);
    }
    let fingerprint = fingerprint_of(certificate).map_err(|_| PeerError::UnreadableCertificate)?;
    let key_exchange = if group == NamedGroup::X25519MLKEM768 {
        KeyExchange::PostQuantum
    } else {
        KeyExchange::Classic
    };
    Ok(Peer {
        fingerprint,
        key_exchange,
    })
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum PeerError {
    #[error("the handshake has not finished, so the other computer is not known yet")]
    Unfinished,
    #[error("the other computer showed no certificate")]
    NoCertificate,
    #[error("the other computer's certificate could not be read")]
    UnreadableCertificate,
    #[error("the other computer speaks another version of the protocol")]
    OtherProtocol,
}
