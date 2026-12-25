//! The picture as the window keeps it: a tile that did not change is the one uploaded before.

use std::sync::Arc;

use burrow_app::port::remote_screen::{Picture, Pointer, PointerShape, Tile};
use saseon::live_picture;
use saseon::point;

/// The tiles and the pointer shown last, each beside what the window draws for it.
#[derive(Default)]
pub(super) struct Shown {
    tiles: Vec<(Arc<Tile>, live_picture::Tile)>,
    pointer: Option<(Arc<PointerShape>, live_picture::PointerShape)>,
}

impl Shown {
    /// `picture` for the window to draw. Its tiles stay in their places while its size does, so one that is the same as
    /// before is found where it was.
    pub(super) fn picture(&mut self, picture: &Picture) -> live_picture::Picture {
        let mut before = std::mem::take(&mut self.tiles).into_iter();
        self.tiles = picture
            .tiles
            .iter()
            .filter_map(|tile| match before.next() {
                Some((same, drawn)) if Arc::ptr_eq(&same, tile) => Some((same, drawn)),
                _ => Some((Arc::clone(tile), drawn(tile)?)),
            })
            .collect();
        live_picture::Picture::new(
            picture.width.into(),
            picture.height.into(),
            self.tiles.iter().map(|(_, drawn)| drawn.clone()).collect(),
        )
    }

    pub(super) fn pointer(&mut self, pointer: &Pointer) -> live_picture::Pointer {
        let shape = match pointer {
            Pointer::Arrow => return live_picture::Pointer::System,
            Pointer::Hidden => return live_picture::Pointer::Hidden,
            Pointer::Drawn(shape) => shape,
        };
        let same = self
            .pointer
            .take()
            .filter(|(before, _)| Arc::ptr_eq(before, shape));
        self.pointer = same.or_else(|| {
            let drawn = live_picture::PointerShape::new(
                shape.width.into(),
                shape.height.into(),
                point(shape.tip.0.into(), shape.tip.1.into()),
                &shape.pixels,
            )?;
            Some((Arc::clone(shape), drawn))
        });
        // One whose pixels do not fit its size is no pointer that could be drawn.
        self.pointer
            .as_ref()
            .map_or(live_picture::Pointer::System, |(_, drawn)| {
                live_picture::Pointer::Drawn(drawn.clone())
            })
    }
}

fn drawn(tile: &Tile) -> Option<live_picture::Tile> {
    live_picture::Tile::new(
        tile.left.into(),
        tile.top.into(),
        tile.width.into(),
        tile.height.into(),
        &tile.pixels,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(left: u16) -> Arc<Tile> {
        Arc::new(Tile {
            left,
            top: 0,
            width: 1,
            height: 1,
            pixels: vec![0, 0, 0, 0xff],
        })
    }

    fn picture(tiles: &[&Arc<Tile>]) -> Picture {
        Picture {
            width: 2,
            height: 1,
            tiles: tiles.iter().map(|tile| Arc::clone(tile)).collect(),
        }
    }

    #[test]
    fn a_tile_that_did_not_change_is_drawn_as_it_was() {
        let (left, right) = (tile(0), tile(1));
        let mut shown = Shown::default();
        shown.picture(&picture(&[&left, &right]));
        let before: Vec<_> = shown.tiles.iter().map(|(_, drawn)| drawn.clone()).collect();

        shown.picture(&picture(&[&left, &tile(1)]));

        let after: Vec<_> = shown.tiles.iter().map(|(_, drawn)| drawn).collect();
        assert_eq!(after[0], &before[0]);
        assert_ne!(after[1], &before[1]);
    }

    #[test]
    fn pixels_that_do_not_fit_are_left_out() {
        let short = Arc::new(Tile {
            pixels: vec![0; 3],
            ..Arc::into_inner(tile(1)).expect("the only one")
        });
        let mut shown = Shown::default();

        shown.picture(&picture(&[&tile(0), &short]));

        assert_eq!(shown.tiles.len(), 1);
    }
}
