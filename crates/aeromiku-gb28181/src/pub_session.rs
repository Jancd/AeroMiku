//! GB28181 publisher session.
//!
//! Receives RTP/PS streams from GB28181 devices (typically surveillance
//! cameras), unpacks PS containers, and feeds elementary stream data into
//! the group.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use aeromiku_core::model::{StatSession, StreamId};
use aeromiku_core::session::{Session, SessionBaseType, SessionProtocol, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

use crate::ps_unpacker::PsUnpacker;

// Unique key generator

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("PSPUB");

// Gb28181PubSession

/// A GB28181 publisher session that receives RTP/PS streams and unpacks them
/// into audio/video elementary stream data.
#[derive(Debug)]
pub struct Gb28181PubSession {
    unique_key: String,
    stream_id: StreamId,
    url: String,
    raw_query: String,
    remote_addr: String,

    read_bytes: AtomicU64,
    read_alive: AtomicBool,
    disposed: AtomicBool,

    /// PS stream unpacker.
    ps_unpacker: std::sync::Mutex<PsUnpacker>,

    // TODO: RTP de-packetizer
    // TODO: Audio/video codec context for remuxing to AvPacket
}

impl Gb28181PubSession {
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
            ps_unpacker: std::sync::Mutex::new(PsUnpacker::new()),
        }
    }

    /// Feed raw RTP packet data.
    ///
    /// The RTP payload is expected to contain PS data. This method strips the
    /// RTP header, feeds the payload to the PS unpacker, and converts any
    /// extracted frames into `AvPacket`s for the group.
    pub fn feed_rtp_packet(&self, data: &[u8]) {
        // TODO: Phase 2 implementation:
        // 1. Parse RTP header (aeromiku-rtp-rtcp)
        // 2. Handle RTP sequence number ordering / loss detection
        // 3. Feed RTP payload into ps_unpacker
        // 4. Convert PsFrame -> AvPacket
        // 5. Deliver to group via AvPacketIngest
        let _ = data;
        self.read_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        self.read_alive.store(true, Ordering::Relaxed);
        tracing::trace!(uk = %self.unique_key, "feed_rtp_packet (stub), {} bytes", data.len());
    }
}

impl Session for Gb28181PubSession {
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
        SessionType::PS_PUB
    }

    fn update_stat(&self, _interval_ms: u32) {
        // TODO: Compute bitrate from read_bytes delta
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionProtocol::Ps.as_str().to_owned(),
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
        tracing::debug!(uk = %self.unique_key, "Gb28181PubSession::dispose");
    }
}
