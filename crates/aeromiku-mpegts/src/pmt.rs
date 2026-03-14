// PMT (Program Map Table) packing and parsing.
//
// Reference: ISO/IEC 13818-1, 2.4.4.8

use aeromiku_core::error::{ProtocolError, ProtocolResult};

use crate::crc32::calc_crc32;
use crate::ts::{PID_PMT, SYNC_BYTE, TS_PACKET_SIZE};

// PSI table_id for PMT
const TABLE_ID_PMT: u8 = 0x02;

/// A single stream entry in a PMT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PmtStream {
    pub stream_type: u8,
    pub elementary_pid: u16,
}

/// Parsed PMT information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmtInfo {
    pub pcr_pid: u16,
    pub streams: Vec<PmtStream>,
}

/// Pack a complete PMT TS packet (188 bytes).
///
/// `pmt_pid` is the PID used in the TS header (must match what PAT advertises).
/// `pcr_pid` is the PID carrying the PCR (typically the video PID).
/// `streams` is a slice of (stream_type, elementary_pid) tuples.
///
/// The continuity counter `cc` is incremented and masked to 4 bits.
pub fn pack_pmt(
    pmt_pid: u16,
    pcr_pid: u16,
    streams: &[(u8, u16)],
    cc: &mut u8,
) -> [u8; TS_PACKET_SIZE] {
    let mut ts = [0xFFu8; TS_PACKET_SIZE];

    // TS header (4 bytes)
    *cc = cc.wrapping_add(1) & 0x0F;
    ts[0] = SYNC_BYTE;
    ts[1] = 0x40 | ((pmt_pid >> 8) as u8 & 0x1F); // payload_unit_start=1
    ts[2] = (pmt_pid & 0xFF) as u8;
    ts[3] = 0x10 | (*cc & 0x0F); // adaptation=01, cc

    // PSI pointer field (1 byte)
    ts[4] = 0x00;

    // PSI section
    // section_length = 5 (syntax header) + 4 (pcr_pid + program_info_length)
    //                + N * 5 (stream entries, each with ES_info_length=0)
    //                + 4 (CRC)
    let n = streams.len() as u16;
    let section_length: u16 = 5 + 4 + n * 5 + 4;

    let mut pos = 5;

    // table_id
    ts[pos] = TABLE_ID_PMT;
    pos += 1;

    // section_syntax_indicator(1)=1 + '0'(1) + reserved(2)=11 + section_length(12)
    ts[pos] = 0xB0 | ((section_length >> 8) as u8 & 0x0F);
    ts[pos + 1] = (section_length & 0xFF) as u8;
    pos += 2;

    // program_number = 1
    ts[pos] = 0x00;
    ts[pos + 1] = 0x01;
    pos += 2;

    // reserved(2)=11 + version_number(5)=0 + current_next_indicator(1)=1
    ts[pos] = 0xC1;
    pos += 1;

    // section_number = 0
    ts[pos] = 0x00;
    pos += 1;

    // last_section_number = 0
    ts[pos] = 0x00;
    pos += 1;

    // reserved(3)=111 + PCR_PID(13)
    ts[pos] = 0xE0 | ((pcr_pid >> 8) as u8 & 0x1F);
    ts[pos + 1] = (pcr_pid & 0xFF) as u8;
    pos += 2;

    // reserved(4)=1111 + program_info_length(12)=0
    ts[pos] = 0xF0;
    ts[pos + 1] = 0x00;
    pos += 2;

    // Stream entries
    for &(stream_type, elementary_pid) in streams {
        // stream_type [8b]
        ts[pos] = stream_type;
        pos += 1;

        // reserved(3)=111 + elementary_PID(13)
        ts[pos] = 0xE0 | ((elementary_pid >> 8) as u8 & 0x1F);
        ts[pos + 1] = (elementary_pid & 0xFF) as u8;
        pos += 2;

        // reserved(4)=1111 + ES_info_length(12)=0
        ts[pos] = 0xF0;
        ts[pos + 1] = 0x00;
        pos += 2;
    }

    // CRC-32 (over bytes from table_id to end of section data, i.e. offset 5..pos)
    let crc = calc_crc32(0xFFFF_FFFF, &ts[5..pos]);
    let crc_le = crc.to_le_bytes();
    ts[pos..pos + 4].copy_from_slice(&crc_le);
    // rest is already 0xFF (stuffing)

    ts
}

