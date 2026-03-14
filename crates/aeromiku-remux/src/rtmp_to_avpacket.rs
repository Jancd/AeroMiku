// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! Convert RTMP messages to codec-agnostic [`AvPacket`]s.
//!
//! This module converts `RtmpMsg` (audio or video) into `AvPacket` values
//! that carry the raw codec payload together with timing information and a
//! payload type tag.  Sequence headers are intentionally *not* converted
//! because they do not contain decodable media data.

use aeromiku_core::model::{rtmp, AvPacket, AvPacketPt, RtmpMsg};
use tracing::warn;

/// Convert an RTMP audio/video message to an [`AvPacket`].
///
/// Returns `None` for:
/// * Messages that are not audio or video.
/// * Sequence headers (AVC/HEVC/AAC) -- these carry configuration, not media.
/// * Messages with payloads too short to parse.
/// * Unsupported codecs.
pub fn rtmp_msg_to_av_packet(msg: &RtmpMsg) -> Option<AvPacket> {
    match msg.header.msg_type_id {
        rtmp::TYPE_ID_AUDIO => convert_audio(msg),
        rtmp::TYPE_ID_VIDEO => convert_video(msg),
        _ => None,
    }
}

// Audio

fn convert_audio(msg: &RtmpMsg) -> Option<AvPacket> {
    if msg.payload.len() < 2 {
        return None;
    }

    let sound_format = msg.audio_codec_id();

    match sound_format {
        rtmp::SOUND_FORMAT_AAC => {
            let packet_type = msg.payload[1];
            if packet_type == rtmp::AAC_PACKET_TYPE_SEQ_HEADER {
                // Sequence header -- skip.
                return None;
            }
            if msg.payload.len() <= 2 {
                return None;
            }
            Some(AvPacket {
                payload_type: AvPacketPt::Aac,
                timestamp: msg.dts() as i64,
                pts: msg.dts() as i64, // AAC PTS == DTS
                payload: msg.payload.slice(2..),
            })
        }
        rtmp::SOUND_FORMAT_G711A => {
            if msg.payload.len() <= 1 {
                return None;
            }
            Some(AvPacket {
                payload_type: AvPacketPt::G711A,
                timestamp: msg.dts() as i64,
                pts: msg.dts() as i64,
                payload: msg.payload.slice(1..),
            })
        }
        rtmp::SOUND_FORMAT_G711U => {
            if msg.payload.len() <= 1 {
                return None;
            }
            Some(AvPacket {
                payload_type: AvPacketPt::G711U,
                timestamp: msg.dts() as i64,
                pts: msg.dts() as i64,
                payload: msg.payload.slice(1..),
            })
        }
        rtmp::SOUND_FORMAT_OPUS => {
            if msg.payload.len() <= 1 {
                return None;
            }
            Some(AvPacket {
                payload_type: AvPacketPt::Opus,
                timestamp: msg.dts() as i64,
                pts: msg.dts() as i64,
                payload: msg.payload.slice(1..),
            })
        }
        _ => {
            warn!("unsupported audio codec id: {}", sound_format);
            None
        }
    }
}

// Video

