use bytes::{BufMut, BytesMut};
use tokio::io::AsyncWriteExt;

use aeromiku_core::model::rtmp;

use crate::amf0::{self, Amf0Value, ObjectPair};
use crate::chunk_divider;
use crate::{
    CSID_OVER_CONNECTION, CSID_OVER_STREAM, CSID_PROTOCOL_CONTROL, LOCAL_CHUNK_SIZE, MSID1,
};

/// Encodes and writes RTMP signaling messages.
pub struct MessageWriter {
    buf: BytesMut,
}

impl MessageWriter {
    pub fn new() -> Self {
        Self {
            buf: BytesMut::with_capacity(4096),
        }
    }

    fn reset(&mut self) {
        self.buf.clear();
        // Reserve 12 bytes for the chunk header
        self.buf.resize(12, 0);
    }

    /// Write the buffered message as RTMP chunks.
    pub async fn chunk_and_write<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        csid: u32,
        type_id: u8,
        stream_id: u32,
    ) -> std::io::Result<()> {
        let body_len = self.buf.len() - 12;

        if body_len <= LOCAL_CHUNK_SIZE as usize {
            chunk_divider::write_single_chunk_header(
                &mut self.buf[..12],
                csid,
                body_len,
                type_id,
                stream_id,
            );
            writer.write_all(&self.buf).await?;
        } else {
            let header = aeromiku_core::model::RtmpHeader {
                csid,
                msg_len: body_len as u32,
                msg_type_id: type_id,
                msg_stream_id: stream_id,
                timestamp_abs: 0,
            };
            let body = self.buf[12..].to_vec();
            let chunks = chunk_divider::message_to_chunks(&body, &header);
            writer.write_all(&chunks).await?;
        }
        Ok(())
    }

    // Protocol control messages

    pub async fn write_chunk_size<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        val: u32,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u32(val);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_SET_CHUNK_SIZE, 0)
            .await
    }

    pub async fn write_win_ack_size<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        val: u32,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u32(val);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_WIN_ACK_SIZE, 0)
            .await
    }

    pub async fn write_peer_bandwidth<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        val: u32,
        limit_type: u8,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u32(val);
        self.buf.put_u8(limit_type);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_BANDWIDTH, 0)
            .await
    }

    pub async fn write_acknowledgement<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        seq_num: u32,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u32(seq_num);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_ACK, 0)
            .await
    }

    // User control messages

    pub async fn write_stream_begin<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        stream_id: u32,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u16(rtmp::USER_CONTROL_STREAM_BEGIN as u16);
        self.buf.put_u32(stream_id);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_USER_CONTROL, 0)
            .await
    }

    pub async fn write_stream_is_recorded<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        stream_id: u32,
    ) -> std::io::Result<()> {
        self.reset();
        self.buf.put_u16(rtmp::USER_CONTROL_RECORDED as u16);
        self.buf.put_u32(stream_id);
        self.chunk_and_write(writer, CSID_PROTOCOL_CONTROL, rtmp::TYPE_ID_USER_CONTROL, 0)
            .await
    }

    // Command messages

    pub async fn write_connect_result<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        tid: f64,
        object_encoding: f64,
    ) -> std::io::Result<()> {
        self.reset();
        amf0::write_string(&mut self.buf, "_result");
        amf0::write_number(&mut self.buf, tid);
        amf0::write_object(
            &mut self.buf,
            &[
                ObjectPair {
                    key: "fmsVer".into(),
                    value: Amf0Value::String("FMS/3,0,1,123".into()),
                },
                ObjectPair {
                    key: "capabilities".into(),
                    value: Amf0Value::Number(31.0),
                },
            ],
        );
        amf0::write_object(
            &mut self.buf,
            &[
                ObjectPair {
                    key: "level".into(),
                    value: Amf0Value::String("status".into()),
                },
                ObjectPair {
                    key: "code".into(),
                    value: Amf0Value::String("NetConnection.Connect.Success".into()),
                },
                ObjectPair {
                    key: "description".into(),
                    value: Amf0Value::String("Connection succeeded.".into()),
                },
                ObjectPair {
                    key: "objectEncoding".into(),
                    value: Amf0Value::Number(object_encoding),
                },
            ],
        );
        self.chunk_and_write(writer, CSID_OVER_CONNECTION, rtmp::TYPE_ID_COMMAND_AMF0, 0)
            .await
    }

    pub async fn write_create_stream_result<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        tid: f64,
    ) -> std::io::Result<()> {
        self.reset();
        amf0::write_string(&mut self.buf, "_result");
        amf0::write_number(&mut self.buf, tid);
        amf0::write_null(&mut self.buf);
        amf0::write_number(&mut self.buf, MSID1 as f64);
        self.chunk_and_write(writer, CSID_OVER_CONNECTION, rtmp::TYPE_ID_COMMAND_AMF0, 0)
            .await
    }

    pub async fn write_on_status_publish<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        stream_id: u32,
    ) -> std::io::Result<()> {
        self.reset();
        amf0::write_string(&mut self.buf, "onStatus");
        amf0::write_number(&mut self.buf, 0.0);
        amf0::write_null(&mut self.buf);
        amf0::write_object(
            &mut self.buf,
            &[
                ObjectPair {
                    key: "level".into(),
                    value: Amf0Value::String("status".into()),
                },
                ObjectPair {
                    key: "code".into(),
                    value: Amf0Value::String("NetStream.Publish.Start".into()),
                },
                ObjectPair {
                    key: "description".into(),
                    value: Amf0Value::String("Start publishing".into()),
                },
            ],
        );
        self.chunk_and_write(writer, CSID_OVER_STREAM, rtmp::TYPE_ID_COMMAND_AMF0, stream_id)
            .await
    }

    pub async fn write_on_status_play<W: AsyncWriteExt + Unpin>(
        &mut self,
        writer: &mut W,
        stream_id: u32,
    ) -> std::io::Result<()> {
        self.reset();
        amf0::write_string(&mut self.buf, "onStatus");
        amf0::write_number(&mut self.buf, 0.0);
        amf0::write_null(&mut self.buf);
        amf0::write_object(
            &mut self.buf,
            &[
                ObjectPair {
                    key: "level".into(),
                    value: Amf0Value::String("status".into()),
                },
                ObjectPair {
                    key: "code".into(),
                    value: Amf0Value::String("NetStream.Play.Start".into()),
                },
                ObjectPair {
                    key: "description".into(),
                    value: Amf0Value::String("Start live".into()),
                },
            ],
        );
        self.chunk_and_write(writer, CSID_OVER_STREAM, rtmp::TYPE_ID_COMMAND_AMF0, stream_id)
            .await
    }
}
