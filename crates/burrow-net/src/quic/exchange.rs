//! The exchange that gives a connection its pairing code (`crate::pairing`), on the one stream both ways a connection
//! has, before the core hears of the connection.

use std::fmt;
use std::time::Duration;

use burrow_domain::{Fingerprint, PairingCode};
use quinn::{Connection, RecvStream};

use super::Side;
use crate::pairing::{self, LENGTH, NoRandom, Nonce, Promise};

/// How long the exchange may take: three trips one way, on a network the quiet limit already allows that slow.
const EXCHANGE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub(super) enum ExchangeError {
    #[error(
        "its number does not keep the promise it made, as when a computer in the middle tries for a code"
    )]
    BrokenPromise,
    #[error("it did not finish the exchange: {0}")]
    Unfinished(String),
    #[error("the exchange took longer than {EXCHANGE_LIMIT:?}")]
    TooSlow,
    #[error(transparent)]
    NoRandom(#[from] NoRandom),
}

/// The code of `connection`, between this computer and the one TLS proved as `peer`.
pub(super) async fn exchange(
    connection: &Connection,
    side: &Side,
    this: Fingerprint,
    peer: Fingerprint,
) -> Result<PairingCode, ExchangeError> {
    let exchanged = async {
        match side {
            Side::Dialed(_) => dial_side(connection).await,
            Side::Accepted => accept_side(connection).await,
        }
    };
    let (dialer, acceptor) = tokio::time::timeout(EXCHANGE_LIMIT, exchanged)
        .await
        .map_err(|_| ExchangeError::TooSlow)??;
    Ok(pairing::code([this, peer], &dialer, &acceptor))
}

/// Promises its number, hears the other's, then shows its own. The dialer's number and the acceptor's, in that order.
async fn dial_side(connection: &Connection) -> Result<(Nonce, Nonce), ExchangeError> {
    let ours = Nonce::fresh()?;
    let (mut send, mut receive) = connection.open_bi().await.map_err(unfinished)?;
    send.write_all(ours.promise().as_bytes())
        .await
        .map_err(unfinished)?;
    let theirs = Nonce::from_bytes(read(&mut receive).await?);
    send.write_all(ours.as_bytes()).await.map_err(unfinished)?;
    send.finish().map_err(unfinished)?;
    Ok((ours, theirs))
}

/// Hears the promise, shows its own number, then holds the dialer's to the promise. Its number is picked only after the
/// promise came, so the dialer cannot have picked its own to suit it.
async fn accept_side(connection: &Connection) -> Result<(Nonce, Nonce), ExchangeError> {
    let (mut send, mut receive) = connection.accept_bi().await.map_err(unfinished)?;
    let promise = Promise::from_bytes(read(&mut receive).await?);
    let ours = Nonce::fresh()?;
    send.write_all(ours.as_bytes()).await.map_err(unfinished)?;
    send.finish().map_err(unfinished)?;
    let theirs = Nonce::from_bytes(read(&mut receive).await?);
    if !theirs.keeps(&promise) {
        return Err(ExchangeError::BrokenPromise);
    }
    Ok((theirs, ours))
}

async fn read(stream: &mut RecvStream) -> Result<[u8; LENGTH], ExchangeError> {
    let mut bytes = [0; LENGTH];
    stream.read_exact(&mut bytes).await.map_err(unfinished)?;
    Ok(bytes)
}

fn unfinished(error: impl fmt::Display) -> ExchangeError {
    ExchangeError::Unfinished(error.to_string())
}