/// Pack a PMT using default PID values.
pub fn pack_pmt_default(
    pcr_pid: u16,
    streams: &[(u8, u16)],
    cc: &mut u8,
) -> [u8; TS_PACKET_SIZE] {
    pack_pmt(PID_PMT, pcr_pid, streams, cc)
}

/// Parse a PMT from the PSI section data (everything after the TS header and
/// pointer field).
pub fn parse_pmt(data: &[u8]) -> ProtocolResult<PmtInfo> {
    if data.len() < 12 {
        return Err(ProtocolError::MpegTs(
            "PMT section too short".into(),
        ));
    }

    // table_id [8b]
    let _table_id = data[0];

    // section_syntax_indicator(1) + '0'(1) + reserved(2) + section_length(12)
    let section_length = (((data[1] as u16) & 0x0F) << 8) | data[2] as u16;

    // program_number [16b] at data[3..5]
    // reserved(2) + version_number(5) + current_next_indicator(1) at data[5]
    // section_number [8b] at data[6]
    // last_section_number [8b] at data[7]

    // reserved(3) + PCR_PID(13) at data[8..10]
    let pcr_pid = (((data[8] as u16) & 0x1F) << 8) | data[9] as u16;

    // reserved(4) + program_info_length(12) at data[10..12]
    let program_info_length = (((data[10] as u16) & 0x0F) << 8) | data[11] as u16;

    // Skip program descriptors
    let loop_start = 12 + program_info_length as usize;

    // stream loop length = section_length - 13 (fixed part) - program_info_length
    // The fixed part is: 5 (syntax header after section_length) + 4 (pcr_pid + pil) + 4 (CRC) = 13
    if section_length < 13 + program_info_length {
        return Err(ProtocolError::MpegTs(
            "PMT section_length too small".into(),
        ));
    }
    let stream_loop_length = (section_length - 13 - program_info_length) as usize;

    let loop_end = loop_start + stream_loop_length;
    if data.len() < loop_end {
        return Err(ProtocolError::MpegTs(
            "PMT data shorter than section_length indicates".into(),
        ));
    }

    let mut streams = Vec::new();
    let mut i = loop_start;
    while i + 5 <= loop_end {
        let stream_type = data[i];
        let elementary_pid = (((data[i + 1] as u16) & 0x1F) << 8) | data[i + 2] as u16;
        let es_info_length = (((data[i + 3] as u16) & 0x0F) << 8) | data[i + 4] as u16;

        streams.push(PmtStream {
            stream_type,
            elementary_pid,
        });

        i += 5 + es_info_length as usize;
    }

    Ok(PmtInfo { pcr_pid, streams })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ts::{PID_AUDIO, PID_VIDEO, STREAM_TYPE_AAC, STREAM_TYPE_H264};

    /// Reference PMT bytes from Go test: FixedFragmentHeader[188..376]
    /// TS header: 0x47, 0x50, 0x01, 0x10
    /// pointer:   0x00
    /// PSI:       0x02, 0xb0, 0x17, 0x00, 0x01, 0xc1, 0x00, 0x00,
    ///            0xe1, 0x00,  // PCR_PID = 0x100
    ///            0xf0, 0x00,  // program_info_length = 0
    ///            0x1b, 0xe1, 0x00, 0xf0, 0x00,  // AVC, PID=0x100
    ///            0x0f, 0xe1, 0x01, 0xf0, 0x00,  // AAC, PID=0x101
    /// CRC:       0x2f, 0x44, 0xb9, 0x9b
    #[test]
    fn pack_pmt_matches_go_output() {
        let streams = &[
            (STREAM_TYPE_H264, PID_VIDEO),
            (STREAM_TYPE_AAC, PID_AUDIO),
        ];
        let mut cc: u8 = 0xFF; // will wrap to 0
        let packet = pack_pmt(PID_PMT, PID_VIDEO, streams, &mut cc);
        assert_eq!(cc, 0);

        // TS header
        assert_eq!(packet[0], 0x47);
        assert_eq!(packet[1], 0x50);
        assert_eq!(packet[2], 0x01);
        assert_eq!(packet[3], 0x10);

        // Pointer field
        assert_eq!(packet[4], 0x00);

        // table_id
        assert_eq!(packet[5], 0x02);
        // section_length = 0x17 = 23
        assert_eq!(packet[6], 0xb0);
        assert_eq!(packet[7], 0x17);
        // program_number = 1
        assert_eq!(packet[8], 0x00);
        assert_eq!(packet[9], 0x01);
        // reserved + vn + cni
        assert_eq!(packet[10], 0xc1);
        // section/last section
        assert_eq!(packet[11], 0x00);
        assert_eq!(packet[12], 0x00);

        // PCR PID = 0x100
        assert_eq!(packet[13], 0xe1);
        assert_eq!(packet[14], 0x00);
        // program_info_length = 0
        assert_eq!(packet[15], 0xf0);
        assert_eq!(packet[16], 0x00);

        // Stream entry 1: AVC, PID=0x100
        assert_eq!(packet[17], 0x1b);
        assert_eq!(packet[18], 0xe1);
        assert_eq!(packet[19], 0x00);
        assert_eq!(packet[20], 0xf0);
        assert_eq!(packet[21], 0x00);

        // Stream entry 2: AAC, PID=0x101
        assert_eq!(packet[22], 0x0f);
        assert_eq!(packet[23], 0xe1);
        assert_eq!(packet[24], 0x01);
        assert_eq!(packet[25], 0xf0);
        assert_eq!(packet[26], 0x00);

        // CRC (little-endian)
        assert_eq!(packet[27], 0x2f);
        assert_eq!(packet[28], 0x44);
        assert_eq!(packet[29], 0xb9);
        assert_eq!(packet[30], 0x9b);

        // Stuffing
        for i in 31..TS_PACKET_SIZE {
            assert_eq!(packet[i], 0xFF, "expected 0xFF stuffing at offset {}", i);
        }
    }

    #[test]
    fn parse_pmt_roundtrip() {
        let streams = &[
            (STREAM_TYPE_H264, PID_VIDEO),
            (STREAM_TYPE_AAC, PID_AUDIO),
        ];
        let mut cc: u8 = 0xFF;
        let packet = pack_pmt(PID_PMT, PID_VIDEO, streams, &mut cc);

        let info = parse_pmt(&packet[5..]).unwrap();
        assert_eq!(info.pcr_pid, PID_VIDEO);
        assert_eq!(info.streams.len(), 2);
        assert_eq!(info.streams[0].stream_type, STREAM_TYPE_H264);
        assert_eq!(info.streams[0].elementary_pid, PID_VIDEO);
        assert_eq!(info.streams[1].stream_type, STREAM_TYPE_AAC);
        assert_eq!(info.streams[1].elementary_pid, PID_AUDIO);
    }

    #[test]
    fn pack_pmt_hevc_matches_go_output() {
        use crate::ts::STREAM_TYPE_H265;

        let streams = &[
            (STREAM_TYPE_H265, PID_VIDEO),
            (STREAM_TYPE_AAC, PID_AUDIO),
        ];
        let mut cc: u8 = 0xFF;
        let packet = pack_pmt(PID_PMT, PID_VIDEO, streams, &mut cc);

        // CRC for HEVC+AAC variant from Go test: 0xc7, 0x72, 0xb7, 0xcb
        assert_eq!(packet[27], 0xc7);
        assert_eq!(packet[28], 0x72);
        assert_eq!(packet[29], 0xb7);
        assert_eq!(packet[30], 0xcb);
    }
}
