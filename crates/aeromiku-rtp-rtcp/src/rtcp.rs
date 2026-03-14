// RTCP packet parsing and construction.
//
// RFC 3550 Section 6.4.1 - SR: Sender Report RTCP Packet
// RFC 3550 Section 6.4.2 - RR: Receiver Report RTCP Packet
//
//  0                   1                   2                   3
//  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
// |V=2|P|    RC   |   PT=SR=200   |             length            |
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
// |                         SSRC of sender                        |
// +=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+
// ...

use aeromiku_core::error::ProtocolError;

// Constants

/// RTCP header length in bytes.
pub const RTCP_HEADER_LEN: usize = 4;

/// RTCP version (always 2).
pub const RTCP_VERSION: u8 = 2;

/// Sender Report packet type.
pub const RTCP_PT_SR: u8 = 200;
/// Receiver Report packet type.
pub const RTCP_PT_RR: u8 = 201;
/// Source Description packet type.
pub const RTCP_PT_SDES: u8 = 202;
/// Goodbye packet type.
pub const RTCP_PT_BYE: u8 = 203;
/// Application-Defined packet type.
pub const RTCP_PT_APP: u8 = 204;

/// Size of one report block in bytes.
pub const REPORT_BLOCK_LEN: usize = 24;

// RTCP Header

/// Parsed RTCP common header (4 bytes).
#[derive(Debug, Clone, Default)]
pub struct RtcpHeader {
    /// Protocol version (2 bits), should be 2.
    pub version: u8,
    /// Padding flag (1 bit).
    pub padding: bool,
    /// Reception report count / sub-type (5 bits).
    pub count: u8,
    /// RTCP packet type (8 bits).
    pub packet_type: u8,
    /// Length of this RTCP packet in 32-bit words minus one.
    /// The actual byte length of the whole packet is `(length + 1) * 4`.
    pub length: u16,
}

impl RtcpHeader {
    /// Parse the 4-byte RTCP common header.
    pub fn parse(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.len() < RTCP_HEADER_LEN {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        Ok(RtcpHeader {
            version: b[0] >> 6,
            padding: (b[0] >> 5) & 0x1 != 0,
            count: b[0] & 0x1F,
            packet_type: b[1],
            length: u16::from_be_bytes([b[2], b[3]]),
        })
    }

    /// Serialize this header into the first 4 bytes of `out`.
    pub fn pack_to(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= RTCP_HEADER_LEN);
        out[0] = (self.version << 6) | (u8::from(self.padding) << 5) | self.count;
        out[1] = self.packet_type;
        out[2..4].copy_from_slice(&self.length.to_be_bytes());
    }

    /// The total byte length of the RTCP packet described by this header.
    pub fn packet_byte_length(&self) -> usize {
        (self.length as usize + 1) * 4
    }
}

// Report Block (shared by SR and RR)

/// A single report block as found in SR/RR packets.
#[derive(Debug, Clone, Default)]
pub struct ReportBlock {
    /// SSRC of the source this block reports on.
    pub ssrc: u32,
    /// Fraction of packets lost since last report (8 bits, fixed point).
    pub fraction_lost: u8,
    /// Cumulative number of packets lost (24 bits, signed).
    pub cumulative_lost: u32,
    /// Extended highest sequence number received.
    pub highest_seq: u32,
    /// Interarrival jitter estimate.
    pub jitter: u32,
    /// Last SR timestamp (middle 32 bits of NTP timestamp from most recent SR).
    pub lsr: u32,
    /// Delay since last SR (units of 1/65536 seconds).
    pub dlsr: u32,
}

impl ReportBlock {
    /// Parse a single report block from a 24-byte buffer.
    pub fn parse(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.len() < REPORT_BLOCK_LEN {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        Ok(ReportBlock {
            ssrc: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            fraction_lost: b[4],
            cumulative_lost: u32::from_be_bytes([0, b[5], b[6], b[7]]),
            highest_seq: u32::from_be_bytes([b[8], b[9], b[10], b[11]]),
            jitter: u32::from_be_bytes([b[12], b[13], b[14], b[15]]),
            lsr: u32::from_be_bytes([b[16], b[17], b[18], b[19]]),
            dlsr: u32::from_be_bytes([b[20], b[21], b[22], b[23]]),
        })
    }

    /// Serialize this report block into the first 24 bytes of `out`.
    pub fn pack_to(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= REPORT_BLOCK_LEN);
        out[0..4].copy_from_slice(&self.ssrc.to_be_bytes());
        out[4] = self.fraction_lost;
        // cumulative_lost is 24 bits
        let lost_bytes = self.cumulative_lost.to_be_bytes();
        out[5] = lost_bytes[1];
        out[6] = lost_bytes[2];
        out[7] = lost_bytes[3];
        out[8..12].copy_from_slice(&self.highest_seq.to_be_bytes());
        out[12..16].copy_from_slice(&self.jitter.to_be_bytes());
        out[16..20].copy_from_slice(&self.lsr.to_be_bytes());
        out[20..24].copy_from_slice(&self.dlsr.to_be_bytes());
    }
}

