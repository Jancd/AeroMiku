//! PS (MPEG Program Stream) unpacker for GB28181.
//!
//! GB28181 devices typically encapsulate H.264/H.265 + G.711 inside PS
//! (Program Stream) containers, which are then transported over RTP.
//! This module unpacks PS packets to extract raw elementary stream data.

use bytes::Bytes;

// PS pack / system header / PES start codes

/// PS pack header start code: 0x000001BA
pub const PS_PACK_START_CODE: u32 = 0x000001BA;
/// PS system header start code: 0x000001BB
pub const PS_SYSTEM_HEADER_START_CODE: u32 = 0x000001BB;
/// PS program stream map start code: 0x000001BC
pub const PS_MAP_START_CODE: u32 = 0x000001BC;
/// PES video stream ID range: 0xE0..=0xEF
pub const PES_VIDEO_STREAM_ID_MIN: u8 = 0xE0;
pub const PES_VIDEO_STREAM_ID_MAX: u8 = 0xEF;
/// PES audio stream ID range: 0xC0..=0xDF
pub const PES_AUDIO_STREAM_ID_MIN: u8 = 0xC0;
pub const PES_AUDIO_STREAM_ID_MAX: u8 = 0xDF;

// Stream type constants (from PS map)

pub const STREAM_TYPE_H264: u8 = 0x1B;
pub const STREAM_TYPE_H265: u8 = 0x24;
pub const STREAM_TYPE_AAC: u8 = 0x0F;
pub const STREAM_TYPE_G711A: u8 = 0x90;
pub const STREAM_TYPE_G711U: u8 = 0x91;

// Unpacked frame

/// A single audio or video frame extracted from a PS container.
#[derive(Debug, Clone)]
pub struct PsFrame {
    /// The stream type from the PS map (e.g. STREAM_TYPE_H264).
    pub stream_type: u8,
    /// PTS in 90 kHz clock ticks.
    pub pts: u64,
    /// DTS in 90 kHz clock ticks (may equal PTS if not specified).
    pub dts: u64,
    /// Raw elementary stream payload (e.g. Annex-B NALUs for H.264).
    pub payload: Bytes,
}

// PsUnpacker

/// PS stream unpacker.
///
/// Feed raw PS data (potentially arriving in chunks from RTP) and extract
/// elementary stream frames.
#[derive(Debug)]
pub struct PsUnpacker {
    /// Accumulated PS data buffer awaiting a complete pack/PES.
    buf: Vec<u8>,
    /// Video stream type detected from the PS map.
    video_stream_type: Option<u8>,
    /// Audio stream type detected from the PS map.
    audio_stream_type: Option<u8>,
    /// Whether we've seen at least one PS map.
    has_ps_map: bool,
}

impl PsUnpacker {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(256 * 1024),
            video_stream_type: None,
            audio_stream_type: None,
            has_ps_map: false,
        }
    }

    /// Feed a chunk of PS data (typically from a de-packetized RTP payload).
    ///
    /// Returns any complete frames that were extracted.
    pub fn feed(&mut self, data: &[u8]) -> Vec<PsFrame> {
        // TODO: Phase 2 implementation:
        // 1. Append data to internal buffer
        // 2. Scan for start codes (0x000001xx)
        // 3. Parse PS pack headers (extract SCR)
        // 4. Parse system headers (optional)
        // 5. Parse PS map (extract stream types)
        // 6. Parse PES packets (extract PTS/DTS + elementary stream data)
        // 7. Return completed frames
        let _ = data;
        tracing::trace!("PsUnpacker::feed (stub), {} bytes", data.len());
        Vec::new()
    }

    /// Reset the unpacker state (e.g. on stream discontinuity).
    pub fn reset(&mut self) {
        self.buf.clear();
        self.video_stream_type = None;
        self.audio_stream_type = None;
        self.has_ps_map = false;
    }

    /// Returns the detected video stream type, if any.
    pub fn video_stream_type(&self) -> Option<u8> {
        self.video_stream_type
    }

    /// Returns the detected audio stream type, if any.
    pub fn audio_stream_type(&self) -> Option<u8> {
        self.audio_stream_type
    }
}

impl Default for PsUnpacker {
    fn default() -> Self {
        Self::new()
    }
}
