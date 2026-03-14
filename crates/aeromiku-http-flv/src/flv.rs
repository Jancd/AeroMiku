use aeromiku_core::model::{rtmp, RtmpMsg};

// FLV format constants

/// FLV file signature bytes: 'F', 'L', 'V'.
pub const FLV_SIGNATURE: [u8; 3] = [0x46, 0x4C, 0x56];

/// FLV version.
pub const FLV_VERSION: u8 = 1;

/// FLV header size in bytes (signature + version + flags + data_offset).
pub const FLV_HEADER_SIZE: usize = 9;

/// Size of the "previous tag size" field that follows the FLV header and each tag.
pub const PREV_TAG_SIZE_FIELD_LEN: usize = 4;

/// Size of an FLV tag header (type + data_size + timestamp + timestamp_ext + stream_id).
pub const TAG_HEADER_SIZE: usize = 11;

// FLV tag type IDs (matches RTMP message type IDs).
pub const TAG_TYPE_AUDIO: u8 = 8;
pub const TAG_TYPE_VIDEO: u8 = 9;
pub const TAG_TYPE_SCRIPT_DATA: u8 = 18;

// FLV header flags byte.
const FLAG_HAS_VIDEO: u8 = 0x01;
const FLAG_HAS_AUDIO: u8 = 0x04;

// FLV header

/// Build a complete FLV header (9 bytes) followed by the initial
/// "previous tag size 0" field (4 bytes), totalling 13 bytes.
///
/// This matches the Go constant `FlvHeader` from `var.go`:
///   `[0x46, 0x4c, 0x56, 0x01, 0x05, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00]`
/// when both `has_audio` and `has_video` are `true`.
pub fn write_flv_header(has_audio: bool, has_video: bool) -> Vec<u8> {
    let mut buf = Vec::with_capacity(FLV_HEADER_SIZE + PREV_TAG_SIZE_FIELD_LEN);

    // Signature: "FLV"
    buf.extend_from_slice(&FLV_SIGNATURE);

    // Version
    buf.push(FLV_VERSION);

    // Flags
    let mut flags: u8 = 0;
    if has_audio {
        flags |= FLAG_HAS_AUDIO;
    }
    if has_video {
        flags |= FLAG_HAS_VIDEO;
    }
    buf.push(flags);

    // Data offset (header size) as big-endian u32 = 9
    buf.extend_from_slice(&(FLV_HEADER_SIZE as u32).to_be_bytes());

    // Previous tag size 0 (first tag has no predecessor)
    buf.extend_from_slice(&0u32.to_be_bytes());

    buf
}

// FLV tag packing

/// Pack a single FLV tag consisting of:
///   - 11-byte tag header
///   - `data` body
///   - 4-byte previous-tag-size (= TAG_HEADER_SIZE + data.len())
///
/// Tag header layout (11 bytes):
///   [0]      tag type
///   [1..4]   data size (big-endian 24-bit)
///   [4..7]   timestamp lower 24 bits (big-endian)
///   [7]      timestamp extension (upper 8 bits)
///   [8..11]  stream ID (always 0)
///
/// This mirrors the Go function `PackHttpflvTag` in `tag.go`.
pub fn write_flv_tag(tag_type: u8, timestamp: u32, data: &[u8]) -> Vec<u8> {
    let data_size = data.len() as u32;
    let tag_size = TAG_HEADER_SIZE + data.len();
    let mut buf = Vec::with_capacity(tag_size + PREV_TAG_SIZE_FIELD_LEN);

    // Tag header (11 bytes)
    // [0] tag type
    buf.push(tag_type);

    // [1..4] data size – big-endian 24 bits
    buf.push((data_size >> 16) as u8);
    buf.push((data_size >> 8) as u8);
    buf.push(data_size as u8);

    // [4..7] timestamp lower 24 bits – big-endian
    buf.push((timestamp >> 16) as u8 & 0xFF);
    buf.push((timestamp >> 8) as u8 & 0xFF);
    buf.push(timestamp as u8 & 0xFF);

    // [7] timestamp extension (upper 8 bits)
    buf.push((timestamp >> 24) as u8);

    // [8..11] stream ID – always 0
    buf.push(0);
    buf.push(0);
    buf.push(0);

    // Body
    buf.extend_from_slice(data);

    // Previous tag size (this tag's total size)
    buf.extend_from_slice(&(tag_size as u32).to_be_bytes());

    buf
}

