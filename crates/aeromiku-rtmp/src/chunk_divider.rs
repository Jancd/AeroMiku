use aeromiku_core::model::RtmpHeader;

use crate::{LOCAL_CHUNK_SIZE, MAX_HEADER_SIZE, MAX_TIMESTAMP_IN_MSG_HEADER};

/// Divide an RTMP message into chunks for sending.
///
/// Uses fmt0 for the first chunk and fmt3 for continuation chunks.
pub fn message_to_chunks(message: &[u8], header: &RtmpHeader) -> Vec<u8> {
    let chunk_size = LOCAL_CHUNK_SIZE as usize;
    if message.is_empty() {
        return Vec::new();
    }

    let num_chunks = (message.len() + chunk_size - 1) / chunk_size;
    let mut out = Vec::with_capacity(message.len() + num_chunks * MAX_HEADER_SIZE);

    let mut prev_header: Option<&RtmpHeader> = None;
    for i in 0..num_chunks {
        let start = i * chunk_size;
        let end = ((i + 1) * chunk_size).min(message.len());
        let chunk_body = &message[start..end];

        write_chunk_header(&mut out, header, prev_header);
        out.extend_from_slice(chunk_body);

        prev_header = Some(header);
    }

    out
}

fn write_chunk_header(out: &mut Vec<u8>, header: &RtmpHeader, prev_header: Option<&RtmpHeader>) {
    let (fmt, timestamp) = if let Some(prev) = prev_header {
        if header.msg_stream_id != prev.msg_stream_id {
            (0u8, header.timestamp_abs)
        } else {
            let mut f = 1u8;
            if header.msg_len == prev.msg_len && header.msg_type_id == prev.msg_type_id {
                f = 2;
                if header.timestamp_abs == prev.timestamp_abs {
                    f = 3;
                }
            }
            let ts = if header.timestamp_abs > MAX_TIMESTAMP_IN_MSG_HEADER {
                header.timestamp_abs
            } else {
                header.timestamp_abs - prev.timestamp_abs
            };
            (f, ts)
        }
    } else {
        (0u8, header.timestamp_abs)
    };

    // Basic header: fmt + csid
    let first_byte = fmt << 6;
    if header.csid >= 2 && header.csid <= 63 {
        out.push(first_byte | header.csid as u8);
    } else if header.csid >= 64 && header.csid <= 319 {
        out.push(first_byte); // csid field = 0
        out.push((header.csid - 64) as u8);
    } else {
        out.push(first_byte | 1); // csid field = 1
        let v = header.csid - 64;
        out.push(v as u8);
        out.push((v >> 8) as u8);
    }

    // Message header fields based on fmt
    if fmt <= 2 {
        let ts_val = if timestamp > MAX_TIMESTAMP_IN_MSG_HEADER {
            MAX_TIMESTAMP_IN_MSG_HEADER
        } else {
            timestamp
        };
        out.push((ts_val >> 16) as u8);
        out.push((ts_val >> 8) as u8);
        out.push(ts_val as u8);

        if fmt <= 1 {
            out.push((header.msg_len >> 16) as u8);
            out.push((header.msg_len >> 8) as u8);
            out.push(header.msg_len as u8);
            out.push(header.msg_type_id);

            if fmt == 0 {
                // Little-endian stream ID
                out.push(header.msg_stream_id as u8);
                out.push((header.msg_stream_id >> 8) as u8);
                out.push((header.msg_stream_id >> 16) as u8);
                out.push((header.msg_stream_id >> 24) as u8);
            }
        }
    }

    // Extended timestamp
    if timestamp > MAX_TIMESTAMP_IN_MSG_HEADER {
        out.push((timestamp >> 24) as u8);
        out.push((timestamp >> 16) as u8);
        out.push((timestamp >> 8) as u8);
        out.push(timestamp as u8);
    }
}

/// Write a single fmt0 chunk header for signaling messages (csid <= 63).
pub fn write_single_chunk_header(out: &mut [u8], csid: u32, body_len: usize, type_id: u8, stream_id: u32) {
    assert!(csid <= 63);
    out[0] = csid as u8; // fmt=0
    // timestamp = 0
    out[1] = 0;
    out[2] = 0;
    out[3] = 0;
    // msg length (BE 24-bit)
    out[4] = (body_len >> 16) as u8;
    out[5] = (body_len >> 8) as u8;
    out[6] = body_len as u8;
    // type id
    out[7] = type_id;
    // stream id (LE 32-bit)
    out[8] = stream_id as u8;
    out[9] = (stream_id >> 8) as u8;
    out[10] = (stream_id >> 16) as u8;
    out[11] = (stream_id >> 24) as u8;
}
