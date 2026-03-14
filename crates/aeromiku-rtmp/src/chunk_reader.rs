use std::collections::HashMap;

use aeromiku_core::model::{RtmpHeader, RtmpMsg};
use bytes::{Bytes, BytesMut};
use tokio::io::AsyncReadExt;

use crate::{DEFAULT_CHUNK_SIZE, MAX_TIMESTAMP_IN_MSG_HEADER};

/// Internal per-CSID stream state used during chunk reassembly.
struct ChunkStream {
    header: RtmpHeader,
    timestamp: u32,
    abs_ts_flag: bool,
    msg_buf: BytesMut,
}

impl ChunkStream {
    fn new() -> Self {
        Self {
            header: RtmpHeader::default(),
            timestamp: 0,
            abs_ts_flag: false,
            msg_buf: BytesMut::new(),
        }
    }

    fn to_rtmp_msg(&self) -> RtmpMsg {
        RtmpMsg {
            header: self.header.clone(),
            payload: Bytes::copy_from_slice(&self.msg_buf),
        }
    }
}

/// Reads RTMP chunks from a stream and reassembles them into complete messages.
pub struct ChunkReader {
    peer_chunk_size: u32,
    csid_map: HashMap<u32, ChunkStream>,
}

impl ChunkReader {
    pub fn new() -> Self {
        Self {
            peer_chunk_size: DEFAULT_CHUNK_SIZE,
            csid_map: HashMap::new(),
        }
    }

    pub fn set_peer_chunk_size(&mut self, size: u32) {
        self.peer_chunk_size = size;
    }

    /// Read one complete RTMP message from the async reader.
    /// Returns `None` if the connection is closed.
    pub async fn read_msg<R: AsyncReadExt + Unpin>(
        &mut self,
        reader: &mut R,
    ) -> std::io::Result<Option<RtmpMsg>> {
        loop {
            let mut first_byte = [0u8; 1];
            match reader.read_exact(&mut first_byte).await {
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e),
            }

            // Parse fmt (2 bits) and csid (6 bits, variable)
            let fmt = (first_byte[0] >> 6) & 0x03;
            let mut csid = (first_byte[0] & 0x3F) as u32;

            match csid {
                0 => {
                    let mut b = [0u8; 1];
                    reader.read_exact(&mut b).await?;
                    csid = 64 + b[0] as u32;
                }
                1 => {
                    let mut b = [0u8; 2];
                    reader.read_exact(&mut b).await?;
                    csid = 64 + b[0] as u32 + (b[1] as u32) * 256;
                }
                _ => {}
            }

            let stream = self.csid_map.entry(csid).or_insert_with(ChunkStream::new);

            // Read message header based on fmt
            match fmt {
                0 => {
                    let mut h = [0u8; 11];
                    reader.read_exact(&mut h).await?;
                    stream.timestamp = be_u24(&h[0..3]);
                    stream.header.timestamp_abs = stream.timestamp;
                    stream.abs_ts_flag = true;
                    stream.header.msg_len = be_u24(&h[3..6]);
                    stream.header.msg_type_id = h[6];
                    stream.header.msg_stream_id = le_u32(&h[7..11]);
                    stream.msg_buf.clear();
                    stream.msg_buf.reserve(stream.header.msg_len as usize);
                }
                1 => {
                    let mut h = [0u8; 7];
                    reader.read_exact(&mut h).await?;
                    stream.timestamp = be_u24(&h[0..3]);
                    stream.header.msg_len = be_u24(&h[3..6]);
                    stream.header.msg_type_id = h[6];
                    stream.msg_buf.clear();
                    stream.msg_buf.reserve(stream.header.msg_len as usize);
                }
                2 => {
                    let mut h = [0u8; 3];
                    reader.read_exact(&mut h).await?;
                    stream.timestamp = be_u24(&h[0..3]);
                }
                3 => {
                    // No header fields
                }
                _ => unreachable!(),
            }

            // Extended timestamp
            if stream.timestamp >= MAX_TIMESTAMP_IN_MSG_HEADER {
                let mut ext = [0u8; 4];
                reader.read_exact(&mut ext).await?;
                let new_ts = u32::from_be_bytes(ext);
                stream.timestamp = new_ts;
                match fmt {
                    0 => {
                        stream.header.timestamp_abs = stream.timestamp;
                    }
                    1 | 2 => {
                        stream.header.timestamp_abs =
                            stream.header.timestamp_abs - MAX_TIMESTAMP_IN_MSG_HEADER + stream.timestamp;
                    }
                    _ => {}
                }
            }

            // Calculate how many bytes to read for this chunk
            let remaining = stream.header.msg_len - stream.msg_buf.len() as u32;
            let needed = remaining.min(self.peer_chunk_size) as usize;

            // Read chunk body
            let start = stream.msg_buf.len();
            stream.msg_buf.resize(start + needed, 0);
            reader.read_exact(&mut stream.msg_buf[start..start + needed]).await?;

            // Check if message is complete
            if stream.msg_buf.len() as u32 == stream.header.msg_len {
                // Handle SetChunkSize
                if stream.header.msg_type_id == aeromiku_core::model::rtmp::TYPE_ID_SET_CHUNK_SIZE
                    && stream.msg_buf.len() >= 4
                {
                    let val = u32::from_be_bytes([
                        stream.msg_buf[0],
                        stream.msg_buf[1],
                        stream.msg_buf[2],
                        stream.msg_buf[3],
                    ]);
                    self.peer_chunk_size = val;
                }

                stream.header.csid = csid;
                if !stream.abs_ts_flag {
                    stream.header.timestamp_abs += stream.timestamp;
                }
                stream.abs_ts_flag = false;

                let msg = stream.to_rtmp_msg();
                stream.msg_buf.clear();
                return Ok(Some(msg));
            }
        }
    }
}

#[inline]
fn be_u24(b: &[u8]) -> u32 {
    (b[0] as u32) << 16 | (b[1] as u32) << 8 | (b[2] as u32)
}

#[inline]
fn le_u32(b: &[u8]) -> u32 {
    b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16 | (b[3] as u32) << 24
}
