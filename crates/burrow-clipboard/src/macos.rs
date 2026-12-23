use burrow_app::port::clipboard::Error;
use burrow_domain::{CLIPBOARD_LIMIT, Contents, Copied, IMAGE_LIMIT, check_pixels};
use objc2::rc::{Retained, autoreleasepool};
use objc2::{ClassType, available, msg_send};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardAccessBehavior,
    NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};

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
            )?
            .into_copied()
        })
    }

    /// The pasteboard takes both kinds as they are: from a PNG the system makes the TIFF older programs ask for.
    #[expect(
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "Windows has to open a picture first, and may fail to"
    )]
    pub(super) fn prepare(&self, contents: Contents) -> Option<Contents> {
        Some(contents)
    }

    pub(super) fn write_finished(&mut self, contents: &Contents) -> bool {
        self.last = autoreleasepool(|_| write(&self.pasteboard, contents));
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

fn write(board: &NSPasteboard, contents: &Contents) -> isize {
    // clearContents returns our own ownership count. A later sample could already belong to another app.
    let generation = board.clearContents();
    let written = match contents {
        Contents::Text(text) => {
            board.setString_forType(&NSString::from_str(text.as_str()), text_type())
        }
        Contents::Image(image) => {
            board.setData_forType(Some(&NSData::with_bytes(image.as_png())), png_type())
        }
    };
    if !written {
        tracing::warn!("what came could not be put on the clipboard");
    }
    generation
}

/// What was read from the pasteboard. A TIFF is turned into a PNG only once it is sure to be the copy that was checked.
#[derive(Debug, PartialEq)]
enum Read {
    Ready(Copied),
    Tiff(Retained<NSData>),
}

impl Read {
    fn into_copied(self) -> Option<Copied> {
        match self {
            Self::Ready(copied) => Some(copied),
            Self::Tiff(tiff) => png_of(&tiff),
        }
    }
}

// Format inspection and reading the contents are separate AppKit calls. Never emit contents from a different
// generation than the one whose privacy markers were checked.
fn read_change<T>(
    last: &mut isize,
    count: impl Fn() -> isize,
    read: impl FnOnce() -> Option<T>,
) -> Option<T> {
    let current = count();
    if current == *last {
        return None;
    }
    *last = current;
    let found = read();
    if count() == current { found } else { None }
}

fn text_type() -> &'static NSString {
    // SAFETY: AppKit defines the immutable pasteboard string type for the lifetime of the process.
    unsafe { NSPasteboardTypeString }
}

fn png_type() -> &'static NSString {
    // SAFETY: AppKit defines the immutable pasteboard PNG type for the lifetime of the process.
    unsafe { NSPasteboardTypePNG }
}

fn tiff_type() -> &'static NSString {
    // SAFETY: AppKit defines the immutable pasteboard TIFF type for the lifetime of the process.
    unsafe { NSPasteboardTypeTIFF }
}

fn file_type() -> &'static NSString {
    // SAFETY: AppKit defines the immutable pasteboard file URL type for the lifetime of the process.
    unsafe { NSPasteboardTypeFileURL }
}

fn read(board: &NSPasteboard) -> Option<Read> {
    let Some(types) = board.types() else {
        tracing::warn!("clipboard types could not be read");
        return None;
    };
    if concealed(types.iter().map(|name| name.to_string())) {
        tracing::debug!("skipped a concealed copy");
        return None;
    }
    if types.containsObject(text_type()) {
        return read_text(board).map(Read::Ready);
    }
    // The picture beside a copied file is its icon.
    if types.containsObject(file_type()) {
        return None;
    }
    read_picture(board, &types)
}

fn read_text(board: &NSPasteboard) -> Option<Copied> {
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

/// A PNG as it is, and a TIFF only from a program that offers no PNG.
fn read_picture(board: &NSPasteboard, types: &NSArray<NSString>) -> Option<Read> {
    let data = |name| {
        let data = board.dataForType(name);
        if data.is_none() {
            tracing::warn!("a copied picture was unavailable or access was denied");
        }
        data
    };
    if types.containsObject(png_type()) {
        let png = data(png_type())?;
        return shared_png(&png).map(Read::Ready);
    }
    if types.containsObject(tiff_type()) {
        return data(tiff_type()).map(Read::Tiff);
    }
    None
}

/// Copies the PNG out of the pasteboard's memory unless it is too big to share.
fn shared_png(png: &NSData) -> Option<Copied> {
    if png.len() > IMAGE_LIMIT {
        return Some(Copied::TooBig {
            bytes: png.len() as u64,
        });
    }
    let copied = Copied::from_png(png.to_vec());
    if copied.is_none() {
        tracing::warn!("a copied picture says it is a PNG and is not");
    }
    copied
}

fn png_of(tiff: &NSData) -> Option<Copied> {
    let Some(picture) = NSBitmapImageRep::imageRepWithData(tiff) else {
        tracing::warn!("a copied picture could not be read");
        return None;
    };
    let side = |pixels: isize| u32::try_from(pixels).unwrap_or(u32::MAX);
    if let Err(too_big) = check_pixels(side(picture.pixelsWide()), side(picture.pixelsHigh())) {
        return Some(too_big.into());
    }
    // SAFETY: with no properties, there is none of a wrong type.
    let png = unsafe {
        picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    let Some(png) = png else {
        tracing::warn!("a copied picture could not be made into a PNG");
        return None;
    };
    shared_png(&png)
}

#[cfg(test)]
mod tests;
