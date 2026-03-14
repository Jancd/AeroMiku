// PAT (Program Association Table) packing and parsing.
//
// Reference: ISO/IEC 13818-1, 2.4.4.3

use aeromiku_core::error::{ProtocolError, ProtocolResult};

use crate::crc32::calc_crc32;
use crate::ts::{PID_PMT, SYNC_BYTE, TS_PACKET_SIZE};

// PSI table_id for PAT
const TABLE_ID_PAT: u8 = 0x00;

/// A single entry from the PAT loop: (program_number, pmt_pid).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatEntry {
    pub program_number: u16,
    pub pmt_pid: u16,
}

/// Pack a complete PAT TS packet (188 bytes).
///
/// Uses the default transport_stream_id = 1, version_number = 0,
/// current_next_indicator = 1, and one program entry mapping
/// program_number=1 to the given `pmt_pid`.
///
/// The continuity counter `cc` is incremented and masked to 4 bits.
pub fn pack_pat(pmt_pid: u16, cc: &mut u8) -> [u8; TS_PACKET_SIZE] {
    let mut ts = [0xFFu8; TS_PACKET_SIZE];

    // TS header (4 bytes)
    // sync_byte=0x47, payload_unit_start=1, PID=0x0000,
    // adaptation_field_control=01 (payload only), cc
    *cc = cc.wrapping_add(1) & 0x0F;
    ts[0] = SYNC_BYTE;
    ts[1] = 0x40; // payload_unit_start=1, PID high bits = 0
    ts[2] = 0x00; // PID low bits = 0
    ts[3] = 0x10 | (*cc & 0x0F); // adaptation=01, cc

    // PSI pointer field (1 byte)
    ts[4] = 0x00;

    // PSI table header
    // The section data (after pointer_field) starts at offset 5.
    //
    // Layout:
    //   table_id                  [8b]  = 0x00
    //   section_syntax_indicator  [1b]  = 1
    //   '0'                       [1b]
    //   reserved                  [2b]  = 0b11
    //   section_length            [12b] = 13 (5 syntax header + 4 PAT entry + 4 CRC)
    //   transport_stream_id       [16b] = 0x0001
    //   reserved                  [2b]  = 0b11
    //   version_number            [5b]  = 0
    //   current_next_indicator    [1b]  = 1
    //   section_number            [8b]  = 0
    //   last_section_number       [8b]  = 0
    //   -- PAT entry --
    //   program_number            [16b]
    //   reserved                  [3b]  = 0b111
    //   program_map_PID           [13b]
    //   -- CRC --
    //   CRC_32                    [32b]

    let section_length: u16 = 5 + 4 + 4; // = 13
    let mut pos = 5;

    // table_id
    ts[pos] = TABLE_ID_PAT;
    pos += 1;

    // section_syntax_indicator(1) + '0'(1) + reserved(2) + section_length(12)
    ts[pos] = 0xB0 | ((section_length >> 8) as u8 & 0x0F);
    ts[pos + 1] = (section_length & 0xFF) as u8;
    pos += 2;

    // transport_stream_id = 1
    ts[pos] = 0x00;
    ts[pos + 1] = 0x01;
    pos += 2;

    // reserved(2) + version_number(5) = 0 + current_next_indicator(1) = 1
    ts[pos] = 0xC1; // 0b11_00000_1
    pos += 1;

    // section_number = 0
    ts[pos] = 0x00;
    pos += 1;

    // last_section_number = 0
    ts[pos] = 0x00;
    pos += 1;

    // PAT entry: program_number = 1
    ts[pos] = 0x00;
    ts[pos + 1] = 0x01;
    pos += 2;

    // reserved(3) + program_map_PID(13)
    ts[pos] = 0xE0 | ((pmt_pid >> 8) as u8 & 0x1F);
    ts[pos + 1] = (pmt_pid & 0xFF) as u8;
    pos += 2;

    // CRC-32 (over bytes from table_id to end of PAT data, i.e. offset 5..pos)
    let crc = calc_crc32(0xFFFF_FFFF, &ts[5..pos]);
    let crc_le = crc.to_le_bytes();
    ts[pos..pos + 4].copy_from_slice(&crc_le);
    // pos += 4; // rest is already 0xFF (stuffing)

    ts
}

/// Pack a PAT TS packet using the default PMT PID (0x1001).
pub fn pack_pat_default(cc: &mut u8) -> [u8; TS_PACKET_SIZE] {
    pack_pat(PID_PMT, cc)
}

