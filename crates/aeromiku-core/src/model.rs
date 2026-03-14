use bytes::Bytes;
use serde::{Deserialize, Serialize};

// Audio/Video packet payload types

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i16)]
pub enum AvPacketPt {
    Unknown = -1,
    G711U = 0,
    G711A = 8,
    Mp2 = 14,
    Avc = 96,
    Aac = 97,
    Hevc = 98,
    Opus = 101,
}

impl AvPacketPt {
    pub fn is_audio(self) -> bool {
        matches!(self, Self::Aac | Self::G711A | Self::G711U | Self::Opus)
    }

    pub fn is_video(self) -> bool {
        matches!(self, Self::Avc | Self::Hevc)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::G711U => "g711u",
            Self::G711A => "g711a",
            Self::Mp2 => "mp2",
            Self::Avc => "h264",
            Self::Aac => "aac",
            Self::Hevc => "h265",
            Self::Opus => "opus",
        }
    }
}

// AvPacket — codec-agnostic audio/video packet

#[derive(Debug, Clone)]
pub struct AvPacket {
    pub payload_type: AvPacketPt,
    /// DTS (Decoding Timestamp) in milliseconds.
    pub timestamp: i64,
    /// PTS (Presentation Timestamp) in milliseconds.
    pub pts: i64,
    pub payload: Bytes,
}

impl AvPacket {
    pub fn is_audio(&self) -> bool {
        self.payload_type.is_audio()
    }

    pub fn is_video(&self) -> bool {
        self.payload_type.is_video()
    }
}

// RTMP message types & constants

pub mod rtmp {
    // Message Type IDs
    pub const TYPE_ID_SET_CHUNK_SIZE: u8 = 1;
    pub const TYPE_ID_ACK: u8 = 3;
    pub const TYPE_ID_USER_CONTROL: u8 = 4;
    pub const TYPE_ID_WIN_ACK_SIZE: u8 = 5;
    pub const TYPE_ID_BANDWIDTH: u8 = 6;
    pub const TYPE_ID_AUDIO: u8 = 8;
    pub const TYPE_ID_VIDEO: u8 = 9;
    pub const TYPE_ID_COMMAND_AMF3: u8 = 17;
    pub const TYPE_ID_METADATA: u8 = 18;
    pub const TYPE_ID_COMMAND_AMF0: u8 = 20;
    pub const TYPE_ID_AGGREGATE: u8 = 22;

    // User control event types
    pub const USER_CONTROL_STREAM_BEGIN: u8 = 0;
    pub const USER_CONTROL_RECORDED: u8 = 4;
    pub const USER_CONTROL_PING_REQUEST: u8 = 6;
    pub const USER_CONTROL_PING_RESPONSE: u8 = 7;

    // Video frame types (upper nibble of first byte)
    pub const FRAME_TYPE_KEY: u8 = 1;
    pub const FRAME_TYPE_INTER: u8 = 2;

    // Video codec IDs (lower nibble of first byte)
    pub const CODEC_ID_AVC: u8 = 7;
    pub const CODEC_ID_HEVC: u8 = 12;

    // AVC/HEVC packet types (second byte)
    pub const AVC_PACKET_TYPE_SEQ_HEADER: u8 = 0;
    pub const AVC_PACKET_TYPE_NALU: u8 = 1;
    pub const HEVC_PACKET_TYPE_SEQ_HEADER: u8 = AVC_PACKET_TYPE_SEQ_HEADER;
    pub const HEVC_PACKET_TYPE_NALU: u8 = AVC_PACKET_TYPE_NALU;

    // Enhanced RTMP packet types
    pub const EX_PACKET_TYPE_SEQUENCE_START: u8 = 0;
    pub const EX_PACKET_TYPE_CODED_FRAMES: u8 = 1;
    pub const EX_PACKET_TYPE_SEQUENCE_END: u8 = 2;
    pub const EX_PACKET_TYPE_CODED_FRAMES_X: u8 = 3;