/// Convert an `RtmpMsg` into a serialised FLV tag (header + body + prev-tag-size).
///
/// The RTMP message type ID is used as the FLV tag type directly because they
/// share the same numeric values:
///   - 8  = audio
///   - 9  = video
///   - 18 = metadata / script data
///
/// The absolute timestamp from the RTMP header is placed into the FLV tag
/// timestamp fields (lower 24 bits + 8-bit extension).
pub fn rtmp_msg_to_flv_tag(msg: &RtmpMsg) -> Vec<u8> {
    let tag_type = match msg.header.msg_type_id {
        rtmp::TYPE_ID_AUDIO => TAG_TYPE_AUDIO,
        rtmp::TYPE_ID_VIDEO => TAG_TYPE_VIDEO,
        rtmp::TYPE_ID_METADATA => TAG_TYPE_SCRIPT_DATA,
        other => other, // pass through for safety
    };
    write_flv_tag(tag_type, msg.header.timestamp_abs, &msg.payload)
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use aeromiku_core::model::RtmpHeader;
    use bytes::Bytes;

    #[test]
    fn flv_header_audio_video() {
        let hdr = write_flv_header(true, true);
        assert_eq!(hdr.len(), 13);
        // Matches the Go FlvHeader constant exactly.
        assert_eq!(
            hdr,
            vec![0x46, 0x4C, 0x56, 0x01, 0x05, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn flv_header_video_only() {
        let hdr = write_flv_header(false, true);
        assert_eq!(hdr[4], 0x01); // only video flag
    }

    #[test]
    fn flv_header_audio_only() {
        let hdr = write_flv_header(true, false);
        assert_eq!(hdr[4], 0x04); // only audio flag
    }

    #[test]
    fn flv_header_neither() {
        let hdr = write_flv_header(false, false);
        assert_eq!(hdr[4], 0x00);
    }

    #[test]
    fn tag_empty_body() {
        let tag = write_flv_tag(TAG_TYPE_VIDEO, 0, &[]);
        // 11 header + 0 body + 4 prev-tag-size = 15
        assert_eq!(tag.len(), 15);
        // tag type
        assert_eq!(tag[0], TAG_TYPE_VIDEO);
        // data size = 0
        assert_eq!(&tag[1..4], &[0, 0, 0]);
        // timestamp = 0
        assert_eq!(&tag[4..8], &[0, 0, 0, 0]);
        // stream ID = 0
        assert_eq!(&tag[8..11], &[0, 0, 0]);
        // prev tag size = 11 (header only)
        assert_eq!(&tag[11..15], &0x0000_000Bu32.to_be_bytes());
    }

    #[test]
    fn tag_with_body_and_timestamp() {
        let body = [0xAA, 0xBB, 0xCC];
        // Timestamp: 0x01_123456 (upper 8 = 0x01, lower 24 = 0x123456)
        let ts: u32 = 0x01_123456;
        let tag = write_flv_tag(TAG_TYPE_AUDIO, ts, &body);
        // 11 + 3 + 4 = 18
        assert_eq!(tag.len(), 18);

        // tag type
        assert_eq!(tag[0], TAG_TYPE_AUDIO);

        // data size = 3
        assert_eq!(&tag[1..4], &[0x00, 0x00, 0x03]);

        // timestamp lower 24 bits: 0x12, 0x34, 0x56
        assert_eq!(tag[4], 0x12);
        assert_eq!(tag[5], 0x34);
        assert_eq!(tag[6], 0x56);

        // timestamp extension (upper 8 bits): 0x01
        assert_eq!(tag[7], 0x01);

        // stream ID
        assert_eq!(&tag[8..11], &[0, 0, 0]);

        // body
        assert_eq!(&tag[11..14], &body);

        // prev tag size = 14
        assert_eq!(&tag[14..18], &14u32.to_be_bytes());
    }

    #[test]
    fn rtmp_msg_to_flv_tag_video() {
        let msg = RtmpMsg {
            header: RtmpHeader {
                csid: 0,
                msg_len: 5,
                msg_type_id: rtmp::TYPE_ID_VIDEO,
                msg_stream_id: 0,
                timestamp_abs: 1000,
            },
            payload: Bytes::from_static(&[0x17, 0x00, 0x00, 0x00, 0x00]),
        };
        let tag = rtmp_msg_to_flv_tag(&msg);
        assert_eq!(tag[0], TAG_TYPE_VIDEO);
        // data size = 5
        assert_eq!(&tag[1..4], &[0x00, 0x00, 0x05]);
        // timestamp 1000 = 0x000003E8 -> lower 24 = 0x0003E8, ext = 0x00
        assert_eq!(tag[4], 0x00);
        assert_eq!(tag[5], 0x03);
        assert_eq!(tag[6], 0xE8);
        assert_eq!(tag[7], 0x00);
        // body matches payload
        assert_eq!(&tag[11..16], &[0x17, 0x00, 0x00, 0x00, 0x00]);
        // prev tag size = 16
        assert_eq!(&tag[16..20], &16u32.to_be_bytes());
    }
}
