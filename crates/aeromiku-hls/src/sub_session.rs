//! HLS subscriber session — serves M3U8 playlists and TS fragments to HTTP
//! clients.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use aeromiku_core::model::{StatSession, StreamId};
use aeromiku_core::session::{Session, SessionProtocol, SessionBaseType, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

// Unique key generator for HLS subscriber sessions

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("HLSSUB");

// HlsSubSession

/// A subscriber session that serves HLS content (M3U8 + TS segments) over
/// HTTP.
#[derive(Debug)]
pub struct HlsSubSession {
    unique_key: String,
    stream_id: StreamId,
    url: String,
    raw_query: String,
    remote_addr: String,
    /// Bytes written to this subscriber.
    wrote_bytes: AtomicU64,
    /// Whether any data has been written since the last `is_alive` check.
    write_alive: AtomicBool,
    /// Whether the session has been disposed.
    disposed: AtomicBool,
}

impl HlsSubSession {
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

    /// Called when TS data is sent to the subscriber.
    pub fn write_ts_data(&self, data: &[u8]) {
        // TODO: Actually send the data over the HTTP response channel
        self.wrote_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        self.write_alive.store(true, Ordering::Relaxed);
    }
}

impl Session for HlsSubSession {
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
        SessionType::HLS_SUB
    }

    fn update_stat(&self, _interval_ms: u32) {
        // TODO: Compute bitrate from wrote_bytes delta
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionProtocol::Hls.as_str().to_owned(),
            base_type: SessionBaseType::Sub.as_str().to_owned(),
            remote_addr: self.remote_addr.clone(),
            wrote_bytes_sum: self.wrote_bytes.load(Ordering::Relaxed),
            ..Default::default()
        }
    }

    fn is_alive(&self) -> (bool, bool) {
        let w = self.write_alive.swap(false, Ordering::Relaxed);
        // HLS sub sessions don't read from the client, so read is always true
        (true, w)
    }

    fn dispose(&self) {
        self.disposed.store(true, Ordering::Relaxed);
        tracing::debug!(uk = %self.unique_key, "HlsSubSession::dispose");
    }
}
