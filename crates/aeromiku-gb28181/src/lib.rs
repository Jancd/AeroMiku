//! GB28181 protocol support.
//!
//! GB/T 28181 is a Chinese national standard for surveillance video
//! networking. This crate handles the PS (Program Stream) unpacking and
//! publisher session management for receiving GB28181 media streams.

pub mod ps_unpacker;
pub mod pub_session;

pub use ps_unpacker::PsUnpacker;
pub use pub_session::Gb28181PubSession;
