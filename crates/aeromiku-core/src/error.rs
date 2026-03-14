use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    // Generic
    #[error("buffer too short: need {need}, actual {actual}")]
    ShortBuffer { need: usize, actual: usize },

    #[error("file not found: {0}")]
    FileNotExist(String),

    #[error("invalid url: {0}")]
    InvalidUrl(String),

    // Session / Group
    #[error("input stream already exists in group")]
    DupInStream,

    #[error("input stream already disposed")]
    DisposedInStream,

    // Auth
    #[error("simple auth failed: url param aero_secret not found")]
    SimpleAuthParamNotFound,

    #[error("simple auth failed: url param aero_secret invalid")]
    SimpleAuthFailed,

    // IO
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    // AMF0
    #[error("invalid amf0 type: {0:#04x}")]
    AmfInvalidType(u8),

    #[error("too short to unmarshal amf0 data")]
    AmfTooShort,

    #[error("amf0 key not found: {0}")]
    AmfNotExist(String),

    // RTMP
    #[error("rtmp buffer too short: need {need}, actual {actual}")]
    RtmpShortBuffer { need: usize, actual: usize },

    #[error("rtmp unexpected message: {0}")]
    RtmpUnexpectedMsg(String),

    // RTSP
    #[error("rtsp error: {0}")]
    Rtsp(String),

    #[error("rtsp closed by observer")]
    RtspClosedByObserver,

    #[error("rtsp unsupported transport")]
    RtspUnsupportedTransport,

    // RTP/RTCP
    #[error("rtp/rtcp buffer too short")]
    RtpRtcpShortBuffer,

    // SDP
    #[error("sdp parse error: {0}")]
    Sdp(String),

    // Codec
    #[error("aac error: {0}")]
    Aac(String),

    #[error("invalid sampling frequency index: {0}")]
    AacSamplingFrequencyIndex(u8),

    #[error("avc error: {0}")]
    Avc(String),

    #[error("hevc error: {0}")]
    Hevc(String),

    // HLS
    #[error("hls error: {0}")]
    Hls(String),

    #[error("hls session not found")]
    HlsSessionNotFound,

    // GB28181
    #[error("gb28181 error: {0}")]
    Gb28181(String),

    // MPEG-TS
    #[error("mpegts error: {0}")]
    MpegTs(String),

    // IO
    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Core(#[from] CoreError),
}

pub type CoreResult<T> = Result<T, CoreError>;
pub type ProtocolResult<T> = Result<T, ProtocolError>;