/// Parse PAT entries from the PSI section data (everything after the TS header
/// and pointer field).
///
/// Returns a list of (program_number, pmt_pid) tuples.
pub fn parse_pat(data: &[u8]) -> ProtocolResult<Vec<PatEntry>> {
    if data.len() < 8 {
        return Err(ProtocolError::MpegTs(
            "PAT section too short".into(),
        ));
    }

    // table_id [8b]
    let _table_id = data[0];

    // section_syntax_indicator(1) + '0'(1) + reserved(2) + section_length(12)
    let section_length = (((data[1] as u16) & 0x0F) << 8) | data[2] as u16;

    // transport_stream_id [16b]
    // reserved(2) + version_number(5) + current_next_indicator(1)
    // section_number [8b]
    // last_section_number [8b]
    // (5 bytes of syntax section header after section_length)

    // PAT loop length = section_length - 5 (syntax header) - 4 (CRC)
    if section_length < 9 {
        return Err(ProtocolError::MpegTs(
            "PAT section_length too small".into(),
        ));
    }
    let loop_length = section_length - 9;

    let loop_start = 8; // 1 (table_id) + 2 (ssi+sl) + 2 (tsi) + 1 (reserved+vn+cni) + 1 (sn) + 1 (lsn)
    let loop_end = loop_start + loop_length as usize;

    if data.len() < loop_end {
        return Err(ProtocolError::MpegTs(
            "PAT data shorter than section_length indicates".into(),
        ));
    }

    let mut entries = Vec::new();
    let mut i = loop_start;
    while i + 4 <= loop_end {
        let program_number = ((data[i] as u16) << 8) | data[i + 1] as u16;
        let pmt_pid = (((data[i + 2] as u16) & 0x1F) << 8) | data[i + 3] as u16;
        entries.push(PatEntry {
            program_number,
            pmt_pid,
        });
        i += 4;
    }

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference PAT bytes from Go test: FixedFragmentHeader[0..188]
    /// TS header: 0x47, 0x40, 0x00, 0x10
    /// pointer:   0x00
    /// PSI data:  0x00, 0xb0, 0x0d, 0x00, 0x01, 0xc1, 0x00, 0x00,
    ///            0x00, 0x01, 0xf0, 0x01,
    /// CRC:       0x2e, 0x70, 0x19, 0x05
    /// Stuffing:  167 x 0xff
    #[test]
    fn pack_pat_matches_go_output() {
        let mut cc: u8 = 0xFF; // will wrap to 0
        let packet = pack_pat(PID_PMT, &mut cc);
        assert_eq!(cc, 0);

        // TS header
        assert_eq!(packet[0], 0x47);
        assert_eq!(packet[1], 0x40);
        assert_eq!(packet[2], 0x00);
        assert_eq!(packet[3], 0x10);

        // Pointer field
        assert_eq!(packet[4], 0x00);

        // PSI section: table_id through PAT entry
        assert_eq!(packet[5], 0x00);  // table_id
        assert_eq!(packet[6], 0xb0);  // ssi + sl high
        assert_eq!(packet[7], 0x0d);  // sl low = 13
        assert_eq!(packet[8], 0x00);  // tsi high
        assert_eq!(packet[9], 0x01);  // tsi low
        assert_eq!(packet[10], 0xc1); // reserved + vn + cni
        assert_eq!(packet[11], 0x00); // section_number
        assert_eq!(packet[12], 0x00); // last_section_number

        // PAT entry: program=1, pmt_pid=0x1001
        assert_eq!(packet[13], 0x00); // program_number high
        assert_eq!(packet[14], 0x01); // program_number low
        assert_eq!(packet[15], 0xf0); // reserved(3)=111 + pid high(5)=10000 => 0xf0 = 0b1111_0000
        assert_eq!(packet[16], 0x01); // pid low

        // CRC (little-endian)
        assert_eq!(packet[17], 0x2e);
        assert_eq!(packet[18], 0x70);
        assert_eq!(packet[19], 0x19);
        assert_eq!(packet[20], 0x05);

        // Stuffing
        for i in 21..TS_PACKET_SIZE {
            assert_eq!(packet[i], 0xFF, "expected 0xFF stuffing at offset {}", i);
        }
    }

    #[test]
    fn parse_pat_roundtrip() {
        let mut cc: u8 = 0xFF;
        let packet = pack_pat(PID_PMT, &mut cc);

        // Parse from offset 5 (after TS header + pointer field)
        let entries = parse_pat(&packet[5..]).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].program_number, 1);
        assert_eq!(entries[0].pmt_pid, PID_PMT);
    }
}
