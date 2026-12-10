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

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the clipboard is {bytes} bytes, over the limit")]
pub struct TooBig {
    pub bytes: u64,
}

/// What was copied on one computer for another. Above the limit only its size travels, so the
/// receiver can tell the user why pasting did nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Text(ClipboardText),
    TooBig { bytes: u64 },
}

impl Copied {
    pub fn from_text(text: impl Into<Arc<str>>) -> Self {
        match ClipboardText::new(text) {
            Ok(text) => Self::Text(text),
            Err(TooBig { bytes }) => Self::TooBig { bytes },
        }
    }

    pub fn bytes(&self) -> u64 {
        match self {
            Self::Text(text) => text.len() as u64,
            Self::TooBig { bytes } => *bytes,
        }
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
        let Copied::Text(text) = copied else {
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
}
