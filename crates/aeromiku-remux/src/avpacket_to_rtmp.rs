// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! Convert [`AvPacket`]s back to RTMP messages.
//!
//! `AvPacketToRtmpRemuxer` accepts codec-agnostic audio/video packets (as
//! produced by RTSP, GB28181, custom ingest, etc.) and re-packages them into
//! RTMP messages suitable for publishing via an RTMP connection or for
//! feeding into the group/session layer.

use aeromiku_core::model::{rtmp, AvPacket, AvPacketPt, RtmpHeader, RtmpMsg};
use bytes::{BufMut, Bytes, BytesMut};
use tracing::{error, warn};

// AvPacketToRtmpRemuxer

/// Converts [`AvPacket`] values into [`RtmpMsg`] values, invoking a callback
/// for each produced message.
///
/// Before feeding media packets you may optionally call
/// [`init_with_av_config`](Self::init_with_av_config) with codec configuration
/// data (ASC, VPS, SPS, PPS) obtained from SDP or another out-of-band source.
pub struct AvPacketToRtmpRemuxer {
    audio_type: AvPacketPt,
    video_type: AvPacketPt,

    /// Cached VPS/SPS/PPS extracted from AvPacket NALUs for on-the-fly seq
    /// header construction.
    vps: Vec<u8>,
    sps: Vec<u8>,
    pps: Vec<u8>,

    /// Whether we have already emitted the AAC seq header derived from an
    /// ADTS header.
    has_adts_to_asc: bool,
}

impl AvPacketToRtmpRemuxer {
    pub fn new() -> Self {
        Self {
            audio_type: AvPacketPt::Unknown,
            video_type: AvPacketPt::Unknown,
            vps: Vec::new(),
            sps: Vec::new(),
            pps: Vec::new(),
            has_adts_to_asc: false,
        }
    }

    /// Provide codec configuration obtained out-of-band (e.g. from SDP).
    ///
    /// * `asc`  -- AAC AudioSpecificConfig bytes (if audio is AAC).
    /// * `vps`  -- HEVC VPS NAL unit (if video is HEVC); `None` for AVC.
    /// * `sps`  -- AVC/HEVC SPS NAL unit.
    /// * `pps`  -- AVC/HEVC PPS NAL unit.
    ///
    /// Emits sequence-header RTMP messages via the callback.
    pub fn init_with_av_config(
        &mut self,
        asc: Option<&[u8]>,
        vps: Option<&[u8]>,
        sps: Option<&[u8]>,
        pps: Option<&[u8]>,
        on_msg: &mut dyn FnMut(RtmpMsg),
    ) {
        // Determine codec types.
        if asc.is_some() {
            self.audio_type = AvPacketPt::Aac;
        }
        match (sps, pps) {
            (Some(_), Some(_)) => {
                if vps.is_some() {
                    self.video_type = AvPacketPt::Hevc;
                } else {
                    self.video_type = AvPacketPt::Avc;
                }
            }
            _ => {}
        }

        if self.audio_type == AvPacketPt::Unknown && self.video_type == AvPacketPt::Unknown {
            warn!("init_with_av_config: neither audio nor video configuration provided");
            return;
        }

        // Build & emit audio seq header.
        if let Some(asc_data) = asc {
            let ash = build_aac_seq_header_from_asc(asc_data);
            emit_rtmp(true, &ash, 0, on_msg);
        }

        // Build & emit video seq header.
        if let (Some(sps_data), Some(pps_data)) = (sps, pps) {
            let vsh = if let Some(vps_data) = vps {
                build_hevc_seq_header(vps_data, sps_data, pps_data)
            } else {
                build_avc_seq_header(sps_data, pps_data)
            };
            emit_rtmp(false, &vsh, 0, on_msg);
        }
    }

    /// Feed a media packet and produce RTMP messages via the callback.
    ///
    /// The function does *not* hold references to the packet after returning.
    pub fn feed_av_packet(&mut self, pkt: AvPacket, on_msg: &mut dyn FnMut(RtmpMsg)) {
        match pkt.payload_type {
            AvPacketPt::Avc | AvPacketPt::Hevc => {
                self.feed_video(pkt, on_msg);
            }
            AvPacketPt::Aac => {
                self.feed_aac(pkt, on_msg);
            }
            AvPacketPt::G711A => {
                self.feed_g711(pkt, 0x72, on_msg);
            }
            AvPacketPt::G711U => {
                self.feed_g711(pkt, 0x82, on_msg);
            }
            AvPacketPt::Opus => {
                self.feed_opus(pkt, on_msg);
            }
            _ => {
                warn!("unsupported AvPacket payload type: {:?}", pkt.payload_type);
            }
        }
    }

