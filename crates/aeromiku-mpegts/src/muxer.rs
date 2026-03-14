// TS Muxer - packs audio/video frames into MPEG-TS packets.

use bytes::{BufMut, BytesMut};

use crate::pat::pack_pat;
use crate::pes::{pack_pes_header, AUDIO_STREAM_ID, VIDEO_STREAM_ID};
use crate::pmt::pack_pmt;
use crate::ts::*;

/// A single audio or video frame to be muxed into TS packets.
#[derive(Debug, Clone)]
pub struct TsFrame {
    /// PTS in 90 kHz clock ticks (= milliseconds * 90).
    pub pts: u64,
    /// CTS (composition time offset), used to derive PTS from DTS for video.
    pub cts: u32,
    /// DTS in 90 kHz clock ticks.
    pub dts: u64,
    /// PID of the elementary stream (`PID_VIDEO` or `PID_AUDIO`).
    pub pid: u16,
    /// PES stream_id (`VIDEO_STREAM_ID` or `AUDIO_STREAM_ID`).
    pub stream_id: u8,
    /// Whether this is a key frame (for video); always false for audio.
    pub key: bool,
    /// Raw payload: for audio AAC this is ADTS header + raw frame,
    /// for video AVC/HEVC this is Annex-B format.
    pub raw: Vec<u8>,
}

/// TS Muxer that produces MPEG-TS packets from elementary stream frames.
///
/// It maintains continuity counters for PAT, PMT, and each elementary stream.
#[derive(Debug)]
pub struct TsMuxer {
    /// PMT PID (default: `PID_PMT`).
    pub pmt_pid: u16,
    /// PCR PID (default: `PID_VIDEO`).
    pub pcr_pid: u16,
    /// Stream descriptors for the PMT: (stream_type, elementary_pid).
    pub streams: Vec<(u8, u16)>,

    /// Continuity counter for PAT.
    cc_pat: u8,
    /// Continuity counter for PMT.
    cc_pmt: u8,
    /// Per-PID continuity counters for elementary streams.
    cc_map: Vec<(u16, u8)>,
}

impl TsMuxer {
    /// Create a new muxer with the given stream configuration.
    ///
    /// `pcr_pid` is typically the video PID.
    /// `streams` is a list of (stream_type, elementary_pid) entries for the PMT.
    pub fn new(pcr_pid: u16, streams: Vec<(u8, u16)>) -> Self {
        let cc_map: Vec<(u16, u8)> = streams.iter().map(|&(_, pid)| (pid, 0xFF)).collect();
        TsMuxer {
            pmt_pid: PID_PMT,
            pcr_pid,
            streams,
            cc_pat: 0xFF,
            cc_pmt: 0xFF,
            cc_map,
        }
    }

    /// Get (or create) a mutable reference to the continuity counter for the
    /// given PID.
    fn get_cc(&mut self, pid: u16) -> &mut u8 {
        // Find or insert the PID entry, then return a mutable ref to the cc.
        let idx = self.cc_map.iter().position(|&(p, _)| p == pid);
        let idx = match idx {
            Some(i) => i,
            None => {
                self.cc_map.push((pid, 0xFF));
                self.cc_map.len() - 1
            }
        };
        &mut self.cc_map[idx].1
    }

    /// Write a PAT + PMT packet pair. Returns 376 bytes (2 TS packets).
    pub fn write_pat_pmt(&mut self) -> [u8; TS_PACKET_SIZE * 2] {
        let mut out = [0u8; TS_PACKET_SIZE * 2];
        let pat = pack_pat(self.pmt_pid, &mut self.cc_pat);
        out[..TS_PACKET_SIZE].copy_from_slice(&pat);
        let pmt = pack_pmt(self.pmt_pid, self.pcr_pid, &self.streams, &mut self.cc_pmt);
        out[TS_PACKET_SIZE..].copy_from_slice(&pmt);
        out
    }

