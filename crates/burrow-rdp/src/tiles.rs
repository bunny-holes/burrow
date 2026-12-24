//! The picture as tiles, so that a change on the screen copies and draws only the part it is in.

use std::sync::Arc;

use burrow_app::port::remote_screen::{Picture, Tile};
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_pdu::geometry::{InclusiveRectangle, Rectangle as _};
use ironrdp_session::image::DecodedImage;

/// The side of a tile. A smaller one copies less for a blinking cursor, and makes more of them to draw.
const SIDE: u16 = 256;

/// What the engine draws into: the order of bytes a picture has.
pub(crate) const FORMAT: PixelFormat = PixelFormat::BgrA32;

pub(crate) struct Tiles {
    width: u16,
    height: u16,
    /// Row after row. Which are changed is noted beside each, until the next picture takes them.
    parts: Vec<(Arc<Tile>, bool)>,
    has_changed: bool,
}

impl Tiles {
    /// The tiles of a screen on which nothing is drawn yet. The first change brings all of them.
    pub(crate) fn new(width: u16, height: u16) -> Self {
        let starts = |length: u16| (0..length).step_by(SIDE.into());
        let parts = starts(height)
            .flat_map(|top| starts(width).map(move |left| (left, top)))
            .map(|(left, top)| {
                let (width, height) = (SIDE.min(width - left), SIDE.min(height - top));
                let pixels = [0, 0, 0, 0xff].repeat(usize::from(width) * usize::from(height));
                let tile = Tile {
                    left,
                    top,
                    width,
                    height,
                    pixels,
                };
                (Arc::new(tile), true)
            })
            .collect();
        Self {
            width,
            height,
            parts,
            has_changed: false,
        }
    }

    /// Notes that what is in `area` changed.
    pub(crate) fn changed(&mut self, area: &InclusiveRectangle) {
        self.has_changed = true;
        for (tile, changed) in &mut self.parts {
            let apart = area.left >= tile.left + tile.width
                || area.right < tile.left
                || area.top >= tile.top + tile.height
                || area.bottom < tile.top;
            *changed |= !apart;
        }
    }

    pub(crate) fn has_changed(&self) -> bool {
        self.has_changed
    }

    /// The picture as `image` has it now. Tiles that did not change are the ones of the picture before.
    pub(crate) fn picture(&mut self, image: &DecodedImage) -> Picture {
        self.has_changed = false;
        for (tile, changed) in &mut self.parts {
            if std::mem::take(changed) {
                *tile = Arc::new(copy(image, tile));
            }
        }
        Picture {
            width: self.width,
            height: self.height,
            tiles: self
                .parts
                .iter()
                .map(|(tile, _)| Arc::clone(tile))
                .collect(),
        }
    }
}

/// The part of `image` where `place` is.
fn copy(image: &DecodedImage, place: &Tile) -> Tile {
    let area = InclusiveRectangle {
        left: place.left,
        top: place.top,
        right: place.left + place.width - 1,
        bottom: place.top + place.height - 1,
    };
    debug_assert!(area.width() == place.width && area.height() == place.height);
    let row = usize::from(place.width) * image.bytes_per_pixel();
    let mut pixels = Vec::with_capacity(row * usize::from(place.height));
    for line in image.data_for_rect(&area).chunks(image.stride()) {
        pixels.extend_from_slice(&line[..row]);
    }
    // The engine leaves the alpha as the other computer sent it, which is often nothing at all.
    for alpha in pixels.iter_mut().skip(3).step_by(4) {
        *alpha = 0xff;
    }
    Tile {
        left: place.left,
        top: place.top,
        width: place.width,
        height: place.height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: u16, top: u16, right: u16, bottom: u16) -> InclusiveRectangle {
        InclusiveRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn tiles_cover_the_screen_once() {
        let mut tiles = Tiles::new(600, 300);
        let picture = tiles.picture(&DecodedImage::new(FORMAT, 600, 300));

        let places: Vec<_> = picture
            .tiles
            .iter()
            .map(|tile| (tile.left, tile.top, tile.width, tile.height))
            .collect();
        assert_eq!(
            places,
            [
                (0, 0, 256, 256),
                (256, 0, 256, 256),
                (512, 0, 88, 256),
                (0, 256, 256, 44),
                (256, 256, 256, 44),
                (512, 256, 88, 44),
            ]
        );
        for tile in &*picture.tiles {
            let pixels = usize::from(tile.width) * usize::from(tile.height);
            assert_eq!(tile.pixels, [0, 0, 0, 0xff].repeat(pixels));
        }
    }

    #[test]
    fn only_the_tiles_a_change_touches_are_new() {
        let image = DecodedImage::new(FORMAT, 600, 300);
        let mut tiles = Tiles::new(600, 300);
        let before = tiles.picture(&image);
        assert!(!tiles.has_changed());

        // The last pixel of the first tile and the first of the one below its right neighbour.
        tiles.changed(&area(255, 255, 256, 256));
        assert!(tiles.has_changed());
        let after = tiles.picture(&image);

        let new: Vec<_> = before
            .tiles
            .iter()
            .zip(&*after.tiles)
            .map(|(before, after)| !Arc::ptr_eq(before, after))
            .collect();
        assert_eq!(new, [true, true, false, true, true, false]);
    }
}
