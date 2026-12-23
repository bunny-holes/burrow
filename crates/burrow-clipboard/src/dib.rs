//! A picture as the Windows clipboard keeps it for every program, a device-independent bitmap, from and to a PNG.
//! Both go row by row, so a screenful is never held a third time.

use std::io::Cursor;

use burrow_domain::{Copied, TooBig, check_pixels};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Transformations};

/// The plain header, `BITMAPINFOHEADER`. Newer ones begin the same.
const HEADER: usize = 40;
const RGB: u32 = 0;
const BIT_FIELDS: u32 = 3;
/// Where red, green and blue are in a pixel of four bytes, when the bitmap says so itself.
const MASKS: [u32; 3] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff];

/// A bitmap whose header was read and whose pixels are all there.
struct Bitmap<'a> {
    width: u32,
    height: u32,
    /// The first row in memory is the top one, not the bottom one.
    from_the_top: bool,
    bytes_in_a_pixel: usize,
    /// Every row, each `row` bytes long.
    pixels: &'a [u8],
    row: usize,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum DibError {
    #[error("a kind of bitmap Burrow does not read")]
    Unknown,
    #[error(transparent)]
    TooBig(#[from] TooBig),
    #[error("the PNG could not be written: {0}")]
    Encoding(#[from] png::EncodingError),
    #[error("the PNG could not be read: {0}")]
    Decoding(#[from] png::DecodingError),
}

impl<'a> Bitmap<'a> {
    fn read(dib: &'a [u8]) -> Result<Self, DibError> {
        let number = |at: usize| {
            let bytes = dib.get(at..at + 4)?.try_into().ok()?;
            Some(u32::from_le_bytes(bytes))
        };
        let field = |at| number(at).ok_or(DibError::Unknown);
        let header = field(0)? as usize;
        let width = field(4)?;
        let signed_height = field(8)?.cast_signed();
        let bits = field(12)? >> 16;
        let compression = field(16)?;
        let colors = field(32)? as usize;
        if header < HEADER || width == 0 || width > i32::MAX as u32 || signed_height == 0 {
            return Err(DibError::Unknown);
        }
        let masks = match (compression, bits) {
            (RGB, 24 | 32) => 0,
            (BIT_FIELDS, 32) => {
                for (number, mask) in MASKS.into_iter().enumerate() {
                    if field(HEADER + 4 * number)? != mask {
                        return Err(DibError::Unknown);
                    }
                }
                // They follow the plain header and are part of a newer one.
                if header == HEADER { 4 * MASKS.len() } else { 0 }
            }
            _ => return Err(DibError::Unknown),
        };
        let height = signed_height.unsigned_abs();
        check_pixels(width, height)?;
        let bytes_in_a_pixel = bits as usize / 8;
        let row = row_bytes(width, bytes_in_a_pixel);
        let start = colors
            .checked_mul(4)
            .and_then(|colors| colors.checked_add(header + masks))
            .ok_or(DibError::Unknown)?;
        let pixels = dib
            .get(start..)
            .and_then(|pixels| pixels.get(..row * height as usize))
            .ok_or(DibError::Unknown)?;
        Ok(Self {
            width,
            height,
            from_the_top: signed_height < 0,
            bytes_in_a_pixel,
            pixels,
            row,
        })
    }

    fn rows_from_the_top(&self) -> impl Iterator<Item = &'a [u8]> {
        let rows = self.height as usize;
        let (pixels, row, from_the_top) = (self.pixels, self.row, self.from_the_top);
        (0..rows).map(move |number| {
            let at = if from_the_top {
                number
            } else {
                rows - 1 - number
            };
            &pixels[at * row..][..row]
        })
    }
}

/// Rows of a bitmap end on a multiple of four bytes.
fn row_bytes(width: u32, bytes_in_a_pixel: usize) -> usize {
    (width as usize * bytes_in_a_pixel).next_multiple_of(4)
}

/// The PNG of a bitmap. The fourth byte of a pixel is left out: programs leave anything in it.
pub(crate) fn to_png(dib: &[u8]) -> Result<Option<Copied>, DibError> {
    let bitmap = Bitmap::read(dib)?;
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, bitmap.width, bitmap.height);
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header()?;
    let mut rows = writer.stream_writer()?;
    let mut line = vec![0; bitmap.width as usize * 3];
    for row in bitmap.rows_from_the_top() {
        let line_pixels = line.as_chunks_mut::<3>().0.iter_mut();
        if bitmap.bytes_in_a_pixel == 4 {
            for (rgb, &[b, g, r, _]) in line_pixels.zip(row.as_chunks().0) {
                *rgb = [r, g, b];
            }
        } else {
            for (rgb, &[b, g, r]) in line_pixels.zip(row.as_chunks().0) {
                *rgb = [r, g, b];
            }
        }
        std::io::Write::write_all(&mut rows, &line).map_err(png::EncodingError::from)?;
    }
    rows.finish()?;
    writer.finish()?;
    Ok(Copied::from_png(png))
}

/// The bitmap of a PNG: three bytes a pixel, on white where the picture lets something through.
pub(crate) fn from_png(png: &[u8]) -> Result<Vec<u8>, DibError> {
    let mut decoder = Decoder::new(Cursor::new(png));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut picture = decoder.read_info()?;
    let (width, height) = (picture.info().width, picture.info().height);
    check_pixels(width, height)?;
    let row = row_bytes(width, 3);
    let size = row * height as usize;
    let mut dib = Vec::with_capacity(HEADER + size);
    dib.extend(40_u32.to_le_bytes());
    dib.extend(width.to_le_bytes());
    // Above zero: the bottom row comes first, which every program reads.
    dib.extend(height.to_le_bytes());
    dib.extend(1_u16.to_le_bytes());
    dib.extend(24_u16.to_le_bytes());
    dib.resize(HEADER + size, 0);
    let (color, _) = picture.output_color_type();
    let mut lines = dib[HEADER..].chunks_exact_mut(row).rev();
    if picture.info().interlaced {
        // Its rows come in seven passes, so it is opened whole first.
        let mut whole = vec![0; picture.output_buffer_size().ok_or(DibError::Unknown)?];
        let frame = picture.next_frame(&mut whole)?;
        for (line, pixels) in lines.zip(whole.chunks_exact(frame.line_size)) {
            put_row(line, pixels, color);
        }
    } else {
        while let Some(pixels) = picture.next_row()? {
            let Some(line) = lines.next() else { break };
            put_row(line, pixels.data(), color);
        }
    }
    Ok(dib)
}

/// Writes a row of a PNG, opened to eight bits a colour, as blue, green and red.
fn put_row(line: &mut [u8], pixels: &[u8], color: ColorType) {
    let line = line.as_chunks_mut::<3>().0.iter_mut();
    match color {
        ColorType::Rgb => {
            for (bgr, &[r, g, b]) in line.zip(pixels.as_chunks().0) {
                *bgr = [b, g, r];
            }
        }
        ColorType::Rgba => {
            for (bgr, &[r, g, b, alpha]) in line.zip(pixels.as_chunks().0) {
                *bgr = [b, g, r].map(|color| on_white(color, alpha));
            }
        }
        ColorType::GrayscaleAlpha => {
            for (bgr, &[gray, alpha]) in line.zip(pixels.as_chunks().0) {
                *bgr = [on_white(gray, alpha); 3];
            }
        }
        // A palette has been opened into colours.
        ColorType::Grayscale | ColorType::Indexed => {
            for (bgr, &gray) in line.zip(pixels) {
                *bgr = [gray; 3];
            }
        }
    }
}

fn on_white(color: u8, alpha: u8) -> u8 {
    let (color, alpha) = (u32::from(color), u32::from(alpha));
    ((color * alpha + 255 * (255 - alpha) + 127) / 255) as u8
}

#[cfg(test)]
mod tests {
    use burrow_domain::Contents;

    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn header(width: i32, height: i32, bits: u16, compression: u32) -> Vec<u8> {
        let mut dib = 40_u32.to_le_bytes().to_vec();
        dib.extend(width.to_le_bytes());
        dib.extend(height.to_le_bytes());
        dib.extend(1_u16.to_le_bytes());
        dib.extend(bits.to_le_bytes());
        dib.extend(compression.to_le_bytes());
        dib.resize(HEADER, 0);
        dib
    }

    fn png_of(width: u32, color: ColorType, pixels: &[u8]) -> Vec<u8> {
        let mut png = Vec::new();
        let height = (pixels.len() / color.samples()) as u32 / width;
        let mut encoder = Encoder::new(&mut png, width, height);
        encoder.set_color(color);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder.write_header().expect("a header");
        writer.write_image_data(pixels).expect("pixels");
        writer.finish().expect("an end");
        png
    }

    /// The colours of a PNG from the top left, and its width.
    fn colors(copied: &Copied) -> (u32, Vec<u8>) {
        let Copied::Whole(Contents::Image(image)) = copied else {
            panic!("a picture");
        };
        let mut picture = Decoder::new(Cursor::new(image.as_png()))
            .read_info()
            .expect("a PNG");
        let mut pixels = vec![0; picture.output_buffer_size().expect("its size")];
        let frame = picture.next_frame(&mut pixels).expect("its pixels");
        assert_eq!(frame.color_type, ColorType::Rgb);
        (frame.width, pixels)
    }

    #[test]
    fn a_bitmap_from_the_bottom_becomes_a_png_from_the_top() {
        // Red over blue, one pixel wide: each row is padded to four bytes.
        let mut dib = header(1, 2, 24, RGB);
        dib.extend([255, 0, 0, 0, 0, 0, 255, 0]);

        let png = to_png(&dib).expect("a bitmap").expect("a PNG");

        assert_eq!(colors(&png), (1, vec![255, 0, 0, 0, 0, 255]));
    }

    #[test]
    fn a_bitmap_of_four_bytes_from_the_top_with_masks_is_read() {
        let mut dib = header(1, -2, 32, BIT_FIELDS);
        dib.extend(MASKS.iter().flat_map(|mask| mask.to_le_bytes()));
        // The fourth byte is left at nothing, as a screen capture leaves it, and the picture is not clear for it.
        dib.extend([0, 0, 255, 0, 255, 0, 0, 0]);

        let png = to_png(&dib).expect("a bitmap").expect("a PNG");

        assert_eq!(colors(&png), (1, vec![255, 0, 0, 0, 0, 255]));
    }

    #[test]
    fn a_picture_goes_there_and_back_unchanged() {
        let pixels: Vec<u8> = (0..5 * 7 * 3).map(|n| (n * 37 % 251) as u8).collect();

        let dib = from_png(&png_of(5, ColorType::Rgb, &pixels)).expect("a bitmap");
        let back = to_png(&dib).expect("a bitmap").expect("a PNG");

        assert_eq!(dib.len(), HEADER + 16 * 7);
        assert_eq!(colors(&back), (5, pixels));
    }

    #[test]
    fn what_a_picture_lets_through_is_white() {
        let clear = [0, 0, 0, 0];
        let half = [0, 0, 0, 128];
        let png = png_of(4, ColorType::Rgba, &[RED, clear, half, GREEN].concat());

        let dib = from_png(&png).expect("a bitmap");

        assert_eq!(
            dib[HEADER..],
            [0, 0, 255, 255, 255, 255, 127, 127, 127, 0, 255, 0]
        );
        let gray = from_png(&png_of(1, ColorType::GrayscaleAlpha, &[9, 255])).expect("a bitmap");
        assert_eq!(gray[HEADER..][..3], [9, 9, 9]);
        let gray = from_png(&png_of(1, ColorType::Grayscale, &[9])).expect("a bitmap");
        assert_eq!(gray[HEADER..][..3], [9, 9, 9]);
    }

    #[test]
    fn a_bitmap_burrow_does_not_read_is_refused() {
        let whole = {
            let mut dib = header(1, 1, 32, RGB);
            dib.extend(BLUE);
            dib
        };
        assert!(to_png(&whole).is_ok());
        for dib in [
            whole[..whole.len() - 1].to_vec(),
            whole[..20].to_vec(),
            header(0, 1, 32, RGB),
            header(-1, 1, 32, RGB),
            header(1, 0, 32, RGB),
            header(1, 1, 8, RGB),
            header(1, 1, 32, BIT_FIELDS),
        ] {
            assert!(matches!(to_png(&dib), Err(DibError::Unknown)));
        }
        assert!(matches!(
            to_png(&header(i32::MAX, i32::MIN, 32, RGB)),
            Err(DibError::TooBig(_))
        ));
        assert!(from_png(b"no picture").is_err());
    }
}
