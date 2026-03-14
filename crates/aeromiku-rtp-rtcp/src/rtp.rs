// RTP packet parsing and construction.
//
// RFC 3550 Section 5.1 - RTP Fixed Header Fields
//
//  0                   1                   2                   3
//  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
// |V=2|P|X|  CC   |M|     PT      |       sequence number         |
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
// |                           timestamp                           |
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
// |           synchronization source (SSRC) identifier            |
// +=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+=+
// |            contributing source (CSRC) identifiers             |
// |                             ....                              |
// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+

use aeromiku_core::error::ProtocolError;
use bytes::Bytes;

/// Fixed RTP header length in bytes (without CSRC or extensions).
pub const RTP_FIXED_HEADER_LEN: usize = 12;

/// Default RTP version.
pub const DEFAULT_RTP_VERSION: u8 = 2;

/// NAL unit type constants for H.264 (AVC).
pub const NALU_TYPE_AVC_SINGLE_MAX: u8 = 23;
pub const NALU_TYPE_AVC_STAPA: u8 = 24;
pub const NALU_TYPE_AVC_FUA: u8 = 28;

/// NAL unit type constants for H.265 (HEVC).
pub const NALU_TYPE_HEVC_AP: u8 = 48;
pub const NALU_TYPE_HEVC_FUA: u8 = 49;

/// Maximum RTP/RTCP packet size for UDP reception.
pub const MAX_RTP_RTCP_PACKET_SIZE: usize = 1500;

/// Parsed RTP header.
#[derive(Debug, Clone, Default)]
pub struct RtpHeader {
    /// Protocol version (2 bits), should be 2.
    pub version: u8,
    /// Padding flag (1 bit).
    pub padding: bool,
    /// Extension flag (1 bit).
    pub extension: bool,
    /// CSRC count (4 bits).
    pub csrc_count: u8,
    /// Marker bit (1 bit).
    pub marker: bool,
    /// Payload type (7 bits).
    pub payload_type: u8,
    /// Sequence number (16 bits).
    pub sequence_number: u16,
    /// Timestamp (32 bits) in clock-rate units.
    pub timestamp: u32,
    /// Synchronization source identifier (32 bits).
    pub ssrc: u32,
    /// Contributing source identifiers.
    pub csrc: Vec<u32>,
    /// Extension profile (only present when extension == true).
    pub extension_profile: u16,
    /// Raw extension data (only present when extension == true).
    /// References the parsed packet memory.
    pub extensions: Bytes,
    /// Byte offset into the original buffer where the payload begins.
    payload_offset: usize,
    /// Padding length at the end of the packet (only when padding == true).
    padding_length: usize,
}

impl RtpHeader {
    /// Returns the byte offset to the payload within the raw packet.
    pub fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    /// Returns the padding length at the end of the packet.
    pub fn padding_length(&self) -> usize {
        self.padding_length
    }

    /// Serialize this header into the first 12 bytes of `out`.
    ///
    /// The caller must ensure `out.len() >= RTP_FIXED_HEADER_LEN`.
    /// This only packs the fixed header; CSRC and extensions are not packed.
    pub fn pack_to(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= RTP_FIXED_HEADER_LEN);

        out[0] = (self.version << 6)
            | (u8::from(self.padding) << 5)
            | (u8::from(self.extension) << 4)
            | self.csrc_count;
        out[1] = (u8::from(self.marker) << 7) | self.payload_type;
        out[2..4].copy_from_slice(&self.sequence_number.to_be_bytes());
        out[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
        out[8..12].copy_from_slice(&self.ssrc.to_be_bytes());
    }
}

/// Create a default RTP header with version=2 and all other fields zeroed.
pub fn make_default_rtp_header() -> RtpHeader {
    RtpHeader {
        version: DEFAULT_RTP_VERSION,
        payload_offset: RTP_FIXED_HEADER_LEN,
        ..Default::default()
    }
}

