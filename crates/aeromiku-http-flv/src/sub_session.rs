use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::io::{self, AsyncWriteExt};
use tracing::{debug, warn};

use aeromiku_core::model::{RtmpMsg, StatSession};
use aeromiku_core::session::{Session, SessionType};
use aeromiku_core::unique::UniqueKeyGenerator;

use crate::flv;

// Unique key generator for HTTP-FLV subscriber sessions

static UK_GEN: UniqueKeyGenerator = UniqueKeyGenerator::new("FLVSUB");

// SubSession

/// An HTTP-FLV subscriber session.
///
/// Wraps a tokio `AsyncWrite` half (typically the write half of a TCP stream)
/// and provides methods to write the FLV header and convert RTMP messages
/// into FLV tags for delivery over HTTP.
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
    /// Whether the session should wait for a video keyframe before forwarding.
    pub should_wait_video_key_frame: bool,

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
            "[{}] lifecycle new httpflv SubSession. remote_addr={}",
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
            should_wait_video_key_frame: true,
            wrote_bytes: AtomicU64::new(0),
            last_wrote_bytes: AtomicU64::new(0),
            write_bitrate_kbits: AtomicU64::new(0),
            write_alive: AtomicBool::new(false),
            disposed: AtomicBool::new(false),
        }
    }

    /// Write the FLV file header (13 bytes: 9-byte header + 4-byte prev-tag-size 0).
    ///
    /// This should be the very first data sent to the subscriber after the
    /// HTTP response headers.
    pub async fn write_flv_header(&mut self) -> io::Result<()> {
        let header = flv::write_flv_header(true, true);
        debug!("[{}] > W flv header ({} bytes)", self.unique_key, header.len());
        self.write_raw(&header).await
    }

    /// Convert an RTMP message to an FLV tag and write it to the subscriber.
    pub async fn write_rtmp_msg(&mut self, msg: &RtmpMsg) -> io::Result<()> {
        let tag = flv::rtmp_msg_to_flv_tag(msg);
        self.write_raw(&tag).await
    }

    /// Write raw bytes directly (used internally and for pre-packed data).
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
        SessionType::FLV_SUB
    }

    fn update_stat(&self, interval_ms: u32) {
        if interval_ms == 0 {
            return;
        }
        let curr = self.wrote_bytes.load(Ordering::Relaxed);
        let prev = self.last_wrote_bytes.swap(curr, Ordering::Relaxed);
        let diff = curr.saturating_sub(prev);
        // bits per second -> kbits per second
        let kbits = (diff * 8 * 1000) / (interval_ms as u64) / 1000;
        self.write_bitrate_kbits.store(kbits, Ordering::Relaxed);
    }

    fn get_stat(&self) -> StatSession {
        StatSession {
            session_id: self.unique_key.clone(),
            protocol: SessionType::FLV_SUB.protocol.as_str().to_owned(),
            base_type: SessionType::FLV_SUB.base_type.as_str().to_owned(),
            remote_addr: self.remote_addr.clone(),
            wrote_bytes_sum: self.wrote_bytes.load(Ordering::Relaxed),
            write_bitrate_kbits: self.write_bitrate_kbits.load(Ordering::Relaxed) as i32,
            ..Default::default()
        }
    }

    fn is_alive(&self) -> (bool, bool) {
        let w = self.write_alive.swap(false, Ordering::Relaxed);
        // HTTP-FLV sub sessions only write, never read from client.
        (false, w)
    }

    fn dispose(&self) {
        debug!("[{}] lifecycle dispose httpflv SubSession", self.unique_key);
        self.disposed.store(true, Ordering::Relaxed);
    }
}
