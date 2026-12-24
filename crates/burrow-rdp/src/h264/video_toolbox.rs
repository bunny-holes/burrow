//! The decoder that is a part of every Mac's chip, through `VideoToolbox`.

#![expect(unsafe_code, reason = "VideoToolbox is a C library")]

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::slice;

use ironrdp_egfx::annex_b::{AccessUnit, NalUnits, nal_unit_type};
use ironrdp_egfx::decode::{DecodedFrame, DecoderError, DecoderResult, H264Decoder, Yuv420Frame};
use ironrdp_egfx::pdu::{avc_to_annex_b_into, is_avc_format};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString};
use objc2_core_media::{
    CMBlockBuffer, CMFormatDescription, CMSampleBuffer, CMTime,
    CMVideoFormatDescriptionCreateFromH264ParameterSets, kCMBlockBufferAssureMemoryNowFlag,
    kCMFormatDescriptionExtension_FullRangeVideo,
};
use objc2_core_video::{
    CVImageBuffer, CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane,
    CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight, CVPixelBufferGetHeightOfPlane,
    CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferPixelFormatTypeKey,
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
};
use objc2_video_toolbox::{
    VTDecodeFrameFlags, VTDecodeInfoFlags, VTDecompressionOutputCallbackRecord,
    VTDecompressionSession,
};

/// The kinds of units that hold a picture, among those that say something of the stream.
const SLICES: std::ops::RangeInclusive<u8> = 1..=5;

/// How many bytes before each unit say how long it is.
const LENGTH_BYTES: i32 = 4;

/// A stream and the session that decodes it.
#[derive(Default)]
pub(super) struct VideoToolbox {
    /// What the stream says of its pictures before them, by the number it gives each.
    sequence_sets: BTreeMap<u8, Vec<u8>>,
    picture_sets: BTreeMap<u8, Vec<u8>>,
    session: Option<Session>,
    /// Kept between pictures, so that one of the same size allocates nothing.
    annex_b: Vec<u8>,
    sample: Vec<u8>,
    chroma: [Vec<u8>; 2],
}

impl VideoToolbox {
    fn picture(&mut self, data: &[u8]) -> DecoderResult<CFRetained<CVPixelBuffer>> {
        let data = if is_avc_format(data) {
            avc_to_annex_b_into(data, &mut self.annex_b);
            &self.annex_b
        } else {
            data
        };
        let unit = AccessUnit::parse(data);
        let is_new = [
            keep(&mut self.sequence_sets, &unit.sps),
            keep(&mut self.picture_sets, &unit.pps),
        ];
        if is_new.contains(&true) || self.session.is_none() {
            let sets: Vec<&[u8]> = self
                .sequence_sets
                .values()
                .chain(self.picture_sets.values())
                .map(Vec::as_slice)
                .collect();
            self.session = Some(Session::new(&sets)?);
        }
        let session = self.session.as_ref().expect("made above");

        self.sample.clear();
        for unit in NalUnits::new(data) {
            if nal_unit_type(unit).is_some_and(|kind| SLICES.contains(&kind)) {
                let length = u32::try_from(unit.len())
                    .map_err(|error| DecoderError::new("a unit of the picture", error))?;
                self.sample.extend_from_slice(&length.to_be_bytes());
                self.sample.extend_from_slice(unit);
            }
        }
        let picture = session.decode(&self.sample);
        if picture.is_err() {
            // A session that failed once, as when the Mac slept, fails from then on.
            self.session = None;
        }
        picture
    }
}

/// Keeps what the stream says in `new`, and says whether any of it is another than before.
fn keep(sets: &mut BTreeMap<u8, Vec<u8>>, new: &BTreeMap<u8, &[u8]>) -> bool {
    let mut is_new = false;
    for (&id, &set) in new {
        if sets.get(&id).is_none_or(|before| before != set) {
            sets.insert(id, set.to_vec());
            is_new = true;
        }
    }
    is_new
}

