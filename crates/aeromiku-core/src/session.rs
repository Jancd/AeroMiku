use std::fmt;

use crate::model::{StatSession, StreamId};

// Session protocol and base type enums

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SessionProtocol {
    Customize = 1,
    Rtmp = 2,
    Rtsp = 3,
    Flv = 4,
    Ts = 5,
    Ps = 6,
    Hls = 7,
}

impl SessionProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Customize => "CUSTOMIZE",
            Self::Rtmp => "RTMP",
            Self::Rtsp => "RTSP",
            Self::Flv => "FLV",
            Self::Ts => "TS",
            Self::Ps => "PS",
            Self::Hls => "HLS",
        }
    }
}

impl fmt::Display for SessionProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SessionBaseType {
    PubSub = 1,
    Pub = 2,
    Sub = 3,
    Push = 4,
    Pull = 5,
}

impl SessionBaseType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PubSub => "PUBSUB",
            Self::Pub => "PUB",
            Self::Sub => "SUB",
            Self::Push => "PUSH",
            Self::Pull => "PULL",
        }
    }
}

impl fmt::Display for SessionBaseType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// SessionType — composite of protocol + base type

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionType {
    pub protocol: SessionProtocol,
    pub base_type: SessionBaseType,
}

impl SessionType {
    pub const CUSTOMIZE_PUB: Self = Self {
        protocol: SessionProtocol::Customize,
        base_type: SessionBaseType::Pub,
    };
    pub const RTMP_SERVER_SESSION: Self = Self {
        protocol: SessionProtocol::Rtmp,
        base_type: SessionBaseType::PubSub,
    };
    pub const RTMP_PUSH: Self = Self {
        protocol: SessionProtocol::Rtmp,
        base_type: SessionBaseType::Push,
    };
    pub const RTMP_PULL: Self = Self {
        protocol: SessionProtocol::Rtmp,
        base_type: SessionBaseType::Pull,
    };
    pub const RTSP_PUB: Self = Self {
        protocol: SessionProtocol::Rtsp,
        base_type: SessionBaseType::Pub,
    };
    pub const RTSP_SUB: Self = Self {
        protocol: SessionProtocol::Rtsp,
        base_type: SessionBaseType::Sub,
    };
    pub const RTSP_PUSH: Self = Self {
        protocol: SessionProtocol::Rtsp,
        base_type: SessionBaseType::Push,
    };
    pub const RTSP_PULL: Self = Self {
        protocol: SessionProtocol::Rtsp,
        base_type: SessionBaseType::Pull,
    };
    pub const FLV_SUB: Self = Self {
        protocol: SessionProtocol::Flv,
        base_type: SessionBaseType::Sub,
    };
    pub const FLV_PULL: Self = Self {
        protocol: SessionProtocol::Flv,
        base_type: SessionBaseType::Pull,
    };
    pub const TS_SUB: Self = Self {
        protocol: SessionProtocol::Ts,
        base_type: SessionBaseType::Sub,
    };
    pub const PS_PUB: Self = Self {
        protocol: SessionProtocol::Ps,
        base_type: SessionBaseType::Pub,
    };
    pub const HLS_SUB: Self = Self {
        protocol: SessionProtocol::Hls,
        base_type: SessionBaseType::Sub,
    };

    /// Unique key prefix, e.g. `"RTMPPUBSUB"`, `"RTSPPUB"`.
    pub fn uk_prefix(&self) -> String {
        format!("{}{}", self.protocol.as_str(), self.base_type.as_str())
    }
}

// Session trait — base contract for all sessions

pub trait Session: Send + Sync {
    fn unique_key(&self) -> &str;
    fn url(&self) -> &str;
    fn app_name(&self) -> &str;
    fn stream_name(&self) -> &str;
    fn raw_query(&self) -> &str;
    fn session_type(&self) -> SessionType;

    fn stream_id(&self) -> StreamId {
        StreamId::new(self.app_name(), self.stream_name())
    }

    /// Periodic call to compute bitrate.
    fn update_stat(&self, interval_ms: u32);

    /// Get session statistics snapshot.
    fn get_stat(&self) -> StatSession;

    /// Check if session has been reading/writing since last call.
    /// Returns (read_alive, write_alive).
    fn is_alive(&self) -> (bool, bool);

    /// Dispose (close) the session.
    fn dispose(&self);
}

// Output protocol enum (for subscriber routing)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutProtocol {
    Rtmp,
    HttpFlv,
    HttpTs,
    Rtsp,
    Hls,
}
