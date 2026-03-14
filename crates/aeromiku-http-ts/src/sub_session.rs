use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::io::{self, AsyncWriteExt};
use tracing::{debug, warn};

use aeromiku_core::model::StatSession;
use aeromiku_core::session::{Session, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

// Unique key generator for HTTP-TS subscriber sessions

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("TSSUB");

// SubSession

/// An HTTP-TS subscriber session.
///
/// Wraps a tokio `AsyncWrite` half (typically the write half of a TCP stream)
/// and writes raw MPEG-TS packet data directly to the subscriber over HTTP.
/// Unlike HTTP-FLV there is no container header; TS packets (188 bytes each)
/// are simply streamed as-is.
pub struct SubSession<W: AsyncWriteExt + Unpin + Send> {
    unique_key: String,
    writer: W,
    url: String,
    app_name: String,
    stream_name: String,
    raw_query: String,
    remote_addr: String,

    /// Whether this session has received any media yet.
    pub is_fresh: bool,
    /// Whether the session should wait for a TS boundary (PAT/PMT + keyframe)
    /// before forwarding.
    pub should_wait_boundary: bool,

    // Stat tracking
    wrote_bytes: AtomicU64,
    last_wrote_bytes: AtomicU64,
    write_bitrate_kbits: AtomicU64,
    write_alive: AtomicBool,
    disposed: AtomicBool,
}

impl<W: AsyncWriteExt + Unpin + Send> SubSession<W> {
    pub fn new(
        writer: W,
        url: String,
        app_name: String,
        stream_name: String,
        raw_query: String,
        remote_addr: String,
    ) -> Self {
        let unique_key = UK_GEN.gen();
        debug!(
            "[{}] lifecycle new httpts SubSession. remote_addr={}",
            unique_key, remote_addr
        );
        Self {
            unique_key,
            writer,
            url,
            app_name,
            stream_name,
            raw_query,
            remote_addr,
            is_fresh: true,
            should_wait_boundary: true,
            wrote_bytes: AtomicU64::new(0),
            last_wrote_bytes: AtomicU64::new(0),
            write_bitrate_kbits: AtomicU64::new(0),
            write_alive: AtomicBool::new(false),
            disposed: AtomicBool::new(false),
        }
    }

    /// Write raw MPEG-TS packet data to the subscriber.
    ///
    /// `data` should contain one or more complete 188-byte TS packets.
    pub async fn write_ts_packets(&mut self, data: &[u8]) -> io::Result<()> {
        self.write_raw(data).await
    }

    /// Write raw bytes directly.
    pub async fn write_raw(&mut self, data: &[u8]) -> io::Result<()> {
        if self.disposed.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "session already disposed",
            ));
        }
        match self.writer.write_all(data).await {
            Ok(()) => {
                self.wrote_bytes
                    .fetch_add(data.len() as u64, Ordering::Relaxed);
                self.write_alive.store(true, Ordering::Relaxed);
                Ok(())
            }
            Err(e) => {
                warn!("[{}] write error: {}", self.unique_key, e);
                Err(e)
            }
        }
    }

    /// Flush the underlying writer.
    pub async fn flush(&mut self) -> io::Result<()> {
        self.writer.flush().await
    }

    /// Get a reference to the underlying writer.
    pub fn writer(&self) -> &W {
        &self.writer
    }

    /// Get a mutable reference to the underlying writer.
    pub fn writer_mut(&mut self) -> &mut W {
        &mut self.writer
    }
}

// Session trait implementation

impl<W: AsyncWriteExt + Unpin + Send + Sync> Session for SubSession<W> {
    fn unique_key(&self) -> &str {
        &self.unique_key
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn app_name(&self) -> &str {
        &self.app_name
    }

    fn stream_name(&self) -> &str {
        &self.stream_name
    }

    fn raw_query(&self) -> &str {
        &self.raw_query
    }

    fn session_type(&self) -> SessionType {
        SessionType::TS_SUB
    }

    fn update_stat(&self, interval_ms: u32) {
        if interval_ms == 0 {
            return;
        }
        let curr = self.wrote_bytes.load(Ordering::Relaxed);
        let prev = self.last_wrote_bytes.swap(curr, Ordering::Relaxed);
        let diff = curr.saturating_sub(prev);
        let kbits = (diff * 8 * 1000) / (interval_ms as u64) / 1000;
        self.write_bitrate_kbits.store(kbits, Ordering::Relaxed);
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionType::TS_SUB.protocol.as_str().to_owned(),
            base_type: SessionType::TS_SUB.base_type.as_str().to_owned(),
            remote_addr: self.remote_addr.clone(),
            wrote_bytes_sum: self.wrote_bytes.load(Ordering::Relaxed),
            write_bitrate_kbits: self.write_bitrate_kbits.load(Ordering::Relaxed) as i32,
            ..Default::default()
        }
    }

    fn is_alive(&self) -> (bool, bool) {
        let w = self.write_alive.swap(false, Ordering::Relaxed);
        // HTTP-TS sub sessions only write, never read from client.
        (false, w)
    }

    fn dispose(&self) {
        debug!("[{}] lifecycle dispose httpts SubSession", self.unique_key);
        self.disposed.store(true, Ordering::Relaxed);
    }
}
