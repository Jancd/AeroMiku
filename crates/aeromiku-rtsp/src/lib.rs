//! RTSP (Real Time Streaming Protocol) implementation.
//!
//! Supports both publisher (ANNOUNCE/RECORD) and subscriber (DESCRIBE/PLAY)
//! sessions.

pub mod pub_session;
pub mod rtsp;
pub mod sub_session;

pub use pub_session::RtspPubSession;
pub use rtsp::{Method, StatusCode};
pub use sub_session::RtspSubSession;
