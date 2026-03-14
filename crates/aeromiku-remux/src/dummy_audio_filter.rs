// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! Dummy (silence) AAC audio filter for video-only streams.
//!
//! When a publisher sends only video (no audio), many players stall or
//! exhibit poor behaviour.  This filter detects the absence of audio within
//! a configurable window and, once the threshold is exceeded, starts
//! injecting silent AAC frames alongside the video so that downstream
//! consumers always see an audio+video stream.

use aeromiku_core::model::{rtmp, RtmpHeader, RtmpMsg};
use bytes::Bytes;
use tracing::{debug, warn};

// Internal stage machine

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Waiting to decide whether audio is present.
    Analysis,
    /// Original stream contains audio -- pass through.
    Normal,
    /// No audio detected -- we are injecting dummy AAC silence.
    Dummy,
}

// AAC silence constants

/// AAC-LC, 48 kHz, stereo -- AudioSpecificConfig.
/// Composed as RTMP audio tag: 0xAF 0x00 + 2-byte ASC (0x11 0x90).
const AAC_SEQ_HEADER: &[u8] = &[0xAF, 0x00, 0x11, 0x90];

/// A minimal silent AAC frame wrapped in RTMP audio tag format.
/// 0xAF 0x01 (AAC raw) + 6 bytes of silent AAC-LC frame.
const AAC_SILENCE_FRAME: &[u8] = &[0xAF, 0x01, 0x21, 0x10, 0x04, 0x60, 0x8C, 0x1C];

// DummyAudioFilter

/// Generates silent AAC frames for video-only RTMP streams.
///
/// Usage:
/// ```ignore
/// let mut filter = DummyAudioFilter::new(2000); // wait 2 s for audio
/// filter.feed(msg, &mut |out| {
///     // forward `out` to subscribers
/// });
/// ```
pub struct DummyAudioFilter {
    /// How long (in ms) to wait for audio before switching to dummy mode.
    wait_audio_ms: u32,

    stage: Stage,
    /// Messages queued during the analysis stage.
    early_queue: Vec<RtmpMsg>,
    /// Timestamp of the first video frame seen (used to measure the wait window).
    first_video_ts: Option<u32>,
    /// Timestamp of the previously emitted (dummy) audio frame.
    prev_audio_ts: Option<u32>,

    /// Counter used to compute the ~21.3 ms AAC frame duration pattern.
    audio_count: u32,
}

impl DummyAudioFilter {
    /// Create a new filter.
    ///
    /// `wait_audio_ms` is the duration (in milliseconds) to wait for real
    /// audio data before starting to produce silence frames. A typical value
    /// is 2000 (2 seconds).
    pub fn new(wait_audio_ms: u32) -> Self {
        Self {
            wait_audio_ms,
            stage: Stage::Analysis,
            early_queue: Vec::new(),
            first_video_ts: None,
            prev_audio_ts: None,
            audio_count: 0,
        }
    }

    /// Feed an RTMP message.
    ///
    /// The callback `on_msg` is invoked (possibly multiple times) for each
    /// message that should be forwarded to downstream consumers.  During the
    /// dummy stage the filter will inject synthetic audio messages before
    /// each video message.
    pub fn feed(&mut self, msg: RtmpMsg, on_msg: &mut dyn FnMut(RtmpMsg)) {
        match self.stage {
            Stage::Analysis => self.handle_analysis(msg, on_msg),
            Stage::Normal => on_msg(msg),
            Stage::Dummy => self.handle_dummy(msg, on_msg),
        }
    }

    // Analysis stage

    fn handle_analysis(&mut self, msg: RtmpMsg, on_msg: &mut dyn FnMut(RtmpMsg)) {
        match msg.header.msg_type_id {
            rtmp::TYPE_ID_METADATA => {
                self.early_queue.push(msg);
            }
            rtmp::TYPE_ID_AUDIO => {
                // Audio detected -- flush queue and switch to normal passthrough.
                for queued in self.early_queue.drain(..) {
                    on_msg(queued);
                }
                on_msg(msg);
                self.stage = Stage::Normal;
            }
            rtmp::TYPE_ID_VIDEO => {
                // Skip seq headers for timing analysis.
                if msg.is_video_key_seq_header() {
                    self.early_queue.push(msg);
                    return;
                }

                let ts = msg.header.timestamp_abs;

                // Record first video timestamp.
                let first_ts = match self.first_video_ts {
                    Some(t) => t,
                    None => {
                        self.first_video_ts = Some(ts);
                        self.early_queue.push(msg);
                        return;
                    }
                };

                // Have we waited long enough?
                if ts.wrapping_sub(first_ts) < self.wait_audio_ms {
                    self.early_queue.push(msg);
                    return;
                }

                // Threshold reached -- switch to dummy mode.
                debug!("start producing dummy audio (no audio after {}ms)", self.wait_audio_ms);
                self.stage = Stage::Dummy;

                // Re-process all queued messages through the dummy handler.
                let queue = std::mem::take(&mut self.early_queue);
                for queued in queue {
                    self.handle_dummy(queued, on_msg);
                }
                self.handle_dummy(msg, on_msg);
            }
            _ => {
                self.early_queue.push(msg);
            }
        }
    }

