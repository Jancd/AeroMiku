//! HLS muxer — converts RTMP messages into HLS TS fragments and M3U8 playlists.

use std::path::PathBuf;

use aeromiku_core::model::RtmpMsg;

// Configuration

/// Configuration for the HLS muxer.
#[derive(Debug, Clone)]
pub struct HlsMuxerConfig {
    /// Duration of each TS fragment in milliseconds.
    pub fragment_duration_ms: u32,
    /// Number of fragments to keep in the live playlist.
    pub fragment_num: u32,
    /// Base output directory for HLS files.
    pub out_path: PathBuf,
    /// If true, delete TS fragment files that fall out of the playlist window.
    pub cleanup_mode: bool,
}

impl Default for HlsMuxerConfig {
    fn default() -> Self {
        Self {
            fragment_duration_ms: 3000,
            fragment_num: 6,
            out_path: PathBuf::from("/tmp/aero/hls"),
            cleanup_mode: true,
        }
    }
}

// HLS Muxer

/// HLS muxer that accumulates RTMP messages and produces TS fragments.
#[derive(Debug)]
pub struct HlsMuxer {
    config: HlsMuxerConfig,
    /// Monotonically increasing fragment sequence number.
    frag_seq: u64,
    /// Accumulated duration of the current (in-progress) fragment in milliseconds.
    curr_frag_duration_ms: u32,
    /// Whether the muxer has received a video key frame (needed to start the
    /// first fragment).
    has_key_frame: bool,
    /// The stream name this muxer is attached to (for path generation).
    stream_name: String,
    // TODO: Add aeromiku_mpegts::TsMuxer once wired up
    // TODO: Add fragment buffer (BytesMut)
    // TODO: Add M3U8 playlist state
}

impl HlsMuxer {
    /// Create a new HLS muxer with the given configuration.
    pub fn new(config: HlsMuxerConfig, stream_name: String) -> Self {
        Self {
            config,
            frag_seq: 0,
            curr_frag_duration_ms: 0,
            has_key_frame: false,
            stream_name,
        }
    }

    /// Feed an RTMP message into the muxer.
    ///
    /// The muxer will remux audio/video messages into TS packets, accumulate
    /// them, and flush a new fragment when the configured duration is reached.
    pub fn feed_rtmp_msg(&mut self, msg: &RtmpMsg) {
        // TODO: Phase 2 implementation:
        // 1. Detect audio vs video from msg.header.msg_type_id
        // 2. For video: check for key frame to start new fragment
        // 3. Remux through TsMuxer into TS packets
        // 4. Accumulate into current fragment buffer
        // 5. When fragment_duration_ms is reached, flush fragment
        let _ = msg;
        tracing::trace!(
            stream = %self.stream_name,
            "HlsMuxer::feed_rtmp_msg (stub)"
        );
    }

    /// Flush the current in-progress fragment to disk and update the M3U8
    /// playlist.
    pub fn flush_fragment(&mut self) {
        // TODO: Phase 2 implementation:
        // 1. Write accumulated TS data to file via PathStrategy
        // 2. Update M3U8 playlist (add new entry, rotate old entries)
        // 3. Optionally delete stale TS files
        self.frag_seq += 1;
        self.curr_frag_duration_ms = 0;
        tracing::debug!(
            stream = %self.stream_name,
            seq = self.frag_seq,
            "HlsMuxer::flush_fragment (stub)"
        );
    }

    /// Dispose of the muxer, cleaning up any temporary files if configured.
    pub fn dispose(&mut self) {
        // TODO: Clean up remaining fragment files if cleanup_mode is enabled
        tracing::debug!(
            stream = %self.stream_name,
            "HlsMuxer::dispose (stub)"
        );
    }

    /// Returns the current fragment sequence number.
    pub fn fragment_seq(&self) -> u64 {
        self.frag_seq
    }

    /// Returns the output directory for this muxer.
    pub fn out_path(&self) -> &PathBuf {
        &self.config.out_path
    }
}