    // Video

    fn feed_video(&mut self, pkt: AvPacket, on_msg: &mut dyn FnMut(RtmpMsg)) {
        let is_hevc = pkt.payload_type == AvPacketPt::Hevc;

        // The payload is expected in AVCC (length-prefixed) format.
        // We iterate over NALUs, extract SPS/PPS/VPS when encountered, and
        // re-assemble the remaining NALUs into an RTMP video tag.

        let nals = match split_nalu_avcc(&pkt.payload) {
            Ok(n) => n,
            Err(e) => {
                error!("failed to split AVCC NALUs: {}", e);
                return;
            }
        };

        // Header: 1 byte (frame type + codec) + 1 byte (packet type) + 3 bytes CTS
        let header_size = 5;
        let mut buf = BytesMut::with_capacity(pkt.payload.len() + header_size + nals.len() * 4);
        // Reserve header space -- we fill byte[0] below once we know the frame type.
        buf.put_bytes(0, header_size);

        let mut has_data = false;
        let mut is_key = false;

        for nal in &nals {
            if nal.is_empty() {
                continue;
            }
            if is_hevc {
                let nalu_type = (nal[0] >> 1) & 0x3F;
                match nalu_type {
                    // VPS=32, SPS=33, PPS=34
                    32 => {
                        self.set_vps(nal);
                        self.try_emit_hevc_seq_header(pkt.timestamp, on_msg);
                        continue;
                    }
                    33 => {
                        self.set_sps(nal);
                        self.try_emit_hevc_seq_header(pkt.timestamp, on_msg);
                        continue;
                    }
                    34 => {
                        self.set_pps(nal);
                        self.try_emit_hevc_seq_header(pkt.timestamp, on_msg);
                        continue;
                    }
                    // AUD=35 -- skip
                    35 => continue,
                    _ => {}
                }
                // IRAP: BLA_W_LP(16)..RSV_IRAP_VCL23(23)
                if (16..=23).contains(&nalu_type) {
                    is_key = true;
                }
            } else {
                let nalu_type = nal[0] & 0x1F;
                match nalu_type {
                    // SPS=7, PPS=8
                    7 => {
                        self.set_sps(nal);
                        self.try_emit_avc_seq_header(pkt.timestamp, on_msg);
                        continue;
                    }
                    8 => {
                        self.set_pps(nal);
                        self.try_emit_avc_seq_header(pkt.timestamp, on_msg);
                        continue;
                    }
                    // AUD=9 -- skip
                    9 => continue,
                    _ => {}
                }
                // IDR=5
                if nalu_type == 5 {
                    is_key = true;
                }
            }

            // Append length-prefixed NALU.
            buf.put_u32(nal.len() as u32);
            buf.extend_from_slice(nal);
            has_data = true;
        }

        if !has_data {
            return;
        }

        // Fill header bytes.
        let data = buf.as_mut();
        if is_hevc {
            data[0] = if is_key {
                rtmp::HEVC_KEY_FRAME
            } else {
                rtmp::HEVC_INTER_FRAME
            };
            data[1] = rtmp::HEVC_PACKET_TYPE_NALU;
        } else {
            data[0] = if is_key {
                rtmp::AVC_KEY_FRAME
            } else {
                rtmp::AVC_INTER_FRAME
            };
            data[1] = rtmp::AVC_PACKET_TYPE_NALU;
        }
        // CTS = PTS - DTS (big-endian 24-bit)
        let cts = (pkt.pts - pkt.timestamp) as u32;
        data[2] = (cts >> 16) as u8;
        data[3] = (cts >> 8) as u8;
        data[4] = cts as u8;

        emit_rtmp(false, &buf.freeze(), pkt.timestamp, on_msg);
    }

    fn try_emit_avc_seq_header(&mut self, ts: i64, on_msg: &mut dyn FnMut(RtmpMsg)) {
        if !self.sps.is_empty() && !self.pps.is_empty() {
            let vsh = build_avc_seq_header(&self.sps, &self.pps);
            emit_rtmp(false, &vsh, ts, on_msg);
            self.clear_video_cache();
        }
    }

