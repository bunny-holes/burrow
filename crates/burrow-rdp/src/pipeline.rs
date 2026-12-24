//! The graphics pipeline, by which Windows sends its screen: what it may send, and who decodes it.

use ironrdp_egfx::client::{BitmapUpdate, GraphicsPipelineClient, GraphicsPipelineHandler};
use ironrdp_egfx::pdu::{
    CapabilitiesV8Flags, CapabilitiesV10Flags, CapabilitiesV81Flags, CapabilitiesV103Flags,
    CapabilitiesV104Flags, CapabilitiesV107Flags, CapabilitySet, Codec1Type,
};

use crate::cores::Cores;
use crate::h264;

pub(crate) fn client() -> GraphicsPipelineClient {
    GraphicsPipelineClient::new(Box::new(Drawing::default()), h264::decoder())
        .with_h264_decoder_factory(Box::new(h264::decoder))
        .with_progressive_tile_executor(Box::new(Cores::new()))
}

/// Says what this end takes, and counts for the log what came. The engine draws into the session's picture itself.
#[derive(Default)]
struct Drawing {
    frames: u32,
    came: Vec<Came>,
}

/// How much came in one codec. The engine says `Uncompressed` of what came in `RemoteFX` Progressive too.
#[derive(Debug)]
struct Came {
    codec: Codec1Type,
    updates: u32,
    pixels: u64,
}

impl GraphicsPipelineHandler for Drawing {
    /// Each version with all it has: H.264, and room to keep 100 MB of what was drawn before, where the engine's own
    /// list keeps 16. What is kept is not sent again.
    fn capabilities(&self) -> Vec<CapabilitySet> {
        vec![
            CapabilitySet::V10_7 {
                flags: CapabilitiesV107Flags::empty(),
            },
            CapabilitySet::V10_6 {
                flags: CapabilitiesV104Flags::empty(),
            },
            CapabilitySet::V10_5 {
                flags: CapabilitiesV104Flags::empty(),
            },
            CapabilitySet::V10_4 {
                flags: CapabilitiesV104Flags::empty(),
            },
            CapabilitySet::V10_3 {
                flags: CapabilitiesV103Flags::empty(),
            },
            CapabilitySet::V10_2 {
                flags: CapabilitiesV10Flags::empty(),
            },
            CapabilitySet::V10_1,
            CapabilitySet::V10 {
                flags: CapabilitiesV10Flags::empty(),
            },
            CapabilitySet::V8_1 {
                flags: CapabilitiesV81Flags::AVC420_ENABLED,
            },
            CapabilitySet::V8 {
                flags: CapabilitiesV8Flags::empty(),
            },
        ]
    }

    fn on_capabilities_confirmed(&mut self, capabilities: &CapabilitySet) {
        tracing::info!(?capabilities, "how the other computer sends its screen");
    }

    fn on_bitmap_updated(&mut self, update: &BitmapUpdate) {
        let pixels = u64::from(update.width) * u64::from(update.height);
        match self
            .came
            .iter_mut()
            .find(|came| came.codec == update.codec_id)
        {
            Some(came) => {
                came.updates += 1;
                came.pixels += pixels;
            }
            None => self.came.push(Came {
                codec: update.codec_id,
                updates: 1,
                pixels,
            }),
        }
    }

    fn on_frame_complete(&mut self, _: u32) {
        self.frames += 1;
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        if self.frames > 0 {
            tracing::info!(frames = self.frames, came = ?self.came, "what came of the screen");
        }
    }
}
