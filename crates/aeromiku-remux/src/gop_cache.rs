// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! GOP cache for compensating new subscribers.
//!
//! Provides two capabilities:
//! 1. Caches metadata, video sequence header, and AAC sequence header.
//! 2. Caches a configurable number of GOPs (Group of Pictures) in a ring buffer
//!    so that new subscribers can immediately receive the most recent keyframe(s).

use aeromiku_core::model::{rtmp, RtmpMsg};
use tracing::debug;

// Single GOP

/// A single GOP: all RTMP messages from one keyframe up to (but not including)
/// the next keyframe.
#[derive(Debug, Clone)]
struct Gop {
    data: Vec<RtmpMsg>,
}

impl Gop {
    fn new() -> Self {
        Self {
            data: Vec::with_capacity(128),
        }
    }

    fn feed(&mut self, msg: RtmpMsg) {
        self.data.push(msg);
    }

    fn clear(&mut self) {
        self.data.clear();
    }

    fn len(&self) -> usize {
        self.data.len()
    }
}

// GopCache

/// Caches metadata, sequence headers, and a ring buffer of recent GOPs.
///
/// When a new subscriber connects it can receive:
/// 1. Metadata message (if any)
/// 2. Video sequence header (SPS/PPS)
/// 3. Audio sequence header (AAC ASC)
/// 4. All messages from the cached GOPs
///
/// The ring buffer has `gop_num + 1` slots (one extra so that the
/// currently-being-written GOP does not evict a readable one until the
/// *next* keyframe arrives).
pub struct GopCache {
    /// Metadata message (with @setDataFrame).
    metadata: Option<RtmpMsg>,
    /// Video sequence header (AVC/HEVC DecoderConfigurationRecord).
    video_seq_header: Option<RtmpMsg>,
    /// AAC sequence header (AudioSpecificConfig).
    aac_seq_header: Option<RtmpMsg>,

    /// Ring buffer of GOPs.
    gop_ring: Vec<Gop>,
    /// Index of the first (oldest) readable GOP in the ring.
    gop_ring_first: usize,
    /// Index one past the last written GOP (write cursor).
    gop_ring_last: usize,
    /// Total capacity of the ring (`gop_num + 1`).
    gop_size: usize,
    /// Maximum number of frames allowed in a single GOP (0 = unlimited).
    single_gop_max_frame_num: usize,
}

impl GopCache {
    /// Create a new GOP cache.
    ///
    /// * `gop_num` -- maximum number of *complete* GOPs to cache. If 0, the
    ///   GOP-data caching feature is effectively disabled (metadata and sequence
    ///   headers are still cached).
    /// * `single_gop_max_frame_num` -- safety limit on the number of frames in
    ///   a single GOP. 0 means unlimited.
    pub fn new(gop_num: usize, single_gop_max_frame_num: usize) -> Self {
        let gop_size = gop_num + 1;
        let gop_ring = (0..gop_size).map(|_| Gop::new()).collect();
        Self {
            metadata: None,
            video_seq_header: None,
            aac_seq_header: None,
            gop_ring,
            gop_ring_first: 0,
            gop_ring_last: 0,
            gop_size,
            single_gop_max_frame_num,
        }
    }

    // Public API

    /// Feed an RTMP message into the cache.
    ///
    /// Returns `true` on success, `false` if the message was dropped because
    /// the current GOP exceeded `single_gop_max_frame_num`.
    pub fn feed(&mut self, msg: RtmpMsg) -> bool {
        match msg.header.msg_type_id {
            rtmp::TYPE_ID_METADATA => {
                // Metadata is cached separately.
                return true;
            }
            rtmp::TYPE_ID_AUDIO => {
                if msg.is_aac_seq_header() {
                    debug!(
                        "cache aac seq header, size={}",
                        msg.payload.len()
                    );
                    self.aac_seq_header = Some(msg);
                    return true;
                }
            }
            rtmp::TYPE_ID_VIDEO => {
                if msg.is_video_key_seq_header() {
                    debug!(
                        "cache video seq header, size={}",
                        msg.payload.len()
                    );
                    self.video_seq_header = Some(msg);
                    return true;
                }
            }
            _ => {}
        }

        if self.gop_size > 1 {
            if msg.is_video_key_nalu() {
                self.feed_new_gop(msg);
            } else {
                return self.feed_last_gop(msg);
            }
        }
        true
    }

    /// Store metadata explicitly (called by the group layer).
    pub fn set_metadata(&mut self, msg: RtmpMsg) {
        debug!("cache metadata, size={}", msg.payload.len());
        self.metadata = Some(msg);
    }

    /// Number of GOPs currently cached (the last one may be incomplete).
    pub fn get_gop_count(&self) -> usize {
        (self.gop_ring_last + self.gop_size - self.gop_ring_first) % self.gop_size
    }

    /// Collect all messages that a new subscriber should receive:
    /// metadata, sequence headers, and all cached GOP data.
    pub fn get_full_gop_msgs(&self) -> Vec<RtmpMsg> {
        let mut out = Vec::new();

        if let Some(ref m) = self.metadata {
            out.push(m.clone());
        }
        if let Some(ref v) = self.video_seq_header {
            out.push(v.clone());
        }
        if let Some(ref a) = self.aac_seq_header {
            out.push(a.clone());
        }

        let count = self.get_gop_count();
        for i in 0..count {
            let idx = (self.gop_ring_first + i) % self.gop_size;
            for msg in &self.gop_ring[idx].data {
                out.push(msg.clone());
            }
        }

        out
    }