    fn try_emit_hevc_seq_header(&mut self, ts: i64, on_msg: &mut dyn FnMut(RtmpMsg)) {
        if !self.vps.is_empty() && !self.sps.is_empty() && !self.pps.is_empty() {
            let vsh = build_hevc_seq_header(&self.vps, &self.sps, &self.pps);
            emit_rtmp(false, &vsh, ts, on_msg);
            self.clear_video_cache();
        }
    }

    fn set_vps(&mut self, b: &[u8]) {
        self.vps.clear();
        self.vps.extend_from_slice(b);
    }

    fn set_sps(&mut self, b: &[u8]) {
        self.sps.clear();
        self.sps.extend_from_slice(b);
    }

    fn set_pps(&mut self, b: &[u8]) {
        self.pps.clear();
        self.pps.extend_from_slice(b);
    }

    fn clear_video_cache(&mut self) {
        self.vps.clear();
        self.sps.clear();
        self.pps.clear();
    }

    // Audio: AAC

    fn feed_aac(&mut self, pkt: AvPacket, on_msg: &mut dyn FnMut(RtmpMsg)) {
        // Raw AAC (no ADTS header): wrap with 0xAF 0x01 prefix.
        let mut buf = BytesMut::with_capacity(2 + pkt.payload.len());
        buf.put_u8(0xAF);
        buf.put_u8(rtmp::AAC_PACKET_TYPE_RAW);
        buf.extend_from_slice(&pkt.payload);
        emit_rtmp(true, &buf.freeze(), pkt.timestamp, on_msg);
    }

    // Audio: G.711

    fn feed_g711(&mut self, pkt: AvPacket, first_byte: u8, on_msg: &mut dyn FnMut(RtmpMsg)) {
        let mut buf = BytesMut::with_capacity(1 + pkt.payload.len());
        buf.put_u8(first_byte);
        buf.extend_from_slice(&pkt.payload);
        emit_rtmp(true, &buf.freeze(), pkt.timestamp, on_msg);
    }

    // Audio: Opus

    fn feed_opus(&mut self, pkt: AvPacket, on_msg: &mut dyn FnMut(RtmpMsg)) {
        // codec_id=13, 44 kHz, 16-bit, stereo => 0xDF
        let mut buf = BytesMut::with_capacity(1 + pkt.payload.len());
        buf.put_u8(0xDF);
        buf.extend_from_slice(&pkt.payload);
        emit_rtmp(true, &buf.freeze(), pkt.timestamp, on_msg);
    }
}

impl Default for AvPacketToRtmpRemuxer {
    fn default() -> Self {
        Self::new()
    }
}

// Helpers

/// Emit a single RTMP audio or video message.
fn emit_rtmp(is_audio: bool, payload: &Bytes, timestamp: i64, on_msg: &mut dyn FnMut(RtmpMsg)) {
    let (csid, msg_type_id) = if is_audio {
        (4u32, rtmp::TYPE_ID_AUDIO)
    } else {
        (6u32, rtmp::TYPE_ID_VIDEO)
    };

    on_msg(RtmpMsg {
        header: RtmpHeader {
            csid,
            msg_len: payload.len() as u32,
            msg_type_id,
            msg_stream_id: 1,
            timestamp_abs: timestamp as u32,
        },
        payload: payload.clone(),
    });
}

/// Build an RTMP AAC audio-data sequence header from an AudioSpecificConfig.
///
/// Format: `[0xAF, 0x00, <ASC bytes...>]`
fn build_aac_seq_header_from_asc(asc: &[u8]) -> Bytes {
    let mut buf = BytesMut::with_capacity(2 + asc.len());
    buf.put_u8(0xAF); // AAC, 44 kHz, 16-bit, stereo
    buf.put_u8(rtmp::AAC_PACKET_TYPE_SEQ_HEADER);
    buf.extend_from_slice(asc);
    buf.freeze()
}