// Sender Report (SR)

/// RTCP Sender Report (packet type 200).
#[derive(Debug, Clone, Default)]
pub struct SenderReport {
    /// SSRC of the sender.
    pub ssrc: u32,
    /// NTP timestamp, most significant word.
    pub ntp_msw: u32,
    /// NTP timestamp, least significant word.
    pub ntp_lsw: u32,
    /// RTP timestamp corresponding to the NTP timestamp.
    pub rtp_timestamp: u32,
    /// Total number of RTP data packets sent.
    pub sender_packet_count: u32,
    /// Total number of payload octets sent.
    pub sender_octet_count: u32,
    /// Report blocks (one per source being reported).
    pub report_blocks: Vec<ReportBlock>,
}

impl SenderReport {
    /// Parse a Sender Report from a buffer that includes the RTCP header.
    ///
    /// The buffer `b` must start at the first byte of the RTCP header.
    pub fn parse(b: &[u8]) -> Result<Self, ProtocolError> {
        // header(4) + ssrc(4) + sender-info(20) = 28 bytes minimum
        if b.len() < 28 {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        let header = RtcpHeader::parse(b)?;
        let rc = header.count;

        let sr = SenderReport {
            ssrc: u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
            ntp_msw: u32::from_be_bytes([b[8], b[9], b[10], b[11]]),
            ntp_lsw: u32::from_be_bytes([b[12], b[13], b[14], b[15]]),
            rtp_timestamp: u32::from_be_bytes([b[16], b[17], b[18], b[19]]),
            sender_packet_count: u32::from_be_bytes([b[20], b[21], b[22], b[23]]),
            sender_octet_count: u32::from_be_bytes([b[24], b[25], b[26], b[27]]),
            report_blocks: {
                let mut blocks = Vec::with_capacity(rc as usize);
                let mut offset = 28;
                for _ in 0..rc {
                    if offset + REPORT_BLOCK_LEN > b.len() {
                        return Err(ProtocolError::RtpRtcpShortBuffer);
                    }
                    blocks.push(ReportBlock::parse(&b[offset..])?);
                    offset += REPORT_BLOCK_LEN;
                }
                blocks
            },
        };
        Ok(sr)
    }

    /// Extract the "middle 32 bits" of the NTP timestamp, as used for the
    /// LSR field in report blocks.
    pub fn get_middle_ntp(&self) -> u32 {
        let ntp64 = ((self.ntp_msw as u64) << 32) | (self.ntp_lsw as u64);
        ((ntp64 << 16) >> 32) as u32
    }
}

// Receiver Report (RR)

/// RTCP Receiver Report (packet type 201).
#[derive(Debug, Clone, Default)]
pub struct ReceiverReport {
    /// SSRC of the packet sender (the receiver generating this report).
    pub ssrc: u32,
    /// Report blocks.
    pub report_blocks: Vec<ReportBlock>,
}

impl ReceiverReport {
    /// Parse a Receiver Report from a buffer that includes the RTCP header.
    pub fn parse(b: &[u8]) -> Result<Self, ProtocolError> {
        // header(4) + ssrc(4) = 8 bytes minimum
        if b.len() < 8 {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        let header = RtcpHeader::parse(b)?;
        let rc = header.count;

        let mut blocks = Vec::with_capacity(rc as usize);
        let mut offset = 8;
        for _ in 0..rc {
            if offset + REPORT_BLOCK_LEN > b.len() {
                return Err(ProtocolError::RtpRtcpShortBuffer);
            }
            blocks.push(ReportBlock::parse(&b[offset..])?);
            offset += REPORT_BLOCK_LEN;
        }

        Ok(ReceiverReport {
            ssrc: u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
            report_blocks: blocks,
        })
    }

    /// Pack this Receiver Report into a byte vector suitable for sending.
    ///
    /// The format is:
    ///   RTCP header (4 bytes)
    ///   + sender SSRC (4 bytes)
    ///   + N report blocks (24 bytes each)
    pub fn pack(&self) -> Vec<u8> {
        let rc = self.report_blocks.len().min(31) as u8;
        // length in 32-bit words minus 1
        let len_words = 1 + (rc as u16) * 6; // 1 word for SSRC + 6 words per block
        let byte_len = (len_words as usize + 1) * 4;

        let mut buf = vec![0u8; byte_len];

        let header = RtcpHeader {
            version: RTCP_VERSION,
            padding: false,
            count: rc,
            packet_type: RTCP_PT_RR,
            length: len_words,
        };
        header.pack_to(&mut buf);

        buf[4..8].copy_from_slice(&self.ssrc.to_be_bytes());

        let mut offset = 8;
        for block in self.report_blocks.iter().take(rc as usize) {
            block.pack_to(&mut buf[offset..]);
            offset += REPORT_BLOCK_LEN;
        }

        buf
    }
}

// Standalone RR packing (matches Go's Rr.Pack)

/// Pack a standalone Receiver Report packet with a single report block.
///
/// This mirrors the Go `Rr.Pack()` function: it builds the complete RTCP RR
/// packet including header, sender SSRC, and one report block.
pub fn pack_receiver_report(
    sender_ssrc: u32,
    media_ssrc: u32,
    fraction_lost: u8,
    cumulative_lost: u32,
    extended_seq: u32,
    jitter: u32,
    lsr: u32,
) -> Vec<u8> {
    let rr = ReceiverReport {
        ssrc: sender_ssrc,
        report_blocks: vec![ReportBlock {
            ssrc: media_ssrc,
            fraction_lost,
            cumulative_lost,
            highest_seq: extended_seq,
            jitter,
            lsr,
            dlsr: 0,
        }],
    };
    rr.pack()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtcp_header_roundtrip() {
        let h = RtcpHeader {
            version: 2,
            padding: false,
            count: 1,
            packet_type: RTCP_PT_SR,
            length: 6,
        };
        let mut buf = [0u8; 4];
        h.pack_to(&mut buf);

        let parsed = RtcpHeader::parse(&buf).unwrap();
        assert_eq!(parsed.version, 2);
        assert!(!parsed.padding);
        assert_eq!(parsed.count, 1);
        assert_eq!(parsed.packet_type, RTCP_PT_SR);
        assert_eq!(parsed.length, 6);
    }

    #[test]
    fn test_sr_parse() {
        // Build a minimal SR: header + sender info, 0 report blocks.
        let mut buf = vec![0u8; 28];
        // Header: V=2, P=0, RC=0, PT=200, Length=6 (28 bytes / 4 - 1)
        buf[0] = 0x80; // V=2
        buf[1] = RTCP_PT_SR;
        buf[2..4].copy_from_slice(&6u16.to_be_bytes());
        // SSRC
        buf[4..8].copy_from_slice(&0x11223344u32.to_be_bytes());
        // NTP MSW
        buf[8..12].copy_from_slice(&0xAABBCCDDu32.to_be_bytes());
        // NTP LSW
        buf[12..16].copy_from_slice(&0x11223344u32.to_be_bytes());
        // RTP timestamp
        buf[16..20].copy_from_slice(&160u32.to_be_bytes());
        // Packet count
        buf[20..24].copy_from_slice(&100u32.to_be_bytes());
        // Octet count
        buf[24..28].copy_from_slice(&5000u32.to_be_bytes());

        let sr = SenderReport::parse(&buf).unwrap();
        assert_eq!(sr.ssrc, 0x11223344);
        assert_eq!(sr.ntp_msw, 0xAABBCCDD);
        assert_eq!(sr.ntp_lsw, 0x11223344);
        assert_eq!(sr.rtp_timestamp, 160);
        assert_eq!(sr.sender_packet_count, 100);
        assert_eq!(sr.sender_octet_count, 5000);
        assert!(sr.report_blocks.is_empty());
    }

    #[test]
    fn test_rr_roundtrip() {
        let rr = ReceiverReport {
            ssrc: 0xDEADBEEF,
            report_blocks: vec![ReportBlock {
                ssrc: 0x12345678,
                fraction_lost: 25,
                cumulative_lost: 10,
                highest_seq: 65540,
                jitter: 300,
                lsr: 0xABCD0000,
                dlsr: 0x00010000,
            }],
        };

        let packed = rr.pack();
        let parsed = ReceiverReport::parse(&packed).unwrap();

        assert_eq!(parsed.ssrc, 0xDEADBEEF);
        assert_eq!(parsed.report_blocks.len(), 1);
        let rb = &parsed.report_blocks[0];
        assert_eq!(rb.ssrc, 0x12345678);
        assert_eq!(rb.fraction_lost, 25);
        assert_eq!(rb.cumulative_lost, 10);
        assert_eq!(rb.highest_seq, 65540);
        assert_eq!(rb.jitter, 300);
        assert_eq!(rb.lsr, 0xABCD0000);
        assert_eq!(rb.dlsr, 0x00010000);
    }

    #[test]
    fn test_sr_middle_ntp() {
        let sr = SenderReport {
            ntp_msw: 0xAABBCCDD,
            ntp_lsw: 0x11223344,
            ..Default::default()
        };
        // The middle 32 bits of 0xAABBCCDD_11223344 => 0xCCDD1122
        assert_eq!(sr.get_middle_ntp(), 0xCCDD1122);
    }

    #[test]
    fn test_too_short() {
        let buf = [0u8; 2];
        assert!(RtcpHeader::parse(&buf).is_err());
        assert!(SenderReport::parse(&buf).is_err());
        assert!(ReceiverReport::parse(&buf).is_err());
    }
}
