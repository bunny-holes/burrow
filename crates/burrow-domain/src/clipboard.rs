use std::fmt;
use std::sync::Arc;

/// The maximum UTF-8 bytes of clipboard text sent to another computer, fixed by Burrow (PLAN §5).
pub const CLIPBOARD_LIMIT: usize = 1_048_576;

/// Text small enough to share. Sending it to several computers shares the same allocation.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipboardText(Arc<str>);

impl ClipboardText {
    pub fn new(text: impl Into<Arc<str>>) -> Result<Self, TooBig> {
        let text = text.into();
        if text.len() > CLIPBOARD_LIMIT {
            return Err(TooBig {
                bytes: text.len() as u64,
            });
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Its length in UTF-8 bytes.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for ClipboardText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClipboardText")
            .field("bytes", &self.len())
            .finish()
    }
}

impl AsRef<[u8]> for ClipboardText {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// The largest picture Burrow shares, in bytes of PNG: a screenful of a 6K display with room to spare.
pub const IMAGE_LIMIT: usize = 32 * 1_048_576;

/// The most pixels a shared picture has, more than an 8K screen. A PNG of a few bytes can open into gigabytes, and the
/// computer that takes one may have to open it.
pub const PIXEL_LIMIT: u64 = 40_000_000;

/// A picture small enough to share, as the bytes of its PNG. Sending it to several computers shares the same allocation.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipboardImage(Arc<Vec<u8>>);

impl ClipboardImage {
    /// Reads only the PNG's header: that it is one, and how large the picture is.
    pub fn from_png(png: Vec<u8>) -> Result<Self, ImageRefused> {
        let (width, height) = png_size(&png).ok_or(ImageRefused::NotPng)?;
        if png.len() > IMAGE_LIMIT {
            return Err(TooBig {
                bytes: png.len() as u64,
            }
            .into());
        }
        check_pixels(width, height)?;
        Ok(Self(Arc::new(png)))
    }

    pub fn as_png(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<[u8]> for ClipboardImage {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for ClipboardImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClipboardImage")
            .field("bytes", &self.0.len())
            .finish()
    }
}

/// Whether a picture of this size is within `PIXEL_LIMIT`. One that is not is as big as its open pixels are.
pub fn check_pixels(width: u32, height: u32) -> Result<(), TooBig> {
    const BYTES_IN_A_PIXEL: u64 = 3;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > PIXEL_LIMIT {
        return Err(TooBig {
            bytes: pixels.saturating_mul(BYTES_IN_A_PIXEL),
        });
    }
    Ok(())
}

/// The width and height in a PNG's header, which is always its first chunk.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    const START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";
    let (width, rest) = png.strip_prefix(START)?.split_first_chunk()?;
    let (height, _) = rest.split_first_chunk()?;
    let size = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    (size.0 > 0 && size.1 > 0).then_some(size)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the clipboard is {bytes} bytes, over the limit")]
pub struct TooBig {
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ImageRefused {
    #[error("the picture is not a PNG")]
    NotPng,
    #[error(transparent)]
    TooBig(#[from] TooBig),
}

/// What a clipboard holds that Burrow shares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contents {
    Text(ClipboardText),
    Image(ClipboardImage),
}

impl Contents {
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Text(text) => text.len() as u64,
            Self::Image(image) => image.as_png().len() as u64,
        }
    }
}

/// What was copied on one computer for another. Above the limit only its size travels, so the
/// receiver can tell the user why pasting did nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Whole(Contents),
    TooBig { bytes: u64 },
}

impl Copied {
    pub fn from_text(text: impl Into<Arc<str>>) -> Self {
        match ClipboardText::new(text) {
            Ok(text) => Self::Whole(Contents::Text(text)),
            Err(too_big) => too_big.into(),
        }
    }

    /// Nothing when the bytes are not a PNG.
    pub fn from_png(png: Vec<u8>) -> Option<Self> {
        match ClipboardImage::from_png(png) {
            Ok(image) => Some(Self::Whole(Contents::Image(image))),
            Err(ImageRefused::TooBig(too_big)) => Some(too_big.into()),
            Err(ImageRefused::NotPng) => None,
        }
    }

