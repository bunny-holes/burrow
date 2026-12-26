//! The streams of a standing connection: in each direction one for the messages, in order, and one for each clipboard.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use burrow_app::port::transport::{ConnectionId, Event, Message, Pairing};
use burrow_domain::Copied;
use quinn::{Connection, ReadExactError, RecvStream, SendStream, VarInt};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{Notify, watch};

use super::{CLOSE_UNSPOKEN, Shared};
use crate::wire;

/// Above a clipboard's, which is QUIC's usual 0: whatever waits to go out, a message goes first.
const MESSAGES_FIRST: i32 = 1;
/// Ends a clipboard's stream because a newer clipboard goes instead.
const REPLACED: VarInt = VarInt::from_u32(1);
/// Ends a clipboard's stream from the other side because the core takes none of this connection any more.
pub(super) const NOT_TAKEN: VarInt = VarInt::from_u32(2);
/// The room made for a clipboard before any of it came. A length is only a claim.
const FIRST_ROOM: usize = 1 << 20;
/// How many messages an unpaired computer may send at once before its stream is paced (#188). Pairing needs only a
/// handful, and this still leaves room for moving cards before the code is typed.
const UNPAIRED_BURST: u32 = 64;
/// How often a message from an unpaired computer is read once the burst is spent: 100 a second. QUIC holds the rest in
/// the sender's window (`UNDER_WAY`) instead of letting it fill this computer's memory or slow down paired control.
const UNPAIRED_INTERVAL: Duration = Duration::from_millis(10);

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

/// The clipboard that goes out next. A newer one takes the place of one that has not begun, and nothing is kept once it
/// is on its way: a picture is large.
#[derive(Default)]
pub(super) struct Newest {
    copied: Mutex<Option<Copied>>,
    came: Notify,
}

impl Newest {
    pub(super) fn put(&self, copied: Copied) {
        *self.lock() = Some(copied);
        self.came.notify_one();
    }

    /// Returns once one waits. What waits is asked, not how often one was put: a second one can come before the first
    /// is taken, and then there is only one.
    async fn arrives(&self) {
        while self.lock().is_none() {
            self.came.notified().await;
        }
    }

    fn take(&self) -> Option<Copied> {
        self.lock().take()
    }

