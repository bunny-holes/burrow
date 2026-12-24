//! Another computer's screen, shown in a window here (`PLAN.md` §7).

use std::fmt;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// The SHA-256 of the certificate a computer's Remote Desktop shows whoever connects. It is not the key Burrow proves
/// itself with (`Fingerprint`): Windows makes and keeps this one itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CertificateDigest([u8; 32]);

impl CertificateDigest {
    pub const fn from_sha256(digest: [u8; 32]) -> Self {
        Self(digest)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Its 64 digits in lowercase hex, as certificate tools write it.
impl fmt::Debug for CertificateDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CertificateDigest({self})")
    }
}

impl fmt::Display for CertificateDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// The screen a window here has room for: how many pixels, and how large what is on it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScreenSize {
    width: u16,
    height: u16,
    scale: u16,
}

impl ScreenSize {
    /// What Remote Desktop takes for a side.
    const SIDE: RangeInclusive<u32> = 200..=8192;
    /// What it takes for a scale, in percent.
    const SCALE: RangeInclusive<u32> = 100..=500;
    /// The most pixels, 64 MB of them: one more than a 6K screen has would be a window over several.
    const PIXELS: u32 = 16 * 1024 * 1024;

    /// The size nearest to `width` by `height` pixels that a screen can have, drawn at `scale` percent. Remote Desktop
    /// takes only an even width.
    #[must_use]
    pub fn nearest(width: u32, height: u32, scale: u32) -> Self {
        let within =
            |value: u32, range: &RangeInclusive<u32>| value.clamp(*range.start(), *range.end());
        let width = within(width, &Self::SIDE) & !1;
        let height = within(height, &Self::SIDE).min(Self::PIXELS / width);
        Self {
            width: width as u16,
            height: height as u16,
            scale: within(scale, &Self::SCALE) as u16,
        }
    }

    #[must_use]
    pub fn width(self) -> u16 {
        self.width
    }

    #[must_use]
    pub fn height(self) -> u16 {
        self.height
    }

    /// In percent.
    #[must_use]
    pub fn scale(self) -> u16 {
        self.scale
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn sides(size: ScreenSize) -> (u16, u16, u16) {
        (size.width(), size.height(), size.scale())
    }

    #[test]
    fn a_size_a_screen_can_have_is_kept() {
        assert_eq!(
            sides(ScreenSize::nearest(1920, 1080, 200)),
            (1920, 1080, 200)
        );
    }

    #[test]
    fn a_window_too_small_too_large_or_odd_gets_the_nearest_screen() {
        assert_eq!(sides(ScreenSize::nearest(1, 0, 0)), (200, 200, 100));
        assert_eq!(sides(ScreenSize::nearest(1281, 721, 150)), (1280, 721, 150));
        assert_eq!(
            sides(ScreenSize::nearest(20_000, 100, 900)),
            (8192, 200, 500)
        );
    }

    #[test]
    fn a_digest_is_written_in_hex() {
        let mut bytes = [0; 32];
        (bytes[0], bytes[31]) = (0xab, 0x01);
        let written = CertificateDigest::from_sha256(bytes).to_string();
        assert!(written.starts_with("ab00") && written.ends_with("0001") && written.len() == 64);
    }

    proptest! {
        #[test]
        fn no_window_asks_for_more_than_the_most_pixels(width: u32, height: u32) {
            let size = ScreenSize::nearest(width, height, 100);
            prop_assert!(u32::from(size.width()) * u32::from(size.height()) <= ScreenSize::PIXELS);
            prop_assert!(size.width().is_multiple_of(2) && size.width() >= 200 && size.height() >= 200);
        }
    }
}
