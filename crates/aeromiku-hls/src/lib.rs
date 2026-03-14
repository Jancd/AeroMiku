//! HLS (HTTP Live Streaming) muxing and session management.
//!
//! Converts RTMP messages into HLS fragments (M3U8 + TS segments).

pub mod muxer;
pub mod path_strategy;
pub mod sub_session;

pub use muxer::{HlsMuxer, HlsMuxerConfig};
pub use path_strategy::PathStrategy;
pub use sub_session::HlsSubSession;
