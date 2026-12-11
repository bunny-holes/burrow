use burrow_app::port::clipboard::Error;
use burrow_domain::{CLIPBOARD_LIMIT, ClipboardText, Copied};
use objc2::rc::{Retained, autoreleasepool};
use objc2::{ClassType, available, msg_send};
use objc2_app_kit::{NSPasteboard, NSPasteboardAccessBehavior, NSPasteboardTypeString};
use objc2_foundation::NSString;

use crate::formats::concealed;

pub(super) struct Board {
    pasteboard: Retained<NSPasteboard>,
    last: isize,
}

impl Board {
    pub(super) fn open() -> Result<Self, Error> {
        autoreleasepool(|_| {
            let pasteboard = open()?;
            let last = pasteboard.changeCount();
            Ok(Self { pasteboard, last })
        })
    }

    pub(super) fn poll(&mut self) -> Option<Copied> {
        // AppKit offers no change notification for the general pasteboard.
        autoreleasepool(|_| {
            read_change(
                &mut self.last,
                || self.pasteboard.changeCount(),
                || read(&self.pasteboard),
            )
        })
    }

    pub(super) fn write_finished(&mut self, text: &ClipboardText) -> bool {
        self.last = autoreleasepool(|_| write(&self.pasteboard, text));
        true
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
