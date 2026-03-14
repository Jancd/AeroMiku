// aeromiku-rtp-rtcp: RTP/RTCP packet parsing and construction.

pub mod rtcp;
pub mod rtp;
pub mod rtp_unpacker;

// Re-export primary types for convenient access.
pub use rtcp::{
    pack_receiver_report, ReceiverReport, ReportBlock, RtcpHeader, SenderReport, RTCP_HEADER_LEN,
    RTCP_PT_APP, RTCP_PT_BYE, RTCP_PT_RR, RTCP_PT_SDES, RTCP_PT_SR, RTCP_VERSION,
};
pub use rtp::{
    compare_seq, make_default_rtp_header, parse_rtp_header, sub_seq, RtpHeader, RtpPacket,
    DEFAULT_RTP_VERSION, MAX_RTP_RTCP_PACKET_SIZE, NALU_TYPE_AVC_FUA, NALU_TYPE_AVC_SINGLE_MAX,
    NALU_TYPE_AVC_STAPA, NALU_TYPE_HEVC_AP, NALU_TYPE_HEVC_FUA, RTP_FIXED_HEADER_LEN,
};
pub use rtp_unpacker::{RtpPacketList, RtpUnpacker, SimpleRtpUnpacker};
