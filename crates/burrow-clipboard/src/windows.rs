use std::num::NonZeroU32;

use burrow_app::port::clipboard::Error;
use burrow_domain::{ClipboardImage, ClipboardText, Contents, Copied, IMAGE_LIMIT, PIXEL_LIMIT};
use clipboard_win::formats::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use clipboard_win::{Clipboard, Unicode, is_format_avail, raw, register_format, seq_num};

use crate::dib::{self, DibError};
use crate::formats::{EXCLUDE, HISTORY, windows_concealed};

/// The name under which programs put a PNG on the clipboard as it is.
const PNG: &str = "PNG";
/// The most a bitmap within `PIXEL_LIMIT` takes, header included.
const BITMAP_LIMIT: usize = PIXEL_LIMIT as usize * 4 + 1024;

pub(super) struct Board {
    /// The clipboard's number when it was last looked at. None before the first copy since Windows started, which it
    /// counts from 0.
    last: Option<NonZeroU32>,
    png: NonZeroU32,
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
        let png = register(PNG)?;
        Ok(Self {
            last: seq_num(),
            png,
            exclude,
            history,
        })
    }

    pub(super) fn poll(&mut self) -> Option<Copied> {
        if Some(seq_num()?) == self.last {
            return None;
        }
        // Closed again before a picture is worked on, so no other program waits for that.
        self.read_change()?.into_copied()
    }

    fn read_change(&mut self) -> Option<Read> {
        // A busy clipboard leaves last untouched for the next tick. Keep it open across the
        // privacy check and the read so another program cannot replace the inspected copy.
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
        if is_format_avail(CF_UNICODETEXT) {
            let Ok(text) = clipboard_win::get::<String, _>(Unicode) else {
                tracing::warn!("clipboard text could not be read");
                return None;
            };
            return Some(Read::Ready(Copied::from_text(text)));
        }
        // The picture beside a copied file is its icon.
        if is_format_avail(CF_HDROP) {
            return None;
        }
        if is_format_avail(self.png.get()) {
            return whole(self.png.get(), IMAGE_LIMIT, Read::Png);
        }
        // Windows makes this one from every other kind of bitmap.
        if is_format_avail(CF_DIB) {
            return whole(CF_DIB, BITMAP_LIMIT, Read::Bitmap);
        }
        None
    }

    /// Opens a picture, once and before the clipboard is, however often the write has to be tried.
    #[expect(clippy::unused_self, reason = "the Mac's has the same shape")]
    pub(super) fn prepare(&self, contents: Contents) -> Option<Ready> {
        match contents {
            Contents::Text(text) => Some(Ready::Text(text)),
            Contents::Image(png) => match dib::from_png(png.as_png()) {
                Ok(bitmap) => Some(Ready::Image { png, bitmap }),
                Err(error) => {
                    tracing::warn!(%error, "a picture that came could not be opened");
                    None
                }
            },
        }
    }

    pub(super) fn write_finished(&mut self, ready: &Ready) -> bool {
        let Ok(clipboard) = Clipboard::new() else {
            return false;
        };
        let written = match ready {
            Ready::Text(text) => clipboard_win::set(Unicode, text.as_str()),
            // The PNG first: a program takes the first kind it knows, and the PNG keeps what is clear.
            Ready::Image { png, bitmap } => raw::empty()
                .and_then(|()| raw::set_without_clear(self.png.get(), png.as_png()))
                .and_then(|()| raw::set_without_clear(CF_DIB, bitmap)),
        };
        if written.is_err() {
            tracing::warn!("what came could not be put on the clipboard");
            return true;
        }
        drop(clipboard);
        // Closing publishes the completed write. An external copy between close and this
        // sample can be skipped too, just as two external copies can fall between poll ticks.
        self.last = seq_num();
        true
    }
}

/// What another computer copied, as Windows takes it.
pub(super) enum Ready {
    Text(ClipboardText),
    /// The PNG as it came, and the bitmap for the programs that know no PNG.
    Image {
        png: ClipboardImage,
        bitmap: Vec<u8>,
    },
}

/// What was read while the clipboard was open.
enum Read {
    Ready(Copied),
    Png(Vec<u8>),
    Bitmap(Vec<u8>),
}

impl Read {
    fn into_copied(self) -> Option<Copied> {
        match self {
            Self::Ready(copied) => Some(copied),
            Self::Png(png) => Copied::from_png(png),
            Self::Bitmap(bitmap) => match dib::to_png(&bitmap) {
                Ok(copied) => copied,
                Err(DibError::TooBig(too_big)) => Some(too_big.into()),
                Err(error) => {
                    tracing::warn!(%error, "a copied picture could not be read");
                    None
                }
            },
        }
    }
}

/// Everything under `format`, or only its size when that is over `limit`.
fn whole(format: u32, limit: usize, read: fn(Vec<u8>) -> Read) -> Option<Read> {
    let size = raw::size(format)?.get();
    if size > limit {
        return Some(Read::Ready(Copied::TooBig { bytes: size as u64 }));
    }
    let mut bytes = Vec::with_capacity(size);
    if raw::get_vec(format, &mut bytes).is_err() {
        tracing::warn!("a copied picture could not be read");
        return None;
    }
    Some(read(bytes))
}

fn history_flag(format: NonZeroU32) -> Option<u32> {
    let mut bytes = [0; 4];
    let read = raw::get(format.get(), &mut bytes).ok()?;
    (read == bytes.len()).then(|| u32::from_le_bytes(bytes))
}
