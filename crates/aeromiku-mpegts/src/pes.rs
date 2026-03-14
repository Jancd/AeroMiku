// PES (Packetized Elementary Stream) header packing and parsing.
//
// Reference: ISO/IEC 13818-1, 2.4.3.6

use aeromiku_core::error::{ProtocolError, ProtocolResult};
use bytes::{BufMut, BytesMut};

use crate::ts::PCR_DELAY;

// PES stream IDs
// ISO/IEC 13818-1, Table 2-18

/// Audio stream ID (0xC0, range 110x_xxxx).
pub const AUDIO_STREAM_ID: u8 = 0xC0;

/// Video stream ID (0xE0, range 1110_xxxx).
pub const VIDEO_STREAM_ID: u8 = 0xE0;

// PTS/DTS flag values

/// No PTS, no DTS.
pub const PTS_DTS_FLAGS_NONE: u8 = 0;
/// Only PTS present.
pub const PTS_DTS_FLAGS_PTS: u8 = 2;
/// Both PTS and DTS present.
pub const PTS_DTS_FLAGS_BOTH: u8 = 3;

/// Parsed PES header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PesHeader {
    pub stream_id: u8,
    pub pts_dts_flag: u8,
    pub header_data_length: u8,
    pub pts: u64,
    pub dts: u64,
}

/// Pack a PES header for one access unit.
///
/// `stream_id`: one of `AUDIO_STREAM_ID` or `VIDEO_STREAM_ID`.
/// `dts`, `pts`: timestamps in 90 kHz clock units (raw, without PCR delay;
///   the delay is added internally).
/// `payload_len`: length of the ES payload that will follow.
///
/// Returns the PES header bytes (variable length, typically 14 or 19 bytes).
pub fn pack_pes_header(stream_id: u8, dts: u64, pts: u64, payload_len: usize) -> Vec<u8> {
    let has_dts = dts != pts;
    let header_data_len: u8 = if has_dts { 10 } else { 5 };
    let flags: u8 = if has_dts { 0xC0 } else { 0x80 };

    // PES_packet_length = 3 (remaining fixed bytes) + header_data_len + payload_len
    let pes_packet_length = 3u32 + header_data_len as u32 + payload_len as u32;
    let pes_len: u16 = if pes_packet_length > 0xFFFF {
        0 // unbounded, per spec
    } else {
        pes_packet_length as u16
    };

    let total = 6 + 3 + header_data_len as usize; // start_code(3) + stream_id(1) + pes_len(2) + fixed(3) + pts/dts
    let mut buf = BytesMut::with_capacity(total);

    // packet_start_code_prefix (24 bits) = 0x000001
    buf.put_u8(0x00);
    buf.put_u8(0x00);
    buf.put_u8(0x01);

    // stream_id
    buf.put_u8(stream_id);

    // PES_packet_length (16 bits)
    buf.put_u16(pes_len);

    // '10' + PES_scrambling_control(00) + PES_priority(0) +
    //   data_alignment_indicator(0) + copyright(0) + original_or_copy(0)
    buf.put_u8(0x80);

    // PTS_DTS_flags + 6 zero flags
    buf.put_u8(flags);

    // PES_header_data_length
    buf.put_u8(header_data_len);

    // PTS (always present)
    let pts_with_delay = pts + PCR_DELAY;
    let fb_pts: u8 = if has_dts { 3 } else { 2 };
    pack_timestamp(&mut buf, fb_pts, pts_with_delay);

    // DTS (only if different from PTS)
    if has_dts {
        let dts_with_delay = dts + PCR_DELAY;
        pack_timestamp(&mut buf, 1, dts_with_delay);
    }

    buf.to_vec()
}

/// Encode a 33-bit timestamp (PTS or DTS) into the standard 5-byte format.
///
/// `fb` is the 4-bit marker placed in the upper nibble of the first byte
/// (e.g., 0010 for PTS-only, 0011 for PTS when DTS is also present, 0001 for DTS).
fn pack_timestamp(buf: &mut BytesMut, fb: u8, ts: u64) {
    // byte 0: fb(4) | ts[32..30](3) | marker_bit(1)
    let b0 = (fb << 4) | ((ts >> 30) as u8 & 0x07) | 0x01;
    buf.put_u8(b0);

    // bytes 1-2: ts[29..15](15) << 1 | marker_bit(1)
    let val1 = (((ts >> 15) & 0x7FFF) << 1) | 1;
    buf.put_u8((val1 >> 8) as u8);
    buf.put_u8((val1 & 0xFF) as u8);

    // bytes 3-4: ts[14..0](15) << 1 | marker_bit(1)
    let val2 = ((ts & 0x7FFF) << 1) | 1;
    buf.put_u8((val2 >> 8) as u8);
    buf.put_u8((val2 & 0xFF) as u8);
}