    /// Get GOP data at a specific position (0-based from the oldest GOP).
    pub fn get_gop_data_at(&self, pos: usize) -> Option<&[RtmpMsg]> {
        if pos >= self.get_gop_count() {
            return None;
        }
        let idx = (self.gop_ring_first + pos) % self.gop_size;
        Some(&self.gop_ring[idx].data)
    }

    /// Clear all cached data.
    pub fn clear(&mut self) {
        self.metadata = None;
        self.video_seq_header = None;
        self.aac_seq_header = None;
        self.gop_ring_first = 0;
        self.gop_ring_last = 0;
        for g in &mut self.gop_ring {
            g.clear();
        }
    }

    // Internals

    /// Append a message to the most recent GOP.
    /// If the ring is empty (no keyframe received yet), the message is dropped.
    fn feed_last_gop(&mut self, msg: RtmpMsg) -> bool {
        if !self.is_empty() {
            let gop_pos = (self.gop_ring_last + self.gop_size - 1) % self.gop_size;
            if self.single_gop_max_frame_num == 0
                || self.gop_ring[gop_pos].len() <= self.single_gop_max_frame_num
            {
                self.gop_ring[gop_pos].feed(msg);
            } else {
                return false;
            }
        }
        true
    }

    /// Start a new GOP with the given keyframe message.
    fn feed_new_gop(&mut self, msg: RtmpMsg) {
        if self.is_full() {
            self.gop_ring_first = (self.gop_ring_first + 1) % self.gop_size;
        }
        self.gop_ring[self.gop_ring_last].clear();
        self.gop_ring[self.gop_ring_last].feed(msg);
        self.gop_ring_last = (self.gop_ring_last + 1) % self.gop_size;
    }

    fn is_full(&self) -> bool {
        (self.gop_ring_last + 1) % self.gop_size == self.gop_ring_first
    }

    fn is_empty(&self) -> bool {
        self.gop_ring_first == self.gop_ring_last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use aeromiku_core::model::RtmpHeader;

    fn make_video_key_nalu(ts: u32) -> RtmpMsg {
        // AVC keyframe NALU: first byte = 0x17 (key + AVC), second byte = 0x01 (NALU)
        let payload = Bytes::from_static(&[
            rtmp::AVC_KEY_FRAME,
            rtmp::AVC_PACKET_TYPE_NALU,
            0x00, 0x00, 0x00,
        ]);
        RtmpMsg {
            header: RtmpHeader {
                csid: 6,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_VIDEO,
                msg_stream_id: 1,
                timestamp_abs: ts,
            },
            payload,
        }
    }

    fn make_video_inter(ts: u32) -> RtmpMsg {
        let payload = Bytes::from_static(&[
            rtmp::AVC_INTER_FRAME,
            rtmp::AVC_PACKET_TYPE_NALU,
            0x00, 0x00, 0x00,
        ]);
        RtmpMsg {
            header: RtmpHeader {
                csid: 6,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_VIDEO,
                msg_stream_id: 1,
                timestamp_abs: ts,
            },
            payload,
        }
    }

    fn make_audio(ts: u32) -> RtmpMsg {
        let payload = Bytes::from_static(&[0xAF, 0x01, 0x00, 0x00]);
        RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: ts,
            },
            payload,
        }
    }

    #[test]
    fn test_empty_cache() {
        let cache = GopCache::new(2, 0);
        assert_eq!(cache.get_gop_count(), 0);
        assert!(cache.get_full_gop_msgs().is_empty());
    }

    #[test]
    fn test_single_gop() {
        let mut cache = GopCache::new(2, 0);
        cache.feed(make_video_key_nalu(0));
        cache.feed(make_video_inter(33));
        cache.feed(make_audio(21));
        assert_eq!(cache.get_gop_count(), 1);
        let msgs = cache.get_full_gop_msgs();
        assert_eq!(msgs.len(), 3);
    }

    #[test]
    fn test_gop_ring_eviction() {
        let mut cache = GopCache::new(1, 0);
        // GOP 1
        cache.feed(make_video_key_nalu(0));
        cache.feed(make_video_inter(33));
        // GOP 2 -- should evict GOP 1
        cache.feed(make_video_key_nalu(66));
        cache.feed(make_video_inter(99));
        // With gop_num=1, gop_size=2, at most 1 complete + 1 incomplete cached.
        // After two keyframes we should have exactly 1 GOP (the second, incomplete).
        // Actually: first keyframe -> ring has 1 GOP. Second keyframe -> ring is full,
        // first is evicted, ring has 1 GOP (the second).
        assert_eq!(cache.get_gop_count(), 1);
    }

    #[test]
    fn test_clear() {
        let mut cache = GopCache::new(2, 0);
        cache.feed(make_video_key_nalu(0));
        cache.feed(make_video_inter(33));
        cache.clear();
        assert_eq!(cache.get_gop_count(), 0);
        assert!(cache.get_full_gop_msgs().is_empty());
    }
}
