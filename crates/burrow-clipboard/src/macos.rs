use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::{CLIPBOARD_LIMIT, ClipboardText, Copied};
use objc2::rc::{Retained, autoreleasepool};
use objc2::{ClassType, available, msg_send};
use objc2_app_kit::{NSPasteboard, NSPasteboardAccessBehavior, NSPasteboardTypeString};
use objc2_foundation::NSString;

use crate::formats::concealed;

// AppKit offers no change notification for the general pasteboard. Only the counter needs polling.
const POLL: Duration = Duration::from_millis(250);

use crate::SystemClipboard;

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
                let board = match autoreleasepool(|_| open()) {
                    Ok(board) => board,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                let count = board.changeCount();
                if ready.send(Ok(())).is_ok() {
                    watch(&board, count, &commands, &worker_outlet);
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

fn open() -> Result<Retained<NSPasteboard>, Error> {
    // SAFETY: generalPasteboard returns an NSPasteboard at +0. In a session without a pasteboard
    // service it can return nil, despite the nonnull annotation on the generated binding.
    let board: Option<Retained<NSPasteboard>> =
        unsafe { msg_send![NSPasteboard::class(), generalPasteboard] };
    let board =
        board.ok_or_else(|| Error::Failed("no general pasteboard in this session".into()))?;
    if available!(macos = 15.4) {
        check_access(board.accessBehavior())?;
    }
    Ok(board)
}

fn check_access(access: NSPasteboardAccessBehavior) -> Result<(), Error> {
    if access == NSPasteboardAccessBehavior::AlwaysDeny {
        return Err(Error::PermissionNeeded(
            "allow Burrow in System Settings › Privacy & Security › Paste from Other Apps".into(),
        ));
    }
    Ok(())
}

fn watch(
    board: &NSPasteboard,
    mut last: isize,
    commands: &mpsc::Receiver<ClipboardText>,
    outlet: &Mutex<Option<Sink<Event>>>,
) {
    let mut next_poll = Instant::now() + POLL;
    loop {
        if Instant::now() >= next_poll {
            // A steady stream of writes must not postpone checks for external copies.
            let copied =
                autoreleasepool(|_| read_change(&mut last, || board.changeCount(), || read(board)));
            if let Some(copied) = copied {
                let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(sink) = active.as_ref() {
                    sink.send(Event::Copied(copied));
                }
            }
            next_poll = Instant::now() + POLL;
        }
        match commands.recv_timeout(next_poll.saturating_duration_since(Instant::now())) {
            Ok(text) => {
                let active = outlet.lock().unwrap_or_else(PoisonError::into_inner);
                if active.is_none() {
                    return;
                }
                last = autoreleasepool(|_| write(board, &text));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn write(board: &NSPasteboard, text: &ClipboardText) -> isize {
    // clearContents returns our own ownership count. A later sample could already belong to another app.
    let generation = board.clearContents();
    if !board.setString_forType(&NSString::from_str(text.as_str()), text_type()) {
        tracing::warn!("clipboard text could not be written");
    }
    generation
}

// Format inspection and reading text are separate AppKit calls. Never emit text from a different
// generation than the one whose privacy markers were checked.
fn read_change(
    last: &mut isize,
    count: impl Fn() -> isize,
    read: impl FnOnce() -> Option<Copied>,
) -> Option<Copied> {
    let current = count();
    if current == *last {
        return None;
    }
    *last = current;
    let copied = read();
    if count() == current { copied } else { None }
}

fn text_type() -> &'static NSString {
    // SAFETY: AppKit defines the immutable pasteboard string type for the lifetime of the process.
    unsafe { NSPasteboardTypeString }
}

fn read(board: &NSPasteboard) -> Option<Copied> {
    let Some(types) = board.types() else {
        tracing::warn!("clipboard types could not be read");
        return None;
    };
    if concealed(types.iter().map(|name| name.to_string())) {
        tracing::debug!("skipped a concealed copy");
        return None;
    }
    if !types.containsObject(text_type()) {
        return None;
    }
    let Some(text) = board.stringForType(text_type()) else {
        tracing::warn!("clipboard text was unavailable or access was denied");
        return None;
    };
    let bytes = text.len();
    if bytes > CLIPBOARD_LIMIT {
        return Some(Copied::TooBig {
            bytes: bytes as u64,
        });
    }
    Some(Copied::from_text(text.to_string()))
}

#[cfg(test)]
mod tests;
