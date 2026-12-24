//! Checks of pairing codes (`crate::pairing`) on a standing connection. Each goes over a stream both ways of its own, which
//! the end the code was typed on opens.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use burrow_app::port::transport::{ConnectionId, Event, Typed, Verdict};
use burrow_domain::{Fingerprint, PairingCode};
use quinn::{Connection, ReadExactError, RecvStream, SendStream};
use tokio::sync::Notify;

use super::{Shared, streams};
use crate::pairing::{self, NoCheck, PROOF};

/// How long one check may take: two trips there and back, on a network the quiet limit already allows that slow.
const CHECK_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub(super) enum CheckError {
    #[error(transparent)]
    NoCheck(#[from] NoCheck),
    #[error("it did not finish the check: {0}")]
    Unfinished(String),
    #[error("the check took longer than {CHECK_LIMIT:?}")]
    TooSlow,
}

/// Holds `code`, typed here, against the one `other` shows at the other end.
pub(super) async fn check(
    connection: &Connection,
    code: PairingCode,
    this: Fingerprint,
    other: Fingerprint,
) -> Result<Verdict, CheckError> {
    let checked = async {
        let (mut send, mut receive) = connection.open_bi().await.map_err(unfinished)?;
        let (opened, opening) = pairing::open(code, this, other);
        send.write_all(&opening).await.map_err(unfinished)?;
        let proofs = opened.proofs(&read(&mut receive).await?)?;
        send.write_all(proofs.typed().as_ref())
            .await
            .map_err(unfinished)?;
        send.finish().map_err(unfinished)?;
        // The other end shows its proof only to one that knew its code, so saying nothing more says the code was wrong.
        let mut proof = [0; PROOF];
        match receive.read_exact(&mut proof).await {
            Ok(()) => Ok(proofs.of_shown(&proof)),
            Err(ReadExactError::FinishedEarly(0)) => Ok(Verdict::Wrong),
            Err(error) => Err(unfinished(error)),
        }
    };
    tokio::time::timeout(CHECK_LIMIT, checked)
        .await
        .map_err(|_| CheckError::TooSlow)?
}

/// Answers the checks the other end opens with the code this computer shows on this connection, one for each time it is
/// `expected`, and tells the core each verdict. Until then a check waits. Ends with the connection.
pub(super) async fn answer_checks(
    connection: Connection,
    id: ConnectionId,
    code: PairingCode,
    other: Fingerprint,
    expected: Arc<Notify>,
    shared: Arc<Shared>,
) {
    while let Ok((send, receive)) = connection.accept_bi().await {
        tokio::select! {
            () = expected.notified() => {}
            _ = connection.closed() => return,
        }
        let answered = answer_check(send, receive, id, code, other, &shared);
        match tokio::time::timeout(CHECK_LIMIT, answered).await {
            Ok(Ok(())) => {}
            Ok(Err(CheckError::NoCheck(error))) => {
                return streams::unspoken(&connection, error);
            }
            // It learned nothing of the code by leaving off, so there is no verdict to tell.
            Ok(Err(error)) => {
                tracing::debug!(?id, %error, "a check of the code shown here was not finished");
            }
            Err(_) => tracing::debug!(?id, "a check of the code shown here took too long"),
        }
    }
}

async fn answer_check(
    mut send: SendStream,
    mut receive: RecvStream,
    id: ConnectionId,
    code: PairingCode,
    other: Fingerprint,
    shared: &Shared,
) -> Result<(), CheckError> {
    let opening = read(&mut receive).await?;
    let (answer, proofs) = pairing::answer(code, shared.this, other, &opening)?;
    send.write_all(&answer).await.map_err(unfinished)?;
    let verdict = proofs.of_typed(&read::<PROOF>(&mut receive).await?);
    // Before the other end can know it was right, so the core hears this before anything that one says because of it.
    shared.outlet.send(Event::CodeChecked {
        connection: id,
        typed: Typed::There,
        verdict,
    });
    if verdict == Verdict::Right {
        send.write_all(proofs.shown().as_ref())
            .await
            .map_err(unfinished)?;
    }
    send.finish().map_err(unfinished)
}

async fn read<const N: usize>(stream: &mut RecvStream) -> Result<[u8; N], CheckError> {
    let mut bytes = [0; N];
    stream.read_exact(&mut bytes).await.map_err(unfinished)?;
    Ok(bytes)
}

fn unfinished(error: impl fmt::Display) -> CheckError {
    CheckError::Unfinished(error.to_string())
}