/// Parse an RTP header from a byte buffer.
///
/// Returns the parsed header and the byte offset where the payload starts.
pub fn parse_rtp_header(b: &[u8]) -> Result<(RtpHeader, usize), ProtocolError> {
    if b.len() < RTP_FIXED_HEADER_LEN {
        return Err(ProtocolError::RtpRtcpShortBuffer);
    }

    let mut h = RtpHeader::default();

    h.version = b[0] >> 6;
    h.padding = (b[0] >> 5) & 0x1 != 0;
    h.extension = (b[0] >> 4) & 0x1 != 0;
    h.csrc_count = b[0] & 0x0F;
    h.marker = b[1] >> 7 != 0;
    h.payload_type = b[1] & 0x7F;
    h.sequence_number = u16::from_be_bytes([b[2], b[3]]);
    h.timestamp = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
    h.ssrc = u32::from_be_bytes([b[8], b[9], b[10], b[11]]);

    let mut offset = RTP_FIXED_HEADER_LEN;

    // Parse CSRC list.
    if h.csrc_count > 0 {
        h.csrc = Vec::with_capacity(h.csrc_count as usize);
        for _ in 0..h.csrc_count {
            if offset + 4 > b.len() {
                return Err(ProtocolError::RtpRtcpShortBuffer);
            }
            let csrc = u32::from_be_bytes([
                b[offset],
                b[offset + 1],
                b[offset + 2],
                b[offset + 3],
            ]);
            h.csrc.push(csrc);
            offset += 4;
        }
    }

    // Parse header extension (RFC 3550 section 5.3.1).
    if h.extension {
        if offset + 4 > b.len() {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        h.extension_profile = u16::from_be_bytes([b[offset], b[offset + 1]]);
        offset += 2;
        let extension_length = u16::from_be_bytes([b[offset], b[offset + 1]]) as usize;
        offset += 2;

        let ext_bytes = extension_length * 4;
        if offset + ext_bytes > b.len() {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }
        h.extensions = Bytes::copy_from_slice(&b[offset..offset + ext_bytes]);
        offset += ext_bytes;
    }

    if offset >= b.len() {
        return Err(ProtocolError::RtpRtcpShortBuffer);
    }

    h.payload_offset = offset;

    if h.padding {
        h.padding_length = b[b.len() - 1] as usize;
    }

    Ok((h, offset))
}

/// An RTP packet consisting of a parsed header and the payload bytes.
#[derive(Debug, Clone)]
pub struct RtpPacket {
    /// Parsed RTP header.
    pub header: RtpHeader,
    /// The raw payload data (excluding the header, CSRC, extensions, and padding).
    pub payload: Bytes,
}

impl RtpPacket {
    /// Parse a complete RTP packet from a byte buffer.
    ///
    /// The returned packet owns a copy of the payload bytes.
    pub fn parse(b: &[u8]) -> Result<Self, ProtocolError> {
        let (header, offset) = parse_rtp_header(b)?;

        let end = if header.padding {
            b.len().saturating_sub(header.padding_length)
        } else {
            b.len()
        };

        if offset > end {
            return Err(ProtocolError::RtpRtcpShortBuffer);
        }

        let payload = Bytes::copy_from_slice(&b[offset..end]);

        Ok(RtpPacket { header, payload })
    }

    /// Build an RTP packet from a header and payload.
    ///
    /// Serializes the fixed header and appends the payload.
    pub fn build(header: RtpHeader, payload: &[u8]) -> Self {
        RtpPacket {
            header,
            payload: Bytes::copy_from_slice(payload),
        }
    }

    /// Serialize this packet into a newly-allocated byte vector.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = vec![0u8; RTP_FIXED_HEADER_LEN + self.payload.len()];
        self.header.pack_to(&mut buf);
        buf[RTP_FIXED_HEADER_LEN..].copy_from_slice(&self.payload);
        buf
    }
}

/// Compare two 16-bit sequence numbers, handling wrap-around.
///
/// Returns:
///   -  `0`  if a == b
///   -  `1`  if a > b (accounting for wrap)
///   - `-1`  if a < b (accounting for wrap)
pub fn compare_seq(a: u16, b: u16) -> i32 {
    if a == b {
        return 0;
    }
    if a > b {
        if a - b < 32768 {
            return 1;
        }
        return -1;
    }
    // a < b
    if b - a < 32768 {
        return -1;
    }
    1
}