fn convert_video(msg: &RtmpMsg) -> Option<AvPacket> {
    if msg.payload.len() <= 5 {
        return None;
    }

    // Skip sequence headers.
    if msg.is_video_key_seq_header() {
        return None;
    }

    let is_enhanced = msg.is_enhanced();
    let codec_id = msg.video_codec_id();

    let (payload_type, payload_offset) = if is_enhanced {
        // Enhanced RTMP: first byte has frame_type(3 bits) + packet_type(4 bits)
        // with high bit set. Bytes 1..5 are the FourCC.
        let pt = msg.payload[0] & 0x0F;
        let off = match pt {
            rtmp::EX_PACKET_TYPE_CODED_FRAMES => 8, // 1 + 4(FourCC) + 3(CTS)
            rtmp::EX_PACKET_TYPE_CODED_FRAMES_X => 5, // 1 + 4(FourCC)
            _ => return None,
        };
        let avpt = match codec_id {
            rtmp::CODEC_ID_HEVC => AvPacketPt::Hevc,
            rtmp::CODEC_ID_AVC => AvPacketPt::Avc,
            _ => {
                warn!("unsupported enhanced video codec id: {}", codec_id);
                return None;
            }
        };
        (avpt, off)
    } else {
        // Traditional RTMP: byte[0] = frame_type(4) | codec_id(4),
        // byte[1] = packet_type, bytes[2..5] = CTS.
        let packet_type = msg.payload[1];
        if packet_type != rtmp::AVC_PACKET_TYPE_NALU {
            return None;
        }
        let avpt = match codec_id {
            rtmp::CODEC_ID_AVC => AvPacketPt::Avc,
            rtmp::CODEC_ID_HEVC => AvPacketPt::Hevc,
            _ => {
                warn!("unsupported video codec id: {}", codec_id);
                return None;
            }
        };
        // 1 (header) + 1 (packet_type) + 3 (CTS) = 5
        (avpt, 5)
    };

    if payload_offset >= msg.payload.len() {
        return None;
    }

    Some(AvPacket {
        payload_type,
        timestamp: msg.dts() as i64,
        pts: msg.pts() as i64,
        payload: msg.payload.slice(payload_offset..),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aeromiku_core::model::RtmpHeader;
    use bytes::Bytes;

    #[test]
    fn test_aac_raw() {
        let payload = Bytes::from_static(&[0xAF, 0x01, 0xDE, 0xAD]);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: 100,
            },
            payload,
        };
        let pkt = rtmp_msg_to_av_packet(&msg).unwrap();
        assert_eq!(pkt.payload_type, AvPacketPt::Aac);
        assert_eq!(pkt.timestamp, 100);
        assert_eq!(&pkt.payload[..], &[0xDE, 0xAD]);
    }

    #[test]
    fn test_aac_seq_header_skipped() {
        let payload = Bytes::from_static(&[0xAF, 0x00, 0x11, 0x90]);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: 0,
            },
            payload,
        };
        assert!(rtmp_msg_to_av_packet(&msg).is_none());
    }

    #[test]
    fn test_avc_nalu() {
        let raw = vec![
            rtmp::AVC_KEY_FRAME,
            rtmp::AVC_PACKET_TYPE_NALU,
            0x00, 0x00, 0x00, // CTS = 0
            0x01, 0x02, 0x03, // payload
        ];
        let payload = Bytes::from(raw);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 6,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_VIDEO,
                msg_stream_id: 1,
                timestamp_abs: 200,
            },
            payload,
        };
        let pkt = rtmp_msg_to_av_packet(&msg).unwrap();
        assert_eq!(pkt.payload_type, AvPacketPt::Avc);
        assert_eq!(pkt.timestamp, 200);
        assert_eq!(&pkt.payload[..], &[0x01, 0x02, 0x03]);
    }

    #[test]
    fn test_video_seq_header_skipped() {
        let payload = Bytes::from_static(&[
            rtmp::AVC_KEY_FRAME,
            rtmp::AVC_PACKET_TYPE_SEQ_HEADER,
            0x00, 0x00, 0x00,
            0x01,
        ]);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 6,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_VIDEO,
                msg_stream_id: 1,
                timestamp_abs: 0,
            },
            payload,
        };
        assert!(rtmp_msg_to_av_packet(&msg).is_none());
    }

    #[test]
    fn test_g711a() {
        let payload = Bytes::from_static(&[0x72, 0xAA, 0xBB]);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 4,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_AUDIO,
                msg_stream_id: 1,
                timestamp_abs: 50,
            },
            payload,
        };
        let pkt = rtmp_msg_to_av_packet(&msg).unwrap();
        assert_eq!(pkt.payload_type, AvPacketPt::G711A);
        assert_eq!(&pkt.payload[..], &[0xAA, 0xBB]);
    }

    #[test]
    fn test_metadata_ignored() {
        let payload = Bytes::from_static(&[0x02, 0x00]);
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 3,
                msg_len: payload.len() as u32,
                msg_type_id: rtmp::TYPE_ID_METADATA,
                msg_stream_id: 1,
                timestamp_abs: 0,
            },
            payload,
        };
        assert!(rtmp_msg_to_av_packet(&msg).is_none());
    }
}
