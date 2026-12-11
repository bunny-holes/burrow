use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::ClipboardText;

use crate::SystemClipboard;
#[cfg(target_os = "macos")]
use crate::macos::Board;
#[cfg(windows)]
use crate::windows::Board;

const POLL: Duration = Duration::from_millis(250);

pub(super) struct Watch {
    writes: mpsc::Sender<ClipboardText>,
    // Closing this gate lets stop return even while a background read waits for a system permission dialog.
    outlet: Arc<Mutex<Option<Sink<Event>>>>,
}

impl Clipboard for SystemClipboard {
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error> {
        self.stop();
        let (writes, commands) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(1);
        let outlet = Arc::new(Mutex::new(Some(sink)));
        let worker_outlet = Arc::clone(&outlet);
        thread::Builder::new()
            .name("burrow-clipboard".into())
            .spawn(move || {
                let mut board = match Board::open() {
                    Ok(board) => board,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                if ready.send(Ok(())).is_ok() {
                    watch(&mut board, &commands, &worker_outlet);
                }
            })
            .map_err(|error| Error::Failed(error.to_string()))?;
        started
            .recv()
            .map_err(|_| Error::Failed("clipboard thread ended during startup".into()))??;
        self.watch = Some(Watch { writes, outlet });
        Ok(())
    }

    fn write(&mut self, text: &ClipboardText) {
        if let Some(watch) = &self.watch {
            let _ = watch.writes.send(text.clone());
        }
    }

    fn stop(&mut self) {
        if let Some(watch) = self.watch.take() {
            *watch.outlet.lock().unwrap_or_else(PoisonError::into_inner) = None;
            // Dropping the only sender also wakes recv_timeout.
        }
    }
}

impl Drop for SystemClipboard {
    fn drop(&mut self) {
        self.stop();
    }
}

fn watch(
    board: &mut Board,
    commands: &mpsc::Receiver<ClipboardText>,
    outlet: &Mutex<Option<Sink<Event>>>,
) {
    let mut next_poll = Instant::now() + POLL;
    let mut pending = None;
    loop {
        if Instant::now() >= next_poll {
            // A steady stream of writes must not postpone checks for external copies.
            if let Some(copied) = board.poll() {
                let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(sink) = active.as_ref() {
                    sink.send(Event::Copied(copied));
                }
            }
            next_poll = Instant::now() + POLL;
        }
        match commands.recv_timeout(next_poll.saturating_duration_since(Instant::now())) {
            // Only the latest write matters while another program holds the clipboard.
            Ok(text) => pending = Some(text),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(text) = &pending {
            let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
            if active.is_none() {
                return;
            }
            if board.write_finished(text) {
                pending = None;
            }
        }
    }
}
