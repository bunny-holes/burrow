use std::num::NonZeroU32;

use burrow_app::port::clipboard::Error;
use burrow_domain::{ClipboardText, Copied};
use clipboard_win::{Clipboard, Unicode, is_format_avail, raw, register_format, seq_num};

use crate::formats::{EXCLUDE, HISTORY, windows_concealed};

pub(super) struct Board {
    last: Option<NonZeroU32>,
    exclude: NonZeroU32,
    history: NonZeroU32,
}

impl Board {
    pub(super) fn open() -> Result<Self, Error> {
        let register = |name| {
            register_format(name)
                .ok_or_else(|| Error::Failed(format!("could not register clipboard format {name}")))
        };
        let exclude = register(EXCLUDE)?;
        let history = register(HISTORY)?;
        let last =
            seq_num().ok_or_else(|| Error::Failed("clipboard counter unavailable".into()))?;
        Ok(Self {
            last: Some(last),
            exclude,
            history,
        })
    }

    pub(super) fn poll(&mut self) -> Option<Copied> {
        if Some(seq_num()?) == self.last {
            return None;
        }
        // A busy clipboard leaves last untouched for the next tick. Keep it open across the
        // privacy check and the text read so another program cannot replace the inspected copy.
        let _clipboard = Clipboard::new().ok()?;
        self.last = Some(seq_num()?);
        let excluded = is_format_avail(self.exclude.get());
        let has_history = is_format_avail(self.history.get());
        let names = [excluded.then_some(EXCLUDE), has_history.then_some(HISTORY)];
        let history = if has_history && !excluded {
            history_flag(self.history)
        } else {
            None
        };
        if windows_concealed(names.into_iter().flatten(), history) {
            tracing::debug!("skipped a concealed copy");
            return None;
        }
        if !is_format_avail(clipboard_win::formats::CF_UNICODETEXT) {
            return None;
        }
        let Ok(text) = clipboard_win::get::<String, _>(Unicode) else {
            tracing::warn!("clipboard text could not be read");
            return None;
        };
        Some(Copied::from_text(text))
    }

    pub(super) fn write_finished(&mut self, text: &ClipboardText) -> bool {
        let Ok(clipboard) = Clipboard::new() else {
            return false;
        };
        if clipboard_win::set(Unicode, text.as_str()).is_err() {
            tracing::warn!("clipboard text could not be written");
            return true;
        }
        drop(clipboard);
        // Closing publishes the completed write. An external copy between close and this
        // sample can be skipped too, just as two external copies can fall between poll ticks.
        self.last = seq_num();
        true
    }
}

fn history_flag(format: NonZeroU32) -> Option<u32> {
    let mut bytes = [0; 4];
    let read = raw::get(format.get(), &mut bytes).ok()?;
    (read == bytes.len()).then(|| u32::from_le_bytes(bytes))
}