impl H264Decoder for VideoToolbox {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        self.decode_yuv420(data).map(|picture| picture.to_rgba())
    }

    fn decode_yuv420(&mut self, data: &[u8]) -> DecoderResult<Yuv420Frame> {
        let mut picture = Yuv420Frame::default();
        self.decode_yuv420_into(data, &mut picture)?;
        Ok(picture)
    }

    fn decode_yuv420_into(&mut self, data: &[u8], out: &mut Yuv420Frame) -> DecoderResult<()> {
        let picture = self.picture(data)?;
        copy(&picture, &mut self.chroma, out)
    }

    fn supports_yuv420(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

struct Session {
    session: CFRetained<VTDecompressionSession>,
    format: CFRetained<CMFormatDescription>,
}

// SAFETY: `VideoToolbox` lets any thread use a session, one at a time, and the format never changes. A session is used
// only through its decoder, which one thread has at a time.
unsafe impl Send for Session {}

impl Session {
    /// A session for the stream that says `sets` of itself.
    fn new(sets: &[&[u8]]) -> DecoderResult<Self> {
        let format = format(sets)?;
        // What the stream has is what comes out: any other would be converted on its way.
        // SAFETY: the key is one of CoreMedia's own.
        let full = unsafe { format.extension(kCMFormatDescriptionExtension_FullRangeVideo) };
        let is_full = full
            .and_then(|full| full.downcast::<CFBoolean>().ok())
            .is_some_and(|full| full.as_bool());
        let kind = if is_full {
            kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
        } else {
            kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        };
        let kind = CFNumber::new_i64(kind.into());
        // SAFETY: the key is one of CoreVideo's own.
        let key: &CFString = unsafe { kCVPixelBufferPixelFormatTypeKey };
        let wanted = CFDictionary::from_slices(&[key], &[&*kind]);
        let callback = VTDecompressionOutputCallbackRecord {
            decompressionOutputCallback: Some(decoded),
            decompressionOutputRefCon: ptr::null_mut(),
        };
        let mut session = ptr::null_mut();
        // SAFETY: every argument lives through the call, and the callback takes what `decode` passes it.
        let status = unsafe {
            VTDecompressionSession::create(
                None,
                &format,
                None,
                Some(wanted.as_opaque()),
                &raw const callback,
                NonNull::from(&mut session),
            )
        };
        let session = made(status, session, "starting to decode")?;
        Ok(Self { session, format })
    }

    /// Decodes one picture, whose units have their length before them.
    fn decode(&self, sample: &[u8]) -> DecoderResult<CFRetained<CVPixelBuffer>> {
        let sample = self.sample(sample)?;
        let mut answer = Answer::default();
        // SAFETY: the sample is whole, and `answer` outlives the call that is made to `decoded`: without the flag for
        // it nothing is decoded later, and what follows waits for whatever would be.
        let status = unsafe {
            self.session.decode_frame(
                &sample,
                VTDecodeFrameFlags::empty(),
                (&raw mut answer).cast(),
                ptr::null_mut(),
            )
        };
        // SAFETY: the session is a live one.
        let waited = unsafe { self.session.wait_for_asynchronous_frames() };
        for status in [status, waited, answer.status] {
            succeeded(status, "decoding a picture")?;
        }
        answer
            .picture
            .ok_or_else(|| DecoderError::msg("no picture came out"))
    }

    fn sample(&self, data: &[u8]) -> DecoderResult<CFRetained<CMSampleBuffer>> {
        let start = NonNull::from(data).cast::<c_void>();
        let mut block = ptr::null_mut();
        // SAFETY: with no memory given it allocates `data.len()` bytes itself.
        let status = unsafe {
            CMBlockBuffer::create_with_memory_block(
                None,
                ptr::null_mut(),
                data.len(),
                None,
                ptr::null(),
                0,
                data.len(),
                kCMBlockBufferAssureMemoryNowFlag,
                NonNull::from(&mut block),
            )
        };
        let block = made(status, block, "room for a picture")?;
        // SAFETY: both are `data.len()` bytes long.
        let status = unsafe { CMBlockBuffer::replace_data_bytes(start, &block, 0, data.len()) };
        succeeded(status, "copying a picture")?;
        let mut sample = ptr::null_mut();
        let length = data.len();
        // SAFETY: one sample of `length` bytes, which are the whole block, with no times.
        let status = unsafe {
            CMSampleBuffer::create_ready(
                None,
                Some(&block),
                Some(&self.format),
                1,
                0,
                ptr::null(),
                1,
                &raw const length,
                NonNull::from(&mut sample),
            )
        };
        made(status, sample, "a picture to decode")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: nobody uses the session after this.
        unsafe { self.session.invalidate() };
    }
}

fn format(sets: &[&[u8]]) -> DecoderResult<CFRetained<CMFormatDescription>> {
    let starts: Vec<NonNull<u8>> = sets.iter().map(|&set| NonNull::from(set).cast()).collect();
    let lengths: Vec<usize> = sets.iter().map(|set| set.len()).collect();
    if sets.is_empty() {
        return Err(DecoderError::msg("the stream began without its settings"));
    }
    let mut format = ptr::null();
    // SAFETY: both lists have as many entries as are said, and none is empty: each is a unit the stream had.
    let status = unsafe {
        CMVideoFormatDescriptionCreateFromH264ParameterSets(
            None,
            sets.len(),
            NonNull::from(&*starts).cast(),
            NonNull::from(&*lengths).cast(),
            LENGTH_BYTES,
            NonNull::from(&mut format),
        )
    };
    made(status, format.cast_mut(), "reading the stream's settings")
}

/// What came of one picture.
#[derive(Default)]
struct Answer {
    status: i32,
    picture: Option<CFRetained<CVPixelBuffer>>,
}

/// `VideoToolbox` calls this with each picture it decoded, or failed to.
unsafe extern "C-unwind" fn decoded(
    _: *mut c_void,
    answer: *mut c_void,
    status: i32,
    _: VTDecodeInfoFlags,
    picture: *mut CVImageBuffer,
    _: CMTime,
    _: CMTime,
) {
    // SAFETY: `Session::decode` passes its own `Answer` and keeps it until this has returned.
    let answer = unsafe { &mut *answer.cast::<Answer>() };
    answer.status = status;
    // SAFETY: the picture is a live one during this call, and what is kept holds on to it.
    answer.picture = NonNull::new(picture).map(|picture| unsafe { CFRetained::retain(picture) });
}

/// Copies the planes of `picture` to `out`. The colours come as pairs, and go to two planes by way of `chroma`.
fn copy(
    picture: &CVPixelBuffer,
    chroma: &mut [Vec<u8>; 2],
    out: &mut Yuv420Frame,
) -> DecoderResult<()> {
    let size = |length: usize| {
        u16::try_from(length).map_err(|error| DecoderError::new("the size of a picture", error))
    };
    let width = size(CVPixelBufferGetWidth(picture))?;
    let height = size(CVPixelBufferGetHeight(picture))?;
    let picture = Locked::new(picture)?;
    let (luma, luma_stride) = picture.plane(0)?;
    let (pairs, pairs_stride) = picture.plane(1)?;
    let (across, down) = (
        usize::from(width.div_ceil(2)),
        usize::from(height.div_ceil(2)),
    );
    let [blue, red] = chroma;
    blue.resize(across * down, 0);
    red.resize(across * down, 0);
    let rows = blue
        .chunks_exact_mut(across.max(1))
        .zip(red.chunks_exact_mut(across.max(1)));
    for ((blue, red), pairs) in rows.zip(pairs.chunks_exact(pairs_stride)) {
        let (pairs, _) = pairs.as_chunks::<2>();
        for ((blue, red), pair) in blue.iter_mut().zip(red).zip(pairs) {
            [*blue, *red] = *pair;
        }
    }
    out.refill(width, height, luma, luma_stride, blue, red, across)
}

/// A picture whose pixels are in this process's memory, until it is dropped.
struct Locked<'a>(&'a CVPixelBuffer);