    // Dummy stage

    fn handle_dummy(&mut self, msg: RtmpMsg, on_msg: &mut dyn FnMut(RtmpMsg)) {
        match msg.header.msg_type_id {
            rtmp::TYPE_ID_AUDIO => {
                // We are already producing dummy audio; discard real audio to
                // avoid parameter mismatches.
                warn!("received audio while producing dummy audio -- discarding");
            }
            rtmp::TYPE_ID_METADATA => {
                on_msg(msg);
            }
            rtmp::TYPE_ID_VIDEO => {
                if msg.is_video_key_seq_header() {
                    // Emit an AAC seq header just before the video seq header.
                    let aac_sh = self.make_aac_seq_header(msg.header.timestamp_abs);
                    on_msg(aac_sh);
                    on_msg(msg);
                    return;
                }

                let msg_ts = msg.header.timestamp_abs;

                match self.prev_audio_ts {
                    None => {
                        // First audio frame -- emit one silence frame at the video ts.
                        let a = self.make_silence_frame(msg_ts);
                        on_msg(a);
                        self.prev_audio_ts = Some(msg_ts);
                        on_msg(msg);
                    }
                    Some(prev) => {
                        // Emit silence frames to fill the gap up to this video
                        // frame's timestamp.
                        let mut ts = prev;
                        loop {
                            let next = ts + self.calc_audio_duration_ms();
                            if next > msg_ts {
                                break;
                            }
                            let a = self.make_silence_frame(next);
                            on_msg(a);
                            ts = next;
                        }
                        self.prev_audio_ts = Some(ts);
                        on_msg(msg);
                    }
                }
            }
            _ => {
                on_msg(msg);
            }
        }
    }

    // Helpers

    fn make_aac_seq_header(&self, ts: u32) -> RtmpMsg {
        RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: AAC_SEQ_HEADER.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: ts,
            },
            payload: Bytes::from_static(AAC_SEQ_HEADER),
        }
    }

    fn make_silence_frame(&mut self, ts: u32) -> RtmpMsg {
        self.audio_count += 1;
        RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: AAC_SILENCE_FRAME.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: ts,
            },
            payload: Bytes::from_static(AAC_SILENCE_FRAME),
        }
    }

    /// AAC-LC at 48 kHz gives ~21.3 ms per frame (1024 samples / 48000).
    /// The Go implementation alternates 21/21/22 to average out correctly.
    fn calc_audio_duration_ms(&self) -> u32 {
        let v = self.audio_count % 3;
        if v == 1 || v == 2 {
            21
        } else {
            22
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_video_key_nalu(ts: u32) -> RtmpMsg {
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

    fn make_video_seq_header(ts: u32) -> RtmpMsg {
        let payload = Bytes::from_static(&[
            rtmp::AVC_KEY_FRAME,
            rtmp::AVC_PACKET_TYPE_SEQ_HEADER,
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
    fn test_normal_stage_when_audio_present() {
        let mut filter = DummyAudioFilter::new(2000);
        let mut output = Vec::new();
        filter.feed(make_video_seq_header(0), &mut |m| output.push(m));
        filter.feed(make_audio(0), &mut |m| output.push(m));
        // Should have flushed the queued video seq header + the audio msg.
        assert_eq!(output.len(), 2);
        assert_eq!(filter.stage, Stage::Normal);
    }

    #[test]
    fn test_dummy_stage_when_no_audio() {
        let mut filter = DummyAudioFilter::new(100);
        let mut output = Vec::new();

        filter.feed(make_video_seq_header(0), &mut |m| output.push(m));
        filter.feed(make_video_key_nalu(0), &mut |m| output.push(m));
        // Still within the wait window.
        assert_eq!(filter.stage, Stage::Analysis);

        // Push a video frame past the threshold.
        filter.feed(make_video_key_nalu(150), &mut |m| output.push(m));
        assert_eq!(filter.stage, Stage::Dummy);
        // Output should contain: the replayed queue messages with injected audio.
        assert!(!output.is_empty());
    }
}