/// Subtract two 16-bit sequence numbers, handling wrap-around.
///
/// Returns `a - b` as a signed value. If `a` is less than `b` (accounting for
/// wrap), the result is negative.
pub fn sub_seq(a: u16, b: u16) -> i32 {
    if a == b {
        return 0;
    }
    if a > b {
        let d = a - b;
        if d < 16384 {
            return d as i32;
        }
        return d as i32 - 65536;
    }
    // a < b
    let d = b - a;
    if d < 16384 {
        return -(d as i32);
    }
    65536 - d as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compare_seq_equal() {
        assert_eq!(compare_seq(0, 0), 0);
        assert_eq!(compare_seq(100, 100), 0);
        assert_eq!(compare_seq(65535, 65535), 0);
    }

    #[test]
    fn test_compare_seq_normal() {
        assert_eq!(compare_seq(1, 0), 1);
        assert_eq!(compare_seq(0, 1), -1);
        assert_eq!(compare_seq(1000, 500), 1);
        assert_eq!(compare_seq(500, 1000), -1);
    }

    #[test]
    fn test_compare_seq_wrap() {
        // 0 is "greater" than 65535 when wrapping
        assert_eq!(compare_seq(0, 65535), 1);
        assert_eq!(compare_seq(65535, 0), -1);
        assert_eq!(compare_seq(1, 65534), 1);
        assert_eq!(compare_seq(65534, 1), -1);
    }

    #[test]
    fn test_sub_seq() {
        assert_eq!(sub_seq(0, 0), 0);
        assert_eq!(sub_seq(1, 0), 1);
        assert_eq!(sub_seq(0, 1), -1);
        assert_eq!(sub_seq(100, 90), 10);
        assert_eq!(sub_seq(90, 100), -10);
    }

    #[test]
    fn test_sub_seq_wrap() {
        // 0 wraps past 65535
        assert_eq!(sub_seq(0, 65535), 1);
        assert_eq!(sub_seq(65535, 0), -1);
        assert_eq!(sub_seq(1, 65534), 3);
        assert_eq!(sub_seq(65534, 1), -3);
    }

    #[test]
    fn test_parse_minimal_rtp() {
        // Build a minimal RTP packet: V=2, no padding, no ext, CC=0,
        // marker=1, PT=96, seq=1, ts=160, ssrc=0x12345678, payload = [0xAA]
        let mut buf = vec![0u8; 13];
        buf[0] = 0x80; // V=2, P=0, X=0, CC=0
        buf[1] = 0xE0; // M=1, PT=96
        buf[2..4].copy_from_slice(&1u16.to_be_bytes());
        buf[4..8].copy_from_slice(&160u32.to_be_bytes());
        buf[8..12].copy_from_slice(&0x12345678u32.to_be_bytes());
        buf[12] = 0xAA;

        let pkt = RtpPacket::parse(&buf).unwrap();
        assert_eq!(pkt.header.version, 2);
        assert!(!pkt.header.padding);
        assert!(!pkt.header.extension);
        assert_eq!(pkt.header.csrc_count, 0);
        assert!(pkt.header.marker);
        assert_eq!(pkt.header.payload_type, 96);
        assert_eq!(pkt.header.sequence_number, 1);
        assert_eq!(pkt.header.timestamp, 160);
        assert_eq!(pkt.header.ssrc, 0x12345678);
        assert_eq!(&pkt.payload[..], &[0xAA]);
    }

    #[test]
    fn test_parse_rtp_with_csrc() {
        // V=2, P=0, X=0, CC=1, M=0, PT=111, seq=50, ts=3200, ssrc=1, csrc=[2], payload=[0xBB]
        let mut buf = vec![0u8; 17]; // 12 + 4 (csrc) + 1 (payload)
        buf[0] = 0x81; // V=2, P=0, X=0, CC=1
        buf[1] = 0x6F; // M=0, PT=111
        buf[2..4].copy_from_slice(&50u16.to_be_bytes());
        buf[4..8].copy_from_slice(&3200u32.to_be_bytes());
        buf[8..12].copy_from_slice(&1u32.to_be_bytes());
        buf[12..16].copy_from_slice(&2u32.to_be_bytes()); // CSRC
        buf[16] = 0xBB;

        let pkt = RtpPacket::parse(&buf).unwrap();
        assert_eq!(pkt.header.csrc_count, 1);
        assert_eq!(pkt.header.csrc, vec![2]);
        assert_eq!(pkt.header.payload_type, 111);
        assert_eq!(&pkt.payload[..], &[0xBB]);
    }

    #[test]
    fn test_parse_rtp_with_padding() {
        // V=2, P=1, X=0, CC=0, M=0, PT=96, seq=1, ts=0, ssrc=0
        // payload = [0xAA, 0xBB], padding = [0x00, 0x02]  (2 bytes of padding)
        let mut buf = vec![0u8; 16]; // 12 + 2 payload + 2 padding
        buf[0] = 0xA0; // V=2, P=1, X=0, CC=0
        buf[1] = 0x60; // M=0, PT=96
        buf[2..4].copy_from_slice(&1u16.to_be_bytes());
        // ts and ssrc left as 0
        buf[12] = 0xAA;
        buf[13] = 0xBB;
        buf[14] = 0x00; // padding byte
        buf[15] = 0x02; // padding length = 2

        let pkt = RtpPacket::parse(&buf).unwrap();
        assert!(pkt.header.padding);
        assert_eq!(&pkt.payload[..], &[0xAA, 0xBB]);
    }

    #[test]
    fn test_too_short() {
        let buf = [0u8; 5];
        assert!(RtpPacket::parse(&buf).is_err());
    }

    #[test]
    fn test_pack_roundtrip() {
        let mut hdr = make_default_rtp_header();
        hdr.marker = true;
        hdr.payload_type = 96;
        hdr.sequence_number = 42;
        hdr.timestamp = 8000;
        hdr.ssrc = 0xDEADBEEF;

        let payload = b"hello";
        let pkt = RtpPacket::build(hdr, payload);
        let raw = pkt.to_bytes();

        let parsed = RtpPacket::parse(&raw).unwrap();
        assert_eq!(parsed.header.version, 2);
        assert!(parsed.header.marker);
        assert_eq!(parsed.header.payload_type, 96);
        assert_eq!(parsed.header.sequence_number, 42);
        assert_eq!(parsed.header.timestamp, 8000);
        assert_eq!(parsed.header.ssrc, 0xDEADBEEF);
        assert_eq!(&parsed.payload[..], b"hello");
    }
}