    /// Pack a frame into one or more TS packets and return the raw bytes.
    ///
    /// This is the Rust equivalent of Go's `Frame.Pack()`.
    pub fn pack_frame(&mut self, frame: &TsFrame) -> BytesMut {
        let raw = &frame.raw;
        let raw_len = raw.len();

        // Pre-allocate conservatively
        let est_packets = (raw_len / 170) + 2;
        let mut buf = BytesMut::with_capacity(est_packets * TS_PACKET_SIZE);

        let cc = self.get_cc(frame.pid);

        let mut lpos: usize = 0; // read position in raw
        let mut first = true;

        while lpos < raw_len {
            let mut packet = [0u8; TS_PACKET_SIZE];
            let mut wpos: usize = 0;

            *cc = cc.wrapping_add(1) & 0x0F;

            // TS Header (4 bytes)
            packet[0] = SYNC_BYTE;
            packet[1] = if first { 0x40 } else { 0x00 };
            packet[1] |= ((frame.pid >> 8) & 0x1F) as u8;
            packet[2] = (frame.pid & 0xFF) as u8;
            packet[3] = 0x10 | (*cc & 0x0F); // adaptation_field=01, payload only
            wpos += 4;

            if first {
                if frame.key {
                    // Adaptation field for key frames (8 bytes)
                    packet[3] |= 0x20; // adaptation_field_control = 11
                    packet[4] = 7; // adaptation_field_length
                    packet[5] = 0x50; // random_access_indicator + PCR_flag

                    let pcr = if frame.dts > PCR_DELAY {
                        frame.dts - PCR_DELAY
                    } else {
                        0
                    };
                    pack_pcr(&mut packet[6..12], pcr);
                    wpos += 8;
                }

                // PES Header
                let pes_hdr = pack_pes_header(frame.stream_id, frame.dts, frame.pts, raw_len);
                packet[wpos..wpos + pes_hdr.len()].copy_from_slice(&pes_hdr);
                wpos += pes_hdr.len();

                first = false;
            }

            // Payload
            let body_size = TS_PACKET_SIZE - wpos;
            let in_size = raw_len - lpos;

            if body_size <= in_size {
                // Current packet can't fit all remaining data (or exactly fits)
                packet[wpos..TS_PACKET_SIZE].copy_from_slice(&raw[lpos..lpos + body_size]);
                lpos += body_size;
            } else {
                // Current packet has room to spare -- need stuffing via adaptation field
                let stuff_size = body_size - in_size;

                if packet[3] & 0x20 != 0 {
                    // Already has an adaptation field
                    let base = 4 + packet[4] as usize; // end of existing adaptation
                    if wpos > base {
                        // Shift payload (e.g. PES header) to make room for stuffing
                        packet.copy_within(base..wpos, base + stuff_size);
                    }
                    wpos = base + stuff_size;
                    packet[4] += stuff_size as u8;
                    for i in 0..stuff_size {
                        packet[base + i] = 0xFF;
                    }
                } else {
                    // No adaptation field yet -- create one
                    packet[3] |= 0x20;

                    let base = 4;
                    if wpos > base {
                        packet.copy_within(base..wpos, base + stuff_size);
                    }
                    wpos += stuff_size;

                    packet[4] = (stuff_size - 1) as u8; // adaptation_field_length
                    if stuff_size >= 2 {
                        packet[5] = 0x00; // flags byte
                        for i in 0..stuff_size - 2 {
                            packet[6 + i] = 0xFF;
                        }
                    }
                }

                // Write actual data at the end of the packet
                packet[wpos..wpos + in_size].copy_from_slice(&raw[lpos..lpos + in_size]);
                lpos = raw_len; // done
            }

            buf.put_slice(&packet);
        }

        buf
    }
}

/// Encode a PCR value into 6 bytes.
fn pack_pcr(out: &mut [u8], pcr: u64) {
    out[0] = (pcr >> 25) as u8;
    out[1] = (pcr >> 17) as u8;
    out[2] = (pcr >> 9) as u8;
    out[3] = (pcr >> 1) as u8;
    out[4] = ((pcr << 7) as u8) | 0x7E;
    out[5] = 0;
}

