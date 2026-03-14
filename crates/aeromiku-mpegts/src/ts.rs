// MPEG-TS (Transport Stream) packet basics.
//
// Reference: ISO/IEC 13818-1

use aeromiku_core::error::ProtocolResult;

// TS packet constants

/// Every TS packet is exactly 188 bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// The sync byte that starts every TS packet.
pub const SYNC_BYTE: u8 = 0x47;

// Well-known PIDs

/// PID for the Program Association Table.
pub const PID_PAT: u16 = 0x0000;

/// Default PID for the Program Map Table.
pub const PID_PMT: u16 = 0x1001;

/// Default PID for the video elementary stream.
pub const PID_VIDEO: u16 = 0x0100;

/// Default PID for the audio elementary stream.
pub const PID_AUDIO: u16 = 0x0101;

// Stream type constants (from PMT stream_type field)
// ISO/IEC 13818-1, Table 2-29

pub const STREAM_TYPE_UNKNOWN: u8 = 0x00;
pub const STREAM_TYPE_PRIVATE: u8 = 0x06;
/// ISO/IEC 13818-7 Audio with ADTS transport syntax (AAC).
pub const STREAM_TYPE_AAC: u8 = 0x0F;
/// ITU-T Rec. H.264 | ISO/IEC 14496-10 Video (AVC).
pub const STREAM_TYPE_H264: u8 = 0x1B;
/// ITU-T Rec. H.265 | ISO/IEC 23008-2 Video (HEVC).
pub const STREAM_TYPE_H265: u8 = 0x24;

// Adaptation field control values (2-bit field in TS header)
// ISO/IEC 13818-1, Table 2-5

/// Reserved for future use.
pub const ADAPTATION_FIELD_RESERVED: u8 = 0;
/// No adaptation_field, payload only.
pub const ADAPTATION_FIELD_PAYLOAD_ONLY: u8 = 1;
/// Adaptation_field only, no payload.
pub const ADAPTATION_FIELD_ONLY: u8 = 2;
/// Adaptation_field followed by payload.
pub const ADAPTATION_FIELD_FOLLOWED: u8 = 3;

// PCR delay (in 90 kHz clock ticks)

/// 700 ms PCR delay, matching the Go implementation.
pub const PCR_DELAY: u64 = 63000;

// TS Packet Header
//
// <iso13818-1.pdf> <2.4.3.2> <page 36/174>
// sync_byte                    [8b]
// transport_error_indicator    [1b]
// payload_unit_start_indicator [1b]
// transport_priority           [1b]
// PID                          [13b]
// transport_scrambling_control [2b]
// adaptation_field_control     [2b]
// continuity_counter           [4b]

/// Parsed TS packet header (4 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsHeader {
    pub sync_byte: u8,
    pub transport_error: bool,
    pub payload_unit_start: bool,
    pub priority: bool,
    pub pid: u16,
    pub scrambling: u8,
    pub adaptation_field: u8,
    pub continuity_counter: u8,
}

impl TsHeader {
    /// Parse a TS packet header from the first 4 bytes of `data`.
    pub fn parse(data: &[u8]) -> ProtocolResult<Self> {
        if data.len() < 4 {
            return Err(aeromiku_core::error::ProtocolError::MpegTs(
                "TS header requires at least 4 bytes".into(),
            ));
        }
        let b0 = data[0];
        let b1 = data[1];
        let b2 = data[2];
        let b3 = data[3];

        Ok(TsHeader {
            sync_byte: b0,
            transport_error: (b1 & 0x80) != 0,
            payload_unit_start: (b1 & 0x40) != 0,
            priority: (b1 & 0x20) != 0,
            pid: ((b1 as u16 & 0x1F) << 8) | b2 as u16,
            scrambling: (b3 >> 6) & 0x03,
            adaptation_field: (b3 >> 4) & 0x03,
            continuity_counter: b3 & 0x0F,
        })
    }

    /// Write this header into the first 4 bytes of `buf`.
    pub fn write(&self, buf: &mut [u8]) {
        buf[0] = self.sync_byte;
        buf[1] = 0;
        if self.transport_error {
            buf[1] |= 0x80;
        }
        if self.payload_unit_start {
            buf[1] |= 0x40;
        }
        if self.priority {
            buf[1] |= 0x20;
        }
        buf[1] |= ((self.pid >> 8) & 0x1F) as u8;
        buf[2] = (self.pid & 0xFF) as u8;
        buf[3] = (self.scrambling << 6)
            | ((self.adaptation_field & 0x03) << 4)
            | (self.continuity_counter & 0x0F);
    }
}

/// Parsed adaptation field header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsAdaptation {
    pub length: u8,
}

impl TsAdaptation {
    /// Parse the adaptation field from `data` (starting at the adaptation byte).
    pub fn parse(data: &[u8]) -> ProtocolResult<Self> {
        if data.is_empty() {
            return Err(aeromiku_core::error::ProtocolError::MpegTs(
                "adaptation field requires at least 1 byte".into(),
            ));
        }
        Ok(TsAdaptation { length: data[0] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pat_ts_header() {
        // PAT TS header: 0x47, 0x40, 0x00, 0x10
        let data = [0x47u8, 0x40, 0x00, 0x10];
        let h = TsHeader::parse(&data).unwrap();
        assert_eq!(h.sync_byte, SYNC_BYTE);
        assert!(!h.transport_error);
        assert!(h.payload_unit_start);
        assert!(!h.priority);
        assert_eq!(h.pid, PID_PAT);
        assert_eq!(h.scrambling, 0);
        assert_eq!(h.adaptation_field, ADAPTATION_FIELD_PAYLOAD_ONLY);
        assert_eq!(h.continuity_counter, 0);
    }

    #[test]
    fn parse_pmt_ts_header() {
        // PMT TS header: 0x47, 0x50, 0x01, 0x10
        let data = [0x47u8, 0x50, 0x01, 0x10];
        let h = TsHeader::parse(&data).unwrap();
        assert_eq!(h.sync_byte, SYNC_BYTE);
        assert!(!h.transport_error);
        assert!(h.payload_unit_start);
        assert!(!h.priority);
        assert_eq!(h.pid, PID_PMT);
        assert_eq!(h.scrambling, 0);
        assert_eq!(h.adaptation_field, ADAPTATION_FIELD_PAYLOAD_ONLY);
        assert_eq!(h.continuity_counter, 0);
    }

    #[test]
    fn roundtrip_header() {
        let original = TsHeader {
            sync_byte: SYNC_BYTE,
            transport_error: false,
            payload_unit_start: true,
            priority: false,
            pid: 0x0100,
            scrambling: 0,
            adaptation_field: ADAPTATION_FIELD_FOLLOWED,
            continuity_counter: 5,
        };
        let mut buf = [0u8; 4];
        original.write(&mut buf);
        let parsed = TsHeader::parse(&buf).unwrap();
        assert_eq!(original, parsed);
    }
}