    pub fn bytes(&self) -> u64 {
        match self {
            Self::Whole(contents) => contents.bytes(),
            Self::TooBig { bytes } => *bytes,
        }
    }
}

impl From<TooBig> for Copied {
    fn from(TooBig { bytes }: TooBig) -> Self {
        Self::TooBig { bytes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_includes_its_last_byte() {
        assert_eq!(CLIPBOARD_LIMIT, 1_048_576);
        let value = "x".repeat(CLIPBOARD_LIMIT);
        let copied = Copied::from_text(value.as_str());
        assert_eq!(copied.bytes(), CLIPBOARD_LIMIT as u64);
        let Copied::Whole(Contents::Text(text)) = copied else {
            panic!("the limit fits")
        };
        assert_eq!(text.as_str(), value);
        assert_eq!(text.len(), CLIPBOARD_LIMIT);
        assert!(ClipboardText::new("").expect("empty text fits").is_empty());
    }

    #[test]
    fn one_byte_over_the_limit_only_keeps_the_size() {
        let text = "x".repeat(CLIPBOARD_LIMIT + 1);
        let bytes = text.len() as u64;
        assert_eq!(ClipboardText::new(text.as_str()), Err(TooBig { bytes }));
        let copied = Copied::from_text(text);
        assert_eq!(copied, Copied::TooBig { bytes });
        assert_eq!(copied.bytes(), bytes);
    }

    #[test]
    fn the_limit_counts_utf8_bytes() {
        let text = "한".repeat(CLIPBOARD_LIMIT / 3 + 1);
        assert_eq!(Copied::from_text(text), Copied::TooBig { bytes: 1_048_578 });
        assert_eq!(Copied::from_text("한").bytes(), 3);
    }

    #[test]
    fn debug_only_tells_the_byte_count() {
        let copied = Copied::from_text("private");
        let printed = format!("{copied:?}");
        assert!(!printed.contains("private"));
        assert!(printed.contains('7'));
    }

    /// The start of a PNG of this size, padded to `bytes`: all the domain reads of one.
    fn png(width: u32, height: u32, bytes: usize) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(width.to_be_bytes());
        png.extend(height.to_be_bytes());
        png.resize(bytes, 0);
        png
    }

    #[test]
    fn a_picture_at_the_limit_is_shared_without_copying_it() {
        let bytes = png(8000, 5000, IMAGE_LIMIT);
        let place = bytes.as_ptr();
        let image = ClipboardImage::from_png(bytes).expect("the limit fits");
        assert_eq!(image.as_png().as_ptr(), place);
        assert_eq!(
            Copied::Whole(Contents::Image(image)).bytes(),
            IMAGE_LIMIT as u64
        );
    }

    #[test]
    fn a_picture_with_too_many_bytes_or_pixels_only_keeps_its_size() {
        assert_eq!(
            Copied::from_png(png(1, 1, IMAGE_LIMIT + 1)),
            Some(Copied::TooBig {
                bytes: IMAGE_LIMIT as u64 + 1
            })
        );
        assert_eq!(
            Copied::from_png(png(8001, 5000, 100)),
            Some(Copied::TooBig { bytes: 120_015_000 })
        );
        assert_eq!(
            ClipboardImage::from_png(png(u32::MAX, u32::MAX, 100)),
            Err(ImageRefused::TooBig(TooBig {
                bytes: (u64::from(u32::MAX) * u64::from(u32::MAX)).saturating_mul(3)
            }))
        );
    }

    #[test]
    fn what_is_not_a_png_is_no_picture() {
        for bytes in [
            Vec::new(),
            b"GIF89a".to_vec(),
            png(1, 1, 23),
            png(0, 5, 100),
            png(5, 0, 100),
        ] {
            assert_eq!(Copied::from_png(bytes), None);
        }
    }
}
