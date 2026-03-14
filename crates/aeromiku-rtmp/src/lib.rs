pub mod amf0;
pub mod chunk_reader;
pub mod chunk_divider;
pub mod handshake;
pub mod message_writer;

// RTMP protocol constants
pub const CSID_PROTOCOL_CONTROL: u32 = 2;
pub const CSID_OVER_CONNECTION: u32 = 3;
pub const CSID_OVER_STREAM: u32 = 5;

pub const MAX_HEADER_SIZE: usize = 18;
pub const MAX_TIMESTAMP_IN_MSG_HEADER: u32 = 0x00FF_FFFF;

pub const DEFAULT_CHUNK_SIZE: u32 = 128;
pub const LOCAL_CHUNK_SIZE: u32 = 4096;

// Transaction IDs
pub const TID_CLIENT_CONNECT: f64 = 1.0;
pub const TID_CLIENT_CREATE_STREAM: f64 = 2.0;
pub const TID_CLIENT_PLAY: f64 = 0.0;
pub const TID_CLIENT_PUBLISH: f64 = 0.0;

pub const MSID1: u32 = 1;
