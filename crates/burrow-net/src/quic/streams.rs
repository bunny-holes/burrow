//! The streams of a standing connection: in each direction one for the messages, in order, and one for each clipboard.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use burrow_app::port::transport::{ConnectionId, Event, Message};
use burrow_domain::Copied;
use quinn::{Connection, ReadExactError, RecvStream, SendStream, VarInt};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::watch;

use super::{CLOSE_UNSPOKEN, Shared};
use crate::wire;

/// Above a clipboard's, which is QUIC's usual 0: whatever waits to go out, a message goes first.
const MESSAGES_FIRST: i32 = 1;
/// Ends a clipboard's stream because a newer clipboard goes instead.
const REPLACED: VarInt = VarInt::from_u32(1);
/// The room made for a clipboard before any of it came. A length is only a claim.
const FIRST_ROOM: usize = 1 << 20;

pub(super) async fn write_messages(
    connection: Connection,
    mut messages: UnboundedReceiver<Message>,
) {
    let Ok(mut stream) = connection.open_uni().await else {
        return;
    };
    if stream.set_priority(MESSAGES_FIRST).is_err()
        || stream.write_all(&[wire::MESSAGES]).await.is_err()
    {
        return;
    }
    while let Some(message) = messages.recv().await {
        if stream.write_all(&wire::frame(&message)).await.is_err() {
            return;
        }
    }
}

/// Sends each clipboard on a stream of its own. A newer one ends the one still on its way, so a large picture never
/// holds up what was copied after it.
pub(super) async fn write_clipboards(
    connection: Connection,
    mut copies: watch::Receiver<Option<Copied>>,
) {
    let mut waiting = false;
    loop {
        if !waiting && copies.changed().await.is_err() {
            return;
        }
        let Ok(mut stream) = connection.open_uni().await else {
            return;
        };
        let Some(newest) = copies.borrow_and_update().clone() else {
            continue;
        };
        let replaced = tokio::select! {
            newer = copies.changed() => Some(newer),
            () = write_clipboard(&mut stream, &newest) => None,
        };
        waiting = replaced.is_some();
        if let Some(newer) = replaced {
            // Fails only when the stream has ended by itself, and then there is nothing to end.
            let _ = stream.reset(REPLACED);
            if newer.is_err() {
                return;
            }
        }
    }
}

/// Returns once the other end has all of it, or will not take it.
async fn write_clipboard(stream: &mut SendStream, copied: &Copied) {
    let (header, body) = wire::clipboard_parts(copied);
    let written = async {
        stream.write_all(&[wire::CLIPBOARDS]).await?;
        stream.write_all(&header).await?;
        stream.write_chunk(body).await
    };
    if written.await.is_ok() && stream.finish().is_ok() {
        let _ = stream.stopped().await;
    }
}

/// What the readers of one connection's streams share.
#[derive(Default)]
struct Seen {
    messages: AtomicBool,
    /// The number of the first clipboard stream newer than every one told. Streams are numbered as they are opened.
    next_clipboard: Mutex<u64>,
}

pub(super) async fn read_streams(connection: Connection, id: ConnectionId, shared: Arc<Shared>) {
    let seen = Arc::new(Seen::default());
    // `ONE_WAY_STREAMS` bounds how many are read at once.
    while let Ok(stream) = connection.accept_uni().await {
        // Even the first byte of one stream can be delayed while the other is ready.
        tokio::spawn(read_stream(
            connection.clone(),
            stream,
            id,
            Arc::clone(&shared),
            Arc::clone(&seen),
        ));
    }
}

async fn read_stream(
    connection: Connection,
    mut stream: RecvStream,
    id: ConnectionId,
    shared: Arc<Shared>,
    seen: Arc<Seen>,
) {
    let mut tag = [0];
    if !read_whole(&connection, &mut stream, &mut tag, "stream tag").await {
        return;
    }
    match tag[0] {
        wire::MESSAGES if !seen.messages.swap(true, Ordering::Relaxed) => {
            read_messages(&connection, &mut stream, id, &shared).await;
        }
        wire::MESSAGES => unspoken(&connection, "a second stream of messages"),
        wire::CLIPBOARDS => {
            let Some(copied) = read_clipboard(&connection, &mut stream).await else {
                return;
            };
            // Held while telling, so a newer one read at the same moment is told after this one.
            let mut next = seen
                .next_clipboard
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let number = stream.id().index();
            if number >= *next {
                *next = number + 1;
                shared.outlet.send(Event::ClipboardReceived {
                    connection: id,
                    copied,
                });
            }
        }
        _ => unspoken(&connection, "unknown stream tag"),
    }
}

async fn read_messages(
    connection: &Connection,
    stream: &mut RecvStream,
    id: ConnectionId,
    shared: &Shared,
) {
    let mut body = [0_u8; wire::MAX_FRAME];
    while let Some(length) = read_length(connection, stream).await {
        if !read_whole(connection, stream, &mut body[..length], "message").await {
            return;
        }
        match wire::message(&body[..length]) {
            Ok(message) => shared.outlet.send(Event::Received {
                connection: id,
                message,
            }),
            Err(error) => return unspoken(connection, error),
        }
    }
}

/// The clipboard on `stream`. Nothing when it was replaced on its way, the connection ended, or it is no clipboard,
/// which closes the connection.
async fn read_clipboard(connection: &Connection, stream: &mut RecvStream) -> Option<Copied> {
    let mut header = [0; wire::CLIPBOARD_HEADER];
    if !read_whole(connection, stream, &mut header, "clipboard header").await {
        return None;
    }
    let (kind, length) = wire::clipboard_header(header)
        .map_err(|error| unspoken(connection, error))
        .ok()?;
    let mut body = Vec::with_capacity(length.min(FIRST_ROOM));
    while body.len() < length {
        match stream.read_chunk(length - body.len(), true).await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk.bytes),
            Ok(None) => {
                unspoken(connection, "incomplete clipboard");
                return None;
            }
            Err(_) => return None,
        }
    }
    wire::clipboard(kind, body)
        .map_err(|error| unspoken(connection, error))
        .ok()
}

/// Checks the length before waiting for the body. A clean EOF between frames ends the reader.
async fn read_length(connection: &Connection, stream: &mut RecvStream) -> Option<usize> {
    let mut header = [0; wire::HEADER];
    match stream.read_exact(&mut header).await {
        Ok(()) => match wire::body_length(header) {
            Ok(length) => Some(length),
            Err(error) => {
                unspoken(connection, error);
                None
            }
        },
        Err(ReadExactError::FinishedEarly(n)) if n > 0 => {
            unspoken(connection, "incomplete frame length");
            None
        }
        Err(_) => None,
    }
}

/// Whether `buffer` was filled. A stream the other end finished too early is not Burrow; a clipboard replaced by a
/// newer one, or a connection that ended while reading, is no fault of the other end and ends the reader quietly.
async fn read_whole(
    connection: &Connection,
    stream: &mut RecvStream,
    buffer: &mut [u8],
    what: &str,
) -> bool {
    match stream.read_exact(buffer).await {
        Ok(()) => true,
        Err(ReadExactError::FinishedEarly(_)) => {
            unspoken(connection, format_args!("incomplete {what}"));
            false
        }
        Err(ReadExactError::ReadError(_)) => false,
    }
}

fn unspoken(connection: &Connection, reason: impl fmt::Display) {
    tracing::warn!(
        "{} sent an invalid stream ({reason}), so its connection is closed",
        connection.remote_address()
    );
    connection.close(CLOSE_UNSPOKEN, b"unspoken");
}
