//! The two ordered streams in each direction of a standing connection.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use burrow_app::port::transport::{ConnectionId, Event};
use quinn::{Connection, ReadExactError, RecvStream};
use tokio::sync::mpsc::UnboundedReceiver;

use super::{CLOSE_UNSPOKEN, Shared};
use crate::wire;

pub(super) async fn write_frames<T>(
    connection: Connection,
    tag: u8,
    mut queue: UnboundedReceiver<T>,
    frame: fn(&T) -> Vec<u8>,
) {
    let Ok(mut stream) = connection.open_uni().await else {
        return;
    };
    if stream.write_all(&[tag]).await.is_err() {
        return;
    }
    while let Some(value) = queue.recv().await {
        if stream.write_all(&frame(&value)).await.is_err() {
            return;
        }
    }
}

#[derive(Default)]
struct Seen {
    messages: AtomicBool,
    clipboards: AtomicBool,
}

pub(super) async fn read_streams(connection: Connection, id: ConnectionId, shared: Arc<Shared>) {
    let seen = Arc::new(Seen::default());
    for _ in 0..2 {
        let Ok(stream) = connection.accept_uni().await else {
            return;
        };
        // Even the first byte of one stream can be delayed while the other is ready.
        tokio::spawn(read_stream(
            connection.clone(),
            stream,
            id,
            Arc::clone(&shared),
            Arc::clone(&seen),
        ));
    }
    if connection.accept_uni().await.is_ok() {
        unspoken(&connection, "a third stream");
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
        wire::CLIPBOARDS if !seen.clipboards.swap(true, Ordering::Relaxed) => {
            read_clipboards(&connection, &mut stream, id, &shared).await;
        }
        wire::MESSAGES | wire::CLIPBOARDS => unspoken(&connection, "duplicate stream tag"),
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
    while let Some(length) = read_length(connection, stream, wire::body_length).await {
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

async fn read_clipboards(
    connection: &Connection,
    stream: &mut RecvStream,
    id: ConnectionId,
    shared: &Shared,
) {
    while let Some(length) = read_length(connection, stream, wire::clipboard_length).await {
        let mut body = vec![0; length];
        if !read_whole(connection, stream, &mut body, "clipboard").await {
            return;
        }
        match wire::clipboard(&body) {
            Ok(copied) => shared.outlet.send(Event::ClipboardReceived {
                connection: id,
                copied,
            }),
            Err(error) => return unspoken(connection, error),
        }
    }
}

/// Checks the length before allocating or waiting for the body. A clean EOF between frames ends the reader.
async fn read_length<const N: usize>(
    connection: &Connection,
    stream: &mut RecvStream,
    length: fn([u8; N]) -> Result<usize, wire::WireError>,
) -> Option<usize> {
    let mut header = [0; N];
    match stream.read_exact(&mut header).await {
        Ok(()) => match length(header) {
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

/// Whether `buffer` was filled. A stream the other end finished too early is not Burrow; a connection that ended
/// while reading is no fault of the other end, and ends the reader quietly.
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
