//! RTSP publisher session — handles ANNOUNCE + RECORD flow.
//!
//! An RTSP publisher pushes media to the server via RTP (interleaved or UDP).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use aeromiku_core::model::{StatSession, StreamId};
use aeromiku_core::session::{Session, SessionBaseType, SessionProtocol, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

// Unique key generator

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("RTSPPUB");

// RtspPubSession

/// An RTSP publisher session that receives media via ANNOUNCE/RECORD.
#[derive(Debug)]
pub struct RtspPubSession {
    unique_key: String,
    stream_id: StreamId,
    url: String,
    raw_query: String,
    remote_addr: String,

    read_bytes: AtomicU64,
    read_alive: AtomicBool,
    disposed: AtomicBool,

    // TODO: SDP context (parsed from ANNOUNCE body)
    // TODO: RTP de-interleaver / UDP receiver handles
    // TODO: Audio/video track state
}

impl RtspPubSession {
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
            read_bytes: AtomicU64::new(0),
            read_alive: AtomicBool::new(false),
            disposed: AtomicBool::new(false),
        }
    }

    /// Handle an ANNOUNCE request — parse the SDP body.
    pub fn handle_announce(&self, _sdp_body: &[u8]) {
        // TODO: Parse SDP, extract audio/video track info, create RTP
        // unpacker contexts.
        tracing::debug!(uk = %self.unique_key, "handle_announce (stub)");
    }

    /// Handle a SETUP request for a specific track.
    pub fn handle_setup(&self, _track_id: &str, _transport: &str) {
        // TODO: Parse transport header, allocate interleaved channels or
        // UDP ports.
        tracing::debug!(uk = %self.unique_key, "handle_setup (stub)");
    }

    /// Handle a RECORD request — start accepting RTP data.
    pub fn handle_record(&self) {
        // TODO: Transition session state to recording
        tracing::debug!(uk = %self.unique_key, "handle_record (stub)");
    }

    /// Feed interleaved RTP/RTCP data received on the TCP connection.
    pub fn feed_interleaved_data(&self, channel: u8, data: &[u8]) {
        // TODO: Route to appropriate RTP unpacker based on channel
        let _ = (channel, data);
        self.read_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        self.read_alive.store(true, Ordering::Relaxed);
    }
}

impl Session for RtspPubSession {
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
        SessionType::RTSP_PUB
    }

    fn update_stat(&self, _interval_ms: u32) {
        // TODO: Compute bitrate from read_bytes delta
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionProtocol::Rtsp.as_str().to_owned(),
            base_type: SessionBaseType::Pub.as_str().to_owned(),
            remote_addr: self.remote_addr.clone(),
            read_bytes_sum: self.read_bytes.load(Ordering::Relaxed),
            ..Default::default()
        }
    }

    fn is_alive(&self) -> (bool, bool) {
        let r = self.read_alive.swap(false, Ordering::Relaxed);
        (r, true)
    }

    fn dispose(&self) {
        self.disposed.store(true, Ordering::Relaxed);
        tracing::debug!(uk = %self.unique_key, "RtspPubSession::dispose");
    }
}