/// Parse a PES header from `data`. Returns the parsed header and the total
/// number of bytes consumed (header length, so payload starts at that offset).
pub fn parse_pes(data: &[u8]) -> ProtocolResult<(PesHeader, usize)> {
    if data.len() < 9 {
        return Err(ProtocolError::MpegTs(
            "PES header requires at least 9 bytes".into(),
        ));
    }

    // Verify start code prefix
    if data[0] != 0x00 || data[1] != 0x00 || data[2] != 0x01 {
        return Err(ProtocolError::MpegTs(
            "invalid PES start code prefix".into(),
        ));
    }

    let stream_id = data[3];
    // let _pes_packet_length = ((data[4] as u16) << 8) | data[5] as u16;

    // data[6] = '10' + flags
    let pts_dts_flag = (data[7] >> 6) & 0x03;
    let header_data_length = data[8];

    let header_len = 9 + header_data_length as usize;
    if data.len() < header_len {
        return Err(ProtocolError::MpegTs(
            "PES data shorter than header_data_length indicates".into(),
        ));
    }

    let mut pts: u64 = 0;
    let mut dts: u64 = 0;

    // Parse PTS
    if pts_dts_flag & 0x02 != 0 {
        if data.len() < 14 {
            return Err(ProtocolError::MpegTs(
                "PES too short for PTS".into(),
            ));
        }
        pts = read_timestamp(&data[9..14]);
    }

    // Parse DTS
    if pts_dts_flag & 0x01 != 0 {
        if data.len() < 19 {
            return Err(ProtocolError::MpegTs(
                "PES too short for DTS".into(),
            ));
        }
        dts = read_timestamp(&data[14..19]);
    } else {
        dts = pts;
    }

    Ok((
        PesHeader {
            stream_id,
            pts_dts_flag,
            header_data_length,
            pts,
            dts,
        },
        header_len,
    ))
}

/// Read a 33-bit timestamp from the standard 5-byte PTS/DTS encoding.
fn read_timestamp(b: &[u8]) -> u64 {
    let mut ts: u64 = 0;
    ts |= ((b[0] as u64 >> 1) & 0x07) << 30;
    ts |= ((b[1] as u64) << 8 | b[2] as u64) >> 1 << 15;
    ts |= ((b[3] as u64) << 8 | b[4] as u64) >> 1;
    ts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_pes_header_pts_only() {
        let hdr = pack_pes_header(VIDEO_STREAM_ID, 90000, 90000, 1000);
        // Start code prefix
        assert_eq!(&hdr[0..3], &[0x00, 0x00, 0x01]);
        // Stream ID
        assert_eq!(hdr[3], VIDEO_STREAM_ID);
        // Flags: PTS only
        assert_eq!(hdr[7], 0x80); // PTS_DTS_flags = 10
        // header_data_length = 5
        assert_eq!(hdr[8], 5);
        // Total header length = 9 + 5 = 14
        assert_eq!(hdr.len(), 14);
    }

    #[test]
    fn pack_pes_header_pts_dts() {
        let hdr = pack_pes_header(VIDEO_STREAM_ID, 80000, 90000, 500);
        // Flags: PTS + DTS
        assert_eq!(hdr[7], 0xC0); // PTS_DTS_flags = 11
        // header_data_length = 10
        assert_eq!(hdr[8], 10);
        // Total header length = 9 + 10 = 19
        assert_eq!(hdr.len(), 19);
    }

    #[test]
    fn timestamp_roundtrip() {
        let ts_val: u64 = 123456789;
        let mut buf = BytesMut::with_capacity(5);
        pack_timestamp(&mut buf, 2, ts_val);
        let parsed = read_timestamp(&buf);
        assert_eq!(parsed, ts_val);
    }

    #[test]
    fn parse_pes_roundtrip() {
        let original_pts: u64 = 900000;
        let original_dts: u64 = 810000;
        let payload_len = 2048;
        let hdr_bytes = pack_pes_header(VIDEO_STREAM_ID, original_dts, original_pts, payload_len);

        let (parsed, consumed) = parse_pes(&hdr_bytes).unwrap();
        assert_eq!(consumed, hdr_bytes.len());
        assert_eq!(parsed.stream_id, VIDEO_STREAM_ID);
        assert_eq!(parsed.pts_dts_flag, PTS_DTS_FLAGS_BOTH);
        // Timestamps include the PCR_DELAY that was added during packing
        assert_eq!(parsed.pts, original_pts + PCR_DELAY);
        assert_eq!(parsed.dts, original_dts + PCR_DELAY);
    }
}