/// Build an RTMP AVC video sequence header (AVCDecoderConfigurationRecord)
/// from SPS and PPS NAL units.
///
/// Simplified layout:
/// ```text
/// byte[0]     = 0x17 (AVC keyframe)
/// byte[1]     = 0x00 (seq header)
/// byte[2..5]  = 0x00 0x00 0x00 (CTS)
/// byte[5]     = 0x01 (configurationVersion)
/// byte[6]     = sps[1] (AVCProfileIndication)
/// byte[7]     = sps[2] (profile_compatibility)
/// byte[8]     = sps[3] (AVCLevelIndication)
/// byte[9]     = 0xFF (lengthSizeMinusOne = 3 => 4-byte lengths)
/// byte[10]    = 0xE1 (numOfSPS = 1)
/// byte[11..13]= sps length (BE16)
/// byte[13..]  = sps data
/// ...         = 0x01 (numOfPPS)
/// ...         = pps length (BE16)
/// ...         = pps data
/// ```
fn build_avc_seq_header(sps: &[u8], pps: &[u8]) -> Bytes {
    // 5 (RTMP header) + 6 (config prefix) + 2 (sps len) + sps + 1 + 2 (pps len) + pps
    let total = 5 + 6 + 2 + sps.len() + 1 + 2 + pps.len();
    let mut buf = BytesMut::with_capacity(total);

    // RTMP video tag header
    buf.put_u8(rtmp::AVC_KEY_FRAME);
    buf.put_u8(rtmp::AVC_PACKET_TYPE_SEQ_HEADER);
    buf.put_u8(0); // CTS
    buf.put_u8(0);
    buf.put_u8(0);

    // AVCDecoderConfigurationRecord
    buf.put_u8(0x01); // configurationVersion
    if sps.len() > 3 {
        buf.put_u8(sps[1]); // AVCProfileIndication
        buf.put_u8(sps[2]); // profile_compatibility
        buf.put_u8(sps[3]); // AVCLevelIndication
    } else {
        buf.put_u8(0);
        buf.put_u8(0);
        buf.put_u8(0);
    }
    buf.put_u8(0xFF); // lengthSizeMinusOne = 3
    buf.put_u8(0xE1); // numOfSequenceParameterSets = 1

    buf.put_u16(sps.len() as u16);
    buf.extend_from_slice(sps);

    buf.put_u8(0x01); // numOfPictureParameterSets
    buf.put_u16(pps.len() as u16);
    buf.extend_from_slice(pps);

    buf.freeze()
}

/// Build an RTMP HEVC video sequence header (HEVCDecoderConfigurationRecord)
/// from VPS, SPS, and PPS NAL units.
///
/// This produces a simplified HEVCDecoderConfigurationRecord wrapped in an
/// RTMP video tag.
fn build_hevc_seq_header(vps: &[u8], sps: &[u8], pps: &[u8]) -> Bytes {
    // Simplified HEVC decoder configuration record.
    // 5 (RTMP header) + 23 (fixed fields) + 3*5 (array headers) + data
    let total = 5 + 23 + 5 + vps.len() + 5 + sps.len() + 5 + pps.len();
    let mut buf = BytesMut::with_capacity(total);

    // RTMP video tag header
    buf.put_u8(rtmp::HEVC_KEY_FRAME);
    buf.put_u8(rtmp::HEVC_PACKET_TYPE_SEQ_HEADER);
    buf.put_u8(0); // CTS
    buf.put_u8(0);
    buf.put_u8(0);

    // HEVCDecoderConfigurationRecord
    buf.put_u8(0x01); // configurationVersion
    // general_profile_space(2) + general_tier_flag(1) + general_profile_idc(5)
    if sps.len() > 3 {
        buf.put_u8(sps[1]);
    } else {
        buf.put_u8(0);
    }
    // general_profile_compatibility_flags (4 bytes)
    buf.put_u32(0);
    // general_constraint_indicator_flags (6 bytes)
    buf.put_u32(0);
    buf.put_u16(0);
    // general_level_idc
    if sps.len() > 12 {
        buf.put_u8(sps[12]);
    } else {
        buf.put_u8(0);
    }
    // min_spatial_segmentation_idc (16 bits, top 4 reserved)
    buf.put_u16(0xF000);
    // parallelismType
    buf.put_u8(0xFC);
    // chromaFormat
    buf.put_u8(0xFC);
    // bitDepthLumaMinus8
    buf.put_u8(0xF8);
    // bitDepthChromaMinus8
    buf.put_u8(0xF8);
    // avgFrameRate
    buf.put_u16(0);
    // constantFrameRate(2) + numTemporalLayers(3) + temporalIdNested(1) + lengthSizeMinusOne(2)
    buf.put_u8(0x0F); // lengthSizeMinusOne = 3
    // numOfArrays
    buf.put_u8(3);

    // VPS array
    buf.put_u8(0x20); // array_completeness=0, NAL_unit_type=32 (VPS)
    buf.put_u16(1);   // numNalus
    buf.put_u16(vps.len() as u16);
    buf.extend_from_slice(vps);

    // SPS array
    buf.put_u8(0x21); // NAL_unit_type=33 (SPS)
    buf.put_u16(1);
    buf.put_u16(sps.len() as u16);
    buf.extend_from_slice(sps);

    // PPS array
    buf.put_u8(0x22); // NAL_unit_type=34 (PPS)
    buf.put_u16(1);
    buf.put_u16(pps.len() as u16);
    buf.extend_from_slice(pps);

    buf.freeze()
}