    fn lock(&self) -> MutexGuard<'_, Option<Copied>> {
        self.copied.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sends each clipboard on a stream of its own. A newer one ends the one still on its way, so a large picture never
/// holds up what was copied after it.
pub(super) async fn write_clipboards(connection: Connection, newest: Arc<Newest>) {
    loop {
        tokio::select! {
            () = newest.arrives() => {}
            _ = connection.closed() => return,
        }
        let Ok(mut stream) = connection.open_uni().await else {
            return;
        };
        let Some(copied) = newest.take() else {
            continue;
        };
        tokio::select! {
            () = newest.arrives() => {
                // Fails only when the stream has ended by itself, and then there is nothing to end.
                let _ = stream.reset(REPLACED);
            }
            () = write_clipboard(&mut stream, &copied) => {}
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

pub(super) async fn read_streams(
    connection: Connection,
    id: ConnectionId,
    shared: Arc<Shared>,
    pairing: watch::Receiver<Pairing>,
) {
    let seen = Arc::new(Seen::default());
    // `Standing::set_pairing` bounds how many are read at once.
    while let Ok(stream) = connection.accept_uni().await {
        // Even the first byte of one stream can be delayed while the other is ready.
        tokio::spawn(read_stream(
            connection.clone(),
            stream,
            id,
            Arc::clone(&shared),
            Arc::clone(&seen),
            pairing.clone(),
        ));
    }
}

async fn read_stream(
    connection: Connection,
    mut stream: RecvStream,
    id: ConnectionId,
    shared: Arc<Shared>,
    seen: Arc<Seen>,
    pairing: watch::Receiver<Pairing>,
) {
    let mut tag = [0];
    if !read_whole(&connection, &mut stream, &mut tag, "stream tag").await {
        return;
    }
    match tag[0] {
        wire::MESSAGES if !seen.messages.swap(true, Ordering::Relaxed) => {
            read_messages(&connection, &mut stream, id, &shared, pairing).await;
        }
        wire::MESSAGES => unspoken(&connection, "a second stream of messages"),
        wire::CLIPBOARDS => {
            let Some(copied) = read_clipboard_when_taken(&connection, &mut stream, pairing).await
            else {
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
    mut pairing: watch::Receiver<Pairing>,
) {
    let mut pacer = Pacer::new(UNPAIRED_BURST, UNPAIRED_INTERVAL);
    let mut body = [0_u8; wire::MAX_FRAME];
    while let Some(length) = read_length(connection, stream).await {
        if !read_whole(connection, stream, &mut body[..length], "message").await {
            return;
        }
        let message = match wire::message(&body[..length]) {
            Ok(message) => message,
            Err(error) => return unspoken(connection, error),
        };
        if !wait_turn(&mut pacer, &mut pairing).await {
            return;
        }
        shared.outlet.send(Event::Received {
            connection: id,
            message,
        });
    }
}

/// Waits until an unpaired connection's next message turn opens, or returns at once while paired. Returns `false` when
/// the connection has already ended.
async fn wait_turn(pacer: &mut Pacer, pairing: &mut watch::Receiver<Pairing>) -> bool {
    if *pairing.borrow() != Pairing::Unpaired {
        pacer.reset();
        return true;
    }
    while let Some(until) = pacer.take(Instant::now()) {
        tokio::select! {
            biased;
            changed = pairing.wait_for(|&now| now != Pairing::Unpaired) => {
                if changed.is_ok() {
                    pacer.reset();
                    return true;
                }
                return false;
            }
            () = tokio::time::sleep_until(until.into()) => {}
        }
    }
    true
}

/// Token-bucket pacer (GCRA) for one unpaired connection's message stream: allows `burst` messages at once, then one
/// every `interval`, never storing more than `burst` of credit across idle stretches.
struct Pacer {
    interval: Duration,
    max_lag: Duration,
    tat: Option<Instant>,
}

impl Pacer {
    const fn new(burst: u32, interval: Duration) -> Self {
        let max_lag = interval.saturating_mul(burst.saturating_sub(1));
        Self {
            interval,
            max_lag,
            tat: None,
        }
    }

    fn reset(&mut self) {
        self.tat = None;
    }

    /// Takes one turn at `now`, or returns when the next turn opens without taking it yet.
    fn take(&mut self, now: Instant) -> Option<Instant> {
        let tat = self.tat.map_or(now, |tat| tat.max(now));
        let limit = now + self.max_lag;
        if tat <= limit {
            self.tat = Some(tat + self.interval);
            None
        } else {
            Some(now + tat.duration_since(limit))
        }
    }
}

/// The clipboard on `stream`, read only while the core takes the clipboards of this connection (#143). Until then it is
/// left unread, and QUIC lets no more of it come than `UNDER_WAY`. When the core stops taking them, what came is let go
/// of and the rest is not wanted.
async fn read_clipboard_when_taken(
    connection: &Connection,
    stream: &mut RecvStream,
    mut pairing: watch::Receiver<Pairing>,
) -> Option<Copied> {
    // Fails only when the connection is over.
    pairing.wait_for(|&now| now == Pairing::OnDesk).await.ok()?;
    tokio::select! {
        copied = read_clipboard(connection, stream) => copied,
        _ = pairing.wait_for(|&now| now != Pairing::OnDesk) => {
            // Fails only when the stream has ended by itself, and then there is nothing to end.
            let _ = stream.stop(NOT_TAKEN);
            None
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

pub(super) fn unspoken(connection: &Connection, reason: impl fmt::Display) {
    tracing::warn!(
        "{} sent an invalid stream ({reason}), so its connection is closed",
        connection.remote_address()
    );
    connection.close(CLOSE_UNSPOKEN, b"unspoken");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_clipboard_waits_and_it_is_let_go_of_when_taken() {
        let newest = Newest::default();
        newest.put(Copied::from_text("one"));
        newest.put(Copied::from_text("two"));

        assert_eq!(newest.take(), Some(Copied::from_text("two")));
        assert_eq!(newest.take(), None);
    }

    #[test]
    fn one_put_before_the_last_was_taken_is_not_heard_of_twice() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let newest = Newest::default();
            newest.put(Copied::from_text("one"));
            newest.arrives().await;
            newest.put(Copied::from_text("two"));
            assert_eq!(newest.take(), Some(Copied::from_text("two")));

            let again = tokio::time::timeout(std::time::Duration::ZERO, newest.arrives());
            assert!(again.await.is_err(), "nothing more waits");
        });
    }

    #[test]
    fn pacer_allows_burst_then_paces_at_interval() {
        let mut pacer = Pacer::new(UNPAIRED_BURST, UNPAIRED_INTERVAL);
        let start = Instant::now();

        for index in 0..UNPAIRED_BURST {
            assert_eq!(pacer.take(start), None, "burst message {index}");
        }
        assert_eq!(pacer.take(start), Some(start + UNPAIRED_INTERVAL));

        let next = start + UNPAIRED_INTERVAL;
        assert_eq!(pacer.take(next), None);
        assert_eq!(pacer.take(next), Some(next + UNPAIRED_INTERVAL));

        // Staying idle refills up to the burst cap, never past it.
        let later = next + Duration::from_secs(60);
        for index in 0..UNPAIRED_BURST {
            assert_eq!(pacer.take(later), None, "refilled burst message {index}");
        }
        assert_eq!(pacer.take(later), Some(later + UNPAIRED_INTERVAL));
    }

    #[test]
    fn pacer_reset_restores_the_full_burst() {
        let mut pacer = Pacer::new(UNPAIRED_BURST, UNPAIRED_INTERVAL);
        let start = Instant::now();
        for _ in 0..UNPAIRED_BURST {
            assert_eq!(pacer.take(start), None);
        }
        assert!(pacer.take(start).is_some());

        pacer.reset();
        for index in 0..UNPAIRED_BURST {
            assert_eq!(pacer.take(start), None, "after reset {index}");
        }
        assert_eq!(pacer.take(start), Some(start + UNPAIRED_INTERVAL));
    }
}
