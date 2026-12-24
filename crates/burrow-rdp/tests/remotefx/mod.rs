//! A whole screen in `RemoteFX` Progressive, as Windows sends one: tiles of 64 by 64 pixels, here of one colour each.

use burrow_domain::ScreenSize;
use ironrdp_graphics::progressive::{COEFFICIENTS_PER_COMPONENT, encode_first_pass, rgba_to_ycbcr};
use ironrdp_pdu::codecs::rfx::RfxRectangle;
use ironrdp_pdu::codecs::rfx::progressive::{
    ComponentCodecQuant, FLAG_DWT_REDUCE_EXTRAPOLATE, ProgressiveBlock, ProgressiveContextPdu,
    ProgressiveFrameBeginPdu, ProgressiveFrameEndPdu, ProgressiveRegion, ProgressiveSyncPdu,
    ProgressiveTile, TileSimple, encode_progressive_stream,
};

const SIDE: u16 = 64;

/// How much of each frequency Windows leaves out: more of the finer ones.
const LEFT_OUT: ComponentCodecQuant = ComponentCodecQuant {
    ll3: 6,
    hl3: 6,
    lh3: 6,
    hh3: 6,
    hl2: 7,
    lh2: 7,
    hh2: 8,
    hl1: 8,
    lh1: 8,
    hh1: 9,
};

/// A screen of `size` whose tile in each column and row has the `colour` of its place, blue first.
pub(crate) fn frame(size: ScreenSize, colour: impl Fn(u16, u16) -> [u8; 3]) -> Vec<u8> {
    let (columns, rows) = (size.width().div_ceil(SIDE), size.height().div_ceil(SIDE));
    let encoded: Vec<_> = (0..rows)
        .flat_map(|row| (0..columns).map(move |column| (column, row)))
        .map(|(column, row)| (column, row, tile(colour(column, row))))
        .collect();
    let tiles = encoded
        .iter()
        .map(|(column, row, [luma, blue, red])| {
            ProgressiveTile::Simple(TileSimple {
                quant_idx_y: 0,
                quant_idx_cb: 0,
                quant_idx_cr: 0,
                x_idx: *column,
                y_idx: *row,
                flags: 0,
                y_data: luma,
                cb_data: blue,
                cr_data: red,
                tail_data: &[],
            })
        })
        .collect();
    encode_progressive_stream(&[
        ProgressiveBlock::Sync(ProgressiveSyncPdu),
        ProgressiveBlock::Context(ProgressiveContextPdu {
            context_id: 0,
            tile_size: SIDE,
            flags: 0,
        }),
        ProgressiveBlock::FrameBegin(ProgressiveFrameBeginPdu {
            frame_index: 0,
            region_count: 1,
        }),
        ProgressiveBlock::Region(ProgressiveRegion {
            tile_size: 64,
            rects: vec![RfxRectangle {
                x: 0,
                y: 0,
                width: size.width(),
                height: size.height(),
            }],
            quant_vals: vec![LEFT_OUT],
            quant_prog_vals: vec![],
            flags: FLAG_DWT_REDUCE_EXTRAPOLATE,
            tiles,
        }),
        ProgressiveBlock::FrameEnd(ProgressiveFrameEndPdu),
    ])
    .expect("a stream that fits")
}

/// The brightness and the two colours of a tile, each encoded.
fn tile([blue, green, red]: [u8; 3]) -> [Vec<u8>; 3] {
    let pixels = [red, green, blue, 0xff].repeat(usize::from(SIDE) * usize::from(SIDE));
    let plane = || vec![0; COEFFICIENTS_PER_COMPONENT];
    let mut planes = [plane(), plane(), plane()];
    let [luma, blues, reds] = &mut planes;
    rgba_to_ycbcr(&pixels, luma, blues, reds);
    planes.map(|mut plane| {
        let mut encoded = vec![0; 8192];
        let length = encode_first_pass(
            &mut plane,
            &mut encoded,
            &LEFT_OUT,
            &ComponentCodecQuant::LOSSLESS,
            true,
        )
        .expect("a tile that fits");
        encoded.truncate(length);
        encoded
    })
}
