use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::{Contents, Copied};

use crate::SystemClipboard;
#[cfg(target_os = "macos")]
use crate::macos::Board;
#[cfg(windows)]
use crate::windows::Board;

const POLL: Duration = Duration::from_millis(250);
/// How soon the same copy again is the same act: some programs put one copy on the clipboard twice.
const SAME_ACT: Duration = Duration::from_secs(1);

pub(super) struct Watch {
    writes: mpsc::Sender<Contents>,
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

    fn write(&mut self, contents: &Contents) {
        if let Some(watch) = &self.watch {
            let _ = watch.writes.send(contents.clone());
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

/// The last copy told, kept for `SAME_ACT`.
#[derive(Default)]
struct Told(Option<(Instant, Copied)>);

impl Told {
    /// Whether `copied` is the last copy once more, at `now`. If not, it is the last copy from now on.
    fn again(&mut self, copied: &Copied, now: Instant) -> bool {
        self.forget_old(now);
        let again = self.0.as_ref().is_some_and(|(_, last)| last == copied);
        if !again {
            self.0 = Some((now, copied.clone()));
        }
        again
    }

    /// Lets go of a copy that is no longer needed: a picture is large.
    fn forget_old(&mut self, now: Instant) {
        self.0
            .take_if(|(at, _)| now.saturating_duration_since(*at) >= SAME_ACT);
    }

    fn forget(&mut self) {
        self.0 = None;
    }
}

fn watch(
    board: &mut Board,
    commands: &mpsc::Receiver<Contents>,
    outlet: &Mutex<Option<Sink<Event>>>,
) {
    let mut next_poll = Instant::now() + POLL;
    let mut pending = None;
    let mut told = Told::default();
    loop {
        if Instant::now() >= next_poll {
            told.forget_old(Instant::now());
            // A steady stream of writes must not postpone checks for external copies.
            if let Some(copied) = board.poll()
                && !told.again(&copied, Instant::now())
            {
                let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(sink) = active.as_ref() {
                    sink.send(Event::Copied(copied));
                }
            }
            next_poll = Instant::now() + POLL;
        }
        match commands.recv_timeout(next_poll.saturating_duration_since(Instant::now())) {
            Ok(contents) => {
                // Only the latest write matters while another program holds the clipboard, or while pictures came
                // faster than they could be opened.
                let newest = commands.try_iter().last().unwrap_or(contents);
                pending = board.prepare(newest);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(ready) = &pending {
            let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
            if active.is_none() {
                return;
            }
            if board.write_finished(ready) {
                pending = None;
                told.forget();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_copy_twice_in_a_row_is_told_once() {
        let mut told = Told::default();
        let start = Instant::now();
        let soon = start + SAME_ACT / 4;
        let copied = Copied::from_text("a");

        assert!(!told.again(&copied, start));
        assert!(told.again(&copied, soon));
        assert!(!told.again(&Copied::from_text("b"), soon));
        assert!(!told.again(&copied, soon));
    }

    #[test]
    fn copying_the_same_again_later_or_after_a_write_is_told() {
        let mut told = Told::default();
        let start = Instant::now();
        let copied = Copied::from_text("a");

        assert!(!told.again(&copied, start));
        assert!(!told.again(&copied, start + SAME_ACT));
        told.forget();
        assert!(!told.again(&copied, start + SAME_ACT));
    }

    #[test]
    fn a_copy_is_let_go_of_once_it_is_old() {
        let mut told = Told::default();
        let start = Instant::now();
        let _ = told.again(&Copied::from_text("a"), start);

        told.forget_old(start + SAME_ACT);

        assert!(told.0.is_none());
    }
}