impl<'a> Locked<'a> {
    fn new(picture: &'a CVPixelBuffer) -> DecoderResult<Self> {
        // SAFETY: the picture is a live one, and `drop` unlocks it.
        let status =
            unsafe { CVPixelBufferLockBaseAddress(picture, CVPixelBufferLockFlags::ReadOnly) };
        succeeded(status, "reading a picture")?;
        Ok(Self(picture))
    }

    /// The bytes of a plane, and how many each of its rows takes.
    fn plane(&self, index: usize) -> DecoderResult<(&[u8], usize)> {
        let stride = CVPixelBufferGetBytesPerRowOfPlane(self.0, index);
        let rows = CVPixelBufferGetHeightOfPlane(self.0, index);
        let start = NonNull::new(CVPixelBufferGetBaseAddressOfPlane(self.0, index))
            .filter(|_| stride > 0)
            .ok_or_else(|| DecoderError::msg("a picture without its pixels"))?;
        // SAFETY: the plane has that many rows of that many bytes, and is locked for as long as `self` is.
        let bytes = unsafe { slice::from_raw_parts(start.cast::<u8>().as_ptr(), stride * rows) };
        Ok((bytes, stride))
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: it was locked the same way.
        unsafe { CVPixelBufferUnlockBaseAddress(self.0, CVPixelBufferLockFlags::ReadOnly) };
    }
}

fn succeeded(status: i32, what: &str) -> DecoderResult<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(DecoderError::msg(format!("{what}: status {status}")))
    }
}

/// What a function of the system made, which is this one's to let go of.
fn made<T: objc2_core_foundation::Type>(
    status: i32,
    made: *mut T,
    what: &str,
) -> DecoderResult<CFRetained<T>> {
    succeeded(status, what)?;
    let made = NonNull::new(made).ok_or_else(|| DecoderError::msg(what.to_owned()))?;
    // SAFETY: each function that makes something gives it to whoever called it.
    Ok(unsafe { CFRetained::from_raw(made) })
}