/// Split an AVCC-formatted buffer (4-byte length-prefixed NALUs) into
/// individual NAL units.
fn split_nalu_avcc(data: &[u8]) -> Result<Vec<&[u8]>, &'static str> {
    let mut nals = Vec::new();
    let mut offset = 0;
    while offset + 4 <= data.len() {
        let nal_len = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;
        if offset + nal_len > data.len() {
            return Err("AVCC NAL length exceeds buffer");
        }
        nals.push(&data[offset..offset + nal_len]);
        offset += nal_len;
    }
    Ok(nals)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aeromiku_core::model::AvPacketPt;

    #[test]
    fn test_aac_roundtrip() {
        let mut remuxer = AvPacketToRtmpRemuxer::new();
        let pkt = AvPacket {
            payload_type: AvPacketPt::Aac,
            timestamp: 100,
            pts: 100,
            payload: Bytes::from_static(&[0xDE, 0xAD]),
        };
        let mut out = Vec::new();
        remuxer.feed_av_packet(pkt, &mut |m| out.push(m));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].header.msg_type_id, rtmp::TYPE_ID_AUDIO);
        // payload = 0xAF 0x01 0xDE 0xAD
        assert_eq!(out[0].payload[0], 0xAF);
        assert_eq!(out[0].payload[1], rtmp::AAC_PACKET_TYPE_RAW);
        assert_eq!(&out[0].payload[2..], &[0xDE, 0xAD]);
    }

    #[test]
    fn test_g711a_roundtrip() {
        let mut remuxer = AvPacketToRtmpRemuxer::new();
        let pkt = AvPacket {
            payload_type: AvPacketPt::G711A,
            timestamp: 50,
            pts: 50,
            payload: Bytes::from_static(&[0xAA, 0xBB]),
        };
        let mut out = Vec::new();
        remuxer.feed_av_packet(pkt, &mut |m| out.push(m));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].payload[0], 0x72);
        assert_eq!(&out[0].payload[1..], &[0xAA, 0xBB]);
    }

    #[test]
    fn test_init_with_avc_config() {
        let mut remuxer = AvPacketToRtmpRemuxer::new();
        let asc = &[0x11, 0x90]; // AAC-LC, 48 kHz, stereo
        let sps = &[0x67, 0x42, 0xC0, 0x1E]; // minimal SPS
        let pps = &[0x68, 0xCE, 0x38, 0x80]; // minimal PPS
        let mut out = Vec::new();
        remuxer.init_with_av_config(Some(asc), None, Some(sps), Some(pps), &mut |m| {
            out.push(m)
        });
        // Should emit audio seq header + video seq header.
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].header.msg_type_id, rtmp::TYPE_ID_AUDIO);
        assert_eq!(out[1].header.msg_type_id, rtmp::TYPE_ID_VIDEO);
    }

    #[test]
    fn test_split_nalu_avcc() {
        // Two NALUs: [0x65, 0x00] and [0x06]
        let data = [
            0x00, 0x00, 0x00, 0x02, 0x65, 0x00, // NAL 1
            0x00, 0x00, 0x00, 0x01, 0x06, // NAL 2
        ];
        let nals = split_nalu_avcc(&data).unwrap();
        assert_eq!(nals.len(), 2);
        assert_eq!(nals[0], &[0x65, 0x00]);
        assert_eq!(nals[1], &[0x06]);
    }

    #[test]
    fn test_opus_roundtrip() {
        let mut remuxer = AvPacketToRtmpRemuxer::new();
        let pkt = AvPacket {
            payload_type: AvPacketPt::Opus,
            timestamp: 200,
            pts: 200,
            payload: Bytes::from_static(&[0x01, 0x02, 0x03]),
        };
        let mut out = Vec::new();
        remuxer.feed_av_packet(pkt, &mut |m| out.push(m));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].payload[0], 0xDF);
        assert_eq!(&out[0].payload[1..], &[0x01, 0x02, 0x03]);
    }
}
