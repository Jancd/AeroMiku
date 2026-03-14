//! MPEG-TS (Transport Stream) muxing and demuxing.

pub mod crc32;
pub mod muxer;
pub mod pat;
pub mod pes;
pub mod pmt;
pub mod ts;

// Re-export key types and constants at the crate root for convenience.
pub use crc32::calc_crc32;
pub use muxer::{TsFrame, TsMuxer};
pub use pat::{pack_pat, pack_pat_default, parse_pat, PatEntry};
pub use pes::{
    pack_pes_header, parse_pes, PesHeader, AUDIO_STREAM_ID, PTS_DTS_FLAGS_BOTH,
    PTS_DTS_FLAGS_NONE, PTS_DTS_FLAGS_PTS, VIDEO_STREAM_ID,
};
pub use pmt::{pack_pmt, pack_pmt_default, parse_pmt, PmtInfo, PmtStream};
pub use ts::{
    TsAdaptation, TsHeader, ADAPTATION_FIELD_FOLLOWED, ADAPTATION_FIELD_ONLY,
    ADAPTATION_FIELD_PAYLOAD_ONLY, ADAPTATION_FIELD_RESERVED, PCR_DELAY, PID_AUDIO, PID_PAT,
    PID_PMT, PID_VIDEO, STREAM_TYPE_AAC, STREAM_TYPE_H264, STREAM_TYPE_H265,
    STREAM_TYPE_PRIVATE, STREAM_TYPE_UNKNOWN, SYNC_BYTE, TS_PACKET_SIZE,
};