    pub const EX_FRAME_TYPE_KEY_FRAME: u8 = 1;

    // Composed byte values
    pub const AVC_KEY_FRAME: u8 = (FRAME_TYPE_KEY << 4) | CODEC_ID_AVC;
    pub const HEVC_KEY_FRAME: u8 = (FRAME_TYPE_KEY << 4) | CODEC_ID_HEVC;
    pub const AVC_INTER_FRAME: u8 = (FRAME_TYPE_INTER << 4) | CODEC_ID_AVC;
    pub const HEVC_INTER_FRAME: u8 = (FRAME_TYPE_INTER << 4) | CODEC_ID_HEVC;

    // Audio codec IDs (upper nibble of first byte)
    pub const SOUND_FORMAT_G711A: u8 = 7;
    pub const SOUND_FORMAT_G711U: u8 = 8;
    pub const SOUND_FORMAT_AAC: u8 = 10;
    pub const SOUND_FORMAT_OPUS: u8 = 13;

    pub const AAC_PACKET_TYPE_SEQ_HEADER: u8 = 0;
    pub const AAC_PACKET_TYPE_RAW: u8 = 1;
}

// RtmpHeader + RtmpMsg

#[derive(Debug, Clone, Default)]
pub struct RtmpHeader {
    pub csid: u32,
    /// Message length (excluding header).
    pub msg_len: u32,
    /// Type ID (8=audio, 9=video, 18=metadata, etc).
    pub msg_type_id: u8,
    pub msg_stream_id: u32,
    /// Absolute DTS in milliseconds.
    pub timestamp_abs: u32,
}

#[derive(Debug, Clone)]
pub struct RtmpMsg {
    pub header: RtmpHeader,
    pub payload: Bytes,
}

impl RtmpMsg {
    pub fn is_enhanced(&self) -> bool {
        self.payload[0] & 0x80 != 0
    }

    pub fn video_codec_id(&self) -> u8 {
        if self.payload[0] & 0x80 == 0 {
            return self.payload[0] & 0x0F;
        }
        // Enhanced RTMP: check FourCC
        if self.payload.len() >= 5
            && self.payload[1] == b'h'
            && self.payload[2] == b'v'
            && self.payload[3] == b'c'
            && self.payload[4] == b'1'
        {
            return rtmp::CODEC_ID_HEVC;
        }
        rtmp::CODEC_ID_AVC
    }

    pub fn audio_codec_id(&self) -> u8 {
        self.payload[0] >> 4
    }

    pub fn is_avc_key_seq_header(&self) -> bool {
        self.header.msg_type_id == rtmp::TYPE_ID_VIDEO
            && self.payload[0] == rtmp::AVC_KEY_FRAME
            && self.payload[1] == rtmp::AVC_PACKET_TYPE_SEQ_HEADER
    }

    pub fn is_hevc_key_seq_header(&self) -> bool {
        if self.header.msg_type_id != rtmp::TYPE_ID_VIDEO {
            return false;
        }
        if self.payload[0] & 0x80 != 0 {
            // Enhanced RTMP
            let packet_type = self.payload[0] & 0x0F;
            self.payload.len() >= 5
                && self.payload[1] == b'h'
                && self.payload[2] == b'v'
                && self.payload[3] == b'c'
                && self.payload[4] == b'1'
                && packet_type == rtmp::EX_PACKET_TYPE_SEQUENCE_START
        } else {
            self.payload[0] == rtmp::HEVC_KEY_FRAME
                && self.payload[1] == rtmp::HEVC_PACKET_TYPE_SEQ_HEADER
        }
    }

    pub fn is_video_key_seq_header(&self) -> bool {
        self.is_avc_key_seq_header() || self.is_hevc_key_seq_header()
    }

    pub fn is_avc_key_nalu(&self) -> bool {
        self.header.msg_type_id == rtmp::TYPE_ID_VIDEO
            && self.payload[0] == rtmp::AVC_KEY_FRAME
            && self.payload[1] == rtmp::AVC_PACKET_TYPE_NALU
    }

