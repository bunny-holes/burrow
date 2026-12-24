//! H.264, in which Windows sends what moves, decoded by what this computer has for it.

#[cfg(target_os = "macos")]
mod video_toolbox;

use ironrdp_egfx::decode::H264Decoder;

/// A decoder for one stream. Without one the other computer is told so, and sends everything in its other codecs.
#[cfg(target_os = "macos")]
#[expect(clippy::unnecessary_wraps, reason = "another system may have none")]
pub(crate) fn decoder() -> Option<Box<dyn H264Decoder>> {
    Some(Box::new(video_toolbox::VideoToolbox::default()))
}

/// A decoder for one stream. Without one the other computer is told so, and sends everything in its other codecs.
#[cfg(windows)]
pub(crate) fn decoder() -> Option<Box<dyn H264Decoder>> {
    use ironrdp_egfx_native::{MediaFoundationH264Decoder, YuvMatrix};

    match MediaFoundationH264Decoder::new(YuvMatrix::Bt709Full) {
        Ok(decoder) => Some(Box::new(decoder)),
        Err(error) => {
            tracing::warn!(%error, "no H.264 here");
            None
        }
    }
}

/// None: Linux has no decoder that is always there.
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn decoder() -> Option<Box<dyn H264Decoder>> {
    None
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use ironrdp_egfx::decode::DecodedFrame;

    use super::*;

    /// Two pictures of 64 by 48 pixels, made with x264: orange on the left and blue on the right, then the other way
    /// round. The first stream uses all a byte can hold, as Windows does, and the second leaves out both ends.
    const FULL: [&str; 2] = [
        "000000016764000aac4c2223d370202014000003000400000300f23c4898460000000168e843010cb22c0000016588821d7f \
         fee6c0f9963f0998041e0d3cb6f4348a6fd8934034fea83fe1d825720b7abb8a9efa74bc0bf2669581",
        "0000000141888475fee6c0f99657371f804c12fbbd86ab48a6fd893400bbea8461dd81ed20b7abb8a9efa74bc0bf266958",
    ];
    const LIMITED: [&str; 2] = [
        "000000016764000aac4c2223d350202014000003000400000300f23c4898460000000168e843010cb22c0000016588821d7f \
         fee6c0f99634e618036718f1dc34d229bf624c4c5bfa829b074d89c82deaee2a7be9d2f02fc99a57",
        "0000000141888475fee6c0f9965651c78046bdabb7a3ad229bf624c4bb6fa82b3f74d6f482deaee2a7be9d2f02fc99a560",
    ];
    const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];
    const BLUE: [u8; 3] = [0x00, 0x40, 0xff];

    fn bytes(hex: &str) -> Vec<u8> {
        let digits: Vec<u32> = hex.chars().filter_map(|digit| digit.to_digit(16)).collect();
        digits
            .chunks(2)
            .map(|pair| u8::try_from(pair[0] * 16 + pair[1]).expect("two digits"))
            .collect()
    }

    fn is_about(picture: &DecodedFrame, x: usize, y: usize, wanted: [u8; 3]) -> bool {
        let at = (y * 64 + x) * 4;
        picture.data()[at..]
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.abs_diff(wanted) <= 6)
    }

    #[test]
    fn each_picture_is_the_one_its_bytes_hold() {
        let mut decoder = decoder().expect("this system has one");
        for (data, [left, right]) in FULL.iter().zip([[ORANGE, BLUE], [BLUE, ORANGE]]) {
            let picture = decoder.decode_yuv420(&bytes(data)).expect("a picture");
            assert_eq!((picture.width(), picture.height()), (64, 48));
            let picture = picture.to_rgba();
            for (x, y) in [(2, 2), (29, 45)] {
                assert!(is_about(&picture, x, y, left), "{x}, {y}");
                assert!(is_about(&picture, x + 32, y, right), "{x}, {y}");
            }
        }
    }

    /// A system could stretch it to all a byte holds, and then the colours would be stretched twice.
    #[test]
    fn a_stream_that_leaves_out_both_ends_comes_as_it_is() {
        let picture = decoder()
            .expect("this system has one")
            .decode_yuv420(&bytes(LIMITED[0]))
            .expect("a picture");
        // 16 and 219 times the brightness of orange.
        let luma = picture.luma_row(24).expect("a row")[8];
        assert!(luma.abs_diff(141) <= 2, "{luma}");
    }

    #[test]
    fn another_stream_follows_a_reset() {
        let mut decoder = decoder().expect("this system has one");
        decoder.decode_yuv420(&bytes(FULL[0])).expect("a picture");
        decoder.reset();
        decoder
            .decode_yuv420(&bytes(LIMITED[0]))
            .expect("a picture");
    }
}