/// Helper to build a `TsFrame` for video.
pub fn video_frame(dts: u64, pts: u64, key: bool, raw: Vec<u8>) -> TsFrame {
    TsFrame {
        pts,
        cts: if pts > dts { (pts - dts) as u32 } else { 0 },
        dts,
        pid: PID_VIDEO,
        stream_id: VIDEO_STREAM_ID,
        key,
        raw,
    }
}

/// Helper to build a `TsFrame` for audio.
pub fn audio_frame(dts: u64, raw: Vec<u8>) -> TsFrame {
    TsFrame {
        pts: dts,
        cts: 0,
        dts,
        pid: PID_AUDIO,
        stream_id: AUDIO_STREAM_ID,
        key: false,
        raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ts::{STREAM_TYPE_AAC, STREAM_TYPE_H264};

    #[test]
    fn muxer_produces_aligned_packets() {
        let mut muxer = TsMuxer::new(
            PID_VIDEO,
            vec![
                (STREAM_TYPE_H264, PID_VIDEO),
                (STREAM_TYPE_AAC, PID_AUDIO),
            ],
        );

        // Write PAT + PMT
        let pat_pmt = muxer.write_pat_pmt();
        assert_eq!(pat_pmt.len(), TS_PACKET_SIZE * 2);
        // First byte of each packet must be sync byte
        assert_eq!(pat_pmt[0], SYNC_BYTE);
        assert_eq!(pat_pmt[TS_PACKET_SIZE], SYNC_BYTE);

        // Pack a small video frame
        let frame = video_frame(90000, 90000, true, vec![0u8; 100]);
        let data = muxer.pack_frame(&frame);
        assert_eq!(data.len() % TS_PACKET_SIZE, 0, "output must be a multiple of 188 bytes");
        assert_eq!(data[0], SYNC_BYTE);
    }

    #[test]
    fn muxer_multi_packet_frame() {
        let mut muxer = TsMuxer::new(
            PID_VIDEO,
            vec![(STREAM_TYPE_H264, PID_VIDEO)],
        );

        // A large frame that requires multiple TS packets
        let frame = video_frame(90000, 90000, true, vec![0xAB; 1000]);
        let data = muxer.pack_frame(&frame);
        assert_eq!(data.len() % TS_PACKET_SIZE, 0);

        let num_packets = data.len() / TS_PACKET_SIZE;
        assert!(num_packets > 1, "large frame should produce multiple TS packets");

        // Verify every packet starts with sync byte
        for i in 0..num_packets {
            let offset = i * TS_PACKET_SIZE;
            assert_eq!(data[offset], SYNC_BYTE, "packet {} missing sync byte", i);
        }
    }

    #[test]
    fn muxer_audio_frame() {
        let mut muxer = TsMuxer::new(
            PID_VIDEO,
            vec![
                (STREAM_TYPE_H264, PID_VIDEO),
                (STREAM_TYPE_AAC, PID_AUDIO),
            ],
        );

        let frame = audio_frame(45000, vec![0xCD; 200]);
        let data = muxer.pack_frame(&frame);
        assert_eq!(data.len() % TS_PACKET_SIZE, 0);
        assert_eq!(data[0], SYNC_BYTE);

        // Verify PID in the first packet header is the audio PID
        let pid = (((data[1] as u16) & 0x1F) << 8) | data[2] as u16;
        assert_eq!(pid, PID_AUDIO);
    }

    #[test]
    fn continuity_counter_increments() {
        let mut muxer = TsMuxer::new(
            PID_VIDEO,
            vec![(STREAM_TYPE_H264, PID_VIDEO)],
        );

        let frame1 = video_frame(90000, 90000, false, vec![0u8; 50]);
        let data1 = muxer.pack_frame(&frame1);
        let cc1 = data1[3] & 0x0F;

        let frame2 = video_frame(93600, 93600, false, vec![0u8; 50]);
        let data2 = muxer.pack_frame(&frame2);
        let cc2 = data2[3] & 0x0F;

        assert_eq!((cc1 + 1) & 0x0F, cc2, "continuity counter should increment by 1");
    }
}