    pub fn is_hevc_key_nalu(&self) -> bool {
        if self.header.msg_type_id != rtmp::TYPE_ID_VIDEO {
            return false;
        }
        if self.payload[0] & 0x80 != 0 {
            let frame_type = (self.payload[0] >> 4) & 0x07;
            let packet_type = self.payload[0] & 0x0F;
            frame_type == rtmp::EX_FRAME_TYPE_KEY_FRAME
                && packet_type != rtmp::EX_PACKET_TYPE_SEQUENCE_START
        } else {
            self.payload[0] == rtmp::HEVC_KEY_FRAME
                && self.payload[1] == rtmp::HEVC_PACKET_TYPE_NALU
        }
    }

    pub fn is_video_key_nalu(&self) -> bool {
        self.is_avc_key_nalu() || self.is_hevc_key_nalu()
    }

    pub fn is_aac_seq_header(&self) -> bool {
        self.header.msg_type_id == rtmp::TYPE_ID_AUDIO
            && self.audio_codec_id() == rtmp::SOUND_FORMAT_AAC
            && self.payload[1] == rtmp::AAC_PACKET_TYPE_SEQ_HEADER
    }

    /// DTS in milliseconds.
    pub fn dts(&self) -> u32 {
        self.header.timestamp_abs
    }

    /// CTS (Composition Time) in milliseconds.
    pub fn cts(&self) -> u32 {
        if self.header.msg_type_id == rtmp::TYPE_ID_AUDIO {
            return be_u24(&self.payload[2..]);
        }
        if self.payload[0] & 0x80 != 0 {
            let packet_type = self.payload[0] & 0x0F;
            match packet_type {
                rtmp::EX_PACKET_TYPE_CODED_FRAMES => be_u24(&self.payload[5..]),
                rtmp::EX_PACKET_TYPE_CODED_FRAMES_X => 0,
                _ => 0,
            }
        } else {
            be_u24(&self.payload[2..])
        }
    }

    /// PTS = DTS + CTS.
    pub fn pts(&self) -> u32 {
        self.dts() + self.cts()
    }
}

// Statistics types (serialisable for HTTP API compatibility)

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatSession {
    pub session_id: String,
    pub protocol: String,
    pub base_type: String,
    pub remote_addr: String,
    pub start_time: String,
    pub read_bytes_sum: u64,
    pub wrote_bytes_sum: u64,
    pub bitrate_kbits: i32,
    pub read_bitrate_kbits: i32,
    pub write_bitrate_kbits: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatGroup {
    pub stream_name: String,
    pub app_name: String,
    pub audio_codec: String,
    pub video_codec: String,
    pub video_width: i32,
    pub video_height: i32,
    pub stat_pub: Option<StatSession>,
    pub stat_subs: Vec<StatSession>,
    pub stat_pull: Option<StatSession>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AeroInfo {
    pub server_id: String,
    pub bin_info: String,
    pub aero_version: String,
    pub api_version: String,
    pub notify_version: String,
    pub start_time: String,
}

// Stream identification

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StreamId {
    pub app_name: String,
    pub stream_name: String,
}

impl StreamId {
    pub fn new(app_name: impl Into<String>, stream_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            stream_name: stream_name.into(),
        }
    }
}

impl std::fmt::Display for StreamId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.app_name, self.stream_name)
    }
}

// Codec string constants (for stats)

pub const AUDIO_CODEC_AAC: &str = "AAC";
pub const AUDIO_CODEC_G711U: &str = "PCMU";
pub const AUDIO_CODEC_G711A: &str = "PCMA";
pub const AUDIO_CODEC_OPUS: &str = "OPUS";

pub const VIDEO_CODEC_AVC: &str = "H264";
pub const VIDEO_CODEC_HEVC: &str = "H265";

// Helpers

#[inline]
fn be_u24(b: &[u8]) -> u32 {
    (b[0] as u32) << 16 | (b[1] as u32) << 8 | (b[2] as u32)
}
