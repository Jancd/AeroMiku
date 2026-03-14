//! RTSP subscriber session — handles DESCRIBE + SETUP + PLAY flow.
//!
//! An RTSP subscriber pulls media from the server via RTP (interleaved or
//! UDP).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use aeromiku_core::model::{StatSession, StreamId};
use aeromiku_core::session::{Session, SessionBaseType, SessionProtocol, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

// Unique key generator

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("RTSPSUB");

// RtspSubSession

/// An RTSP subscriber session that sends media via DESCRIBE/PLAY.
#[derive(Debug)]
pub struct RtspSubSession {
    unique_key: String,
    stream_id: StreamId,
    url: String,
    raw_query: String,
    remote_addr: String,

    wrote_bytes: AtomicU64,
    write_alive: AtomicBool,
    disposed: AtomicBool,

    // TODO: SDP for DESCRIBE response
    // TODO: RTP packetizer contexts for audio/video
    // TODO: RTCP sender report state
}

impl RtspSubSession {
    pub fn new(
        stream_id: StreamId,
        url: String,
        raw_query: String,
        remote_addr: String,
    ) -> Self {
        Self {
            unique_key: UK_GEN.gen(),
            stream_id,
            url,
            raw_query,
            remote_addr,
            wrote_bytes: AtomicU64::new(0),
            write_alive: AtomicBool::new(false),
            disposed: AtomicBool::new(false),
        }
    }

    /// Handle a SETUP request for a specific track.
    pub fn handle_setup(&self, _track_id: &str, _transport: &str) {
        // TODO: Parse transport header, allocate interleaved channels or UDP
        // ports, create RTP packetizer.
        tracing::debug!(uk = %self.unique_key, "handle_setup (stub)");
    }

    /// Handle a PLAY request — start sending RTP data.
    pub fn handle_play(&self) {
        // TODO: Start sending cached key frame + subsequent frames
        tracing::debug!(uk = %self.unique_key, "handle_play (stub)");
    }

    /// Write interleaved RTP data to the TCP connection.
    pub fn write_interleaved_packet(&self, channel: u8, data: &[u8]) {
        // TODO: Frame the RTP packet with the interleaved header ($, channel,
        // length) and write to the TCP connection.
        let _ = (channel, data);
        self.wrote_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        self.write_alive.store(true, Ordering::Relaxed);
    }
}

impl Session for RtspSubSession {
    fn unique_key(&self) -> &str {
        &self.unique_key
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn app_name(&self) -> &str {
        &self.stream_id.app_name
    }

    fn stream_name(&self) -> &str {
        &self.stream_id.stream_name
    }

    fn raw_query(&self) -> &str {
        &self.raw_query
    }

    fn session_type(&self) -> SessionType {
        SessionType::RTSP_SUB
    }

    fn update_stat(&self, _interval_ms: u32) {
        // TODO: Compute bitrate from wrote_bytes delta
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionProtocol::Rtsp.as_str().to_owned(),
            base_type: SessionBaseType::Sub.as_str().to_owned(),
            remote_addr: self.remote_addr.clone(),
            wrote_bytes_sum: self.wrote_bytes.load(Ordering::Relaxed),
            ..Default::default()
        }
    }

    fn is_alive(&self) -> (bool, bool) {
        let w = self.write_alive.swap(false, Ordering::Relaxed);
        (true, w)
    }

    fn dispose(&self) {
        self.disposed.store(true, Ordering::Relaxed);
        tracing::debug!(uk = %self.unique_key, "RtspSubSession::dispose");
    }
}
