use burrow_domain::Fingerprint;
use rustls::{CommonState, NamedGroup};

use crate::fingerprint::fingerprint_of;
use crate::tls::ALPN;

/// Who is on the other end of a finished handshake, and how its keys were agreed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Peer {
    pub fingerprint: Fingerprint,
    pub key_exchange: KeyExchange,
}

/// The key exchange, which the window and the debug window show and a fall to classic is warned about (`PLAN.md` §1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyExchange {
    PostQuantum,
    Classic,
}

pub fn peer_of(connection: &CommonState) -> Result<Peer, PeerError> {
    let group = connection
        .negotiated_key_exchange_group()
        .ok_or(PeerError::Unfinished)?;
    let certificate = connection
        .peer_certificates()
        .and_then(<[_]>::first)
        .ok_or(PeerError::NoCertificate)?;
    if connection.alpn_protocol() != Some(ALPN) {
        return Err(PeerError::OtherProtocol);
    }
    let fingerprint = fingerprint_of(certificate).map_err(|_| PeerError::UnreadableCertificate)?;
    let key_exchange = if group.name() == NamedGroup::X25519MLKEM768 {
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
pub enum PeerError {
    #[error("the handshake has not finished, so the other computer is not known yet")]
    Unfinished,
    #[error("the other computer showed no certificate")]
    NoCertificate,
    #[error("the other computer's certificate could not be read")]
    UnreadableCertificate,
    #[error("the other computer speaks another version of the protocol")]
    OtherProtocol,
}
