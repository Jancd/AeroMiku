//! Live Stream API resource types, modelled after Google Cloud Live Stream API.

use serde::{Deserialize, Serialize};

use crate::model::{AeroInfo, StatGroup, StatSession};

// ---------------------------------------------------------------------------
// Channel
// ---------------------------------------------------------------------------

/// A live-streaming channel (maps to a stream group in the server).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    /// Resource name, e.g. "channels/{app_name}/{stream_name}".
    pub name: String,
    /// Human-readable display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Application name (RTMP app).
    pub app_name: String,
    /// Stream name (RTMP stream key).
    pub stream_name: String,
    /// Current channel state.
    pub state: ChannelState,
    /// Active audio codec (e.g. "AAC").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_codec: Option<String>,
    /// Active video codec (e.g. "H264").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_codec: Option<String>,
    /// Video resolution "WxH".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    /// Creation timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    /// Last update timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ChannelState {
    /// Channel exists but has no active publisher.
    Stopped,
    /// Channel is actively streaming.
    Streaming,
    /// Channel is starting up.
    Starting,
    /// Channel is awaiting an input connection.
    AwaitingInput,
}

/// Request body for creating a channel.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChannelRequest {
    pub app_name: String,
    pub stream_name: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl From<&StatGroup> for Channel {
    fn from(g: &StatGroup) -> Self {
        let state = if g.stat_pub.is_some() {
            ChannelState::Streaming
        } else {
            ChannelState::Stopped
        };

        let resolution = if g.video_width > 0 && g.video_height > 0 {
            Some(format!("{}x{}", g.video_width, g.video_height))
        } else {
            None
        };

        Channel {
            name: format!("channels/{}/{}", g.app_name, g.stream_name),
            display_name: None,
            app_name: g.app_name.clone(),
            stream_name: g.stream_name.clone(),
            state,
            audio_codec: if g.audio_codec.is_empty() {
                None
            } else {
                Some(g.audio_codec.clone())
            },
            video_codec: if g.video_codec.is_empty() {
                None
            } else {
                Some(g.video_codec.clone())
            },
            resolution,
            create_time: None,
            update_time: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// An input source attached to a channel (publisher or relay-pull session).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    /// Resource name, e.g. "channels/{channelId}/inputs/{inputId}".
    pub name: String,
    /// Session identifier.
    pub session_id: String,
    /// Protocol (e.g. "RTMP", "RTSP").
    pub protocol: String,
    /// Remote peer address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_addr: Option<String>,
    /// Input state.
    pub state: InputState,
    /// Total bytes received.
    pub bytes: u64,
    /// Current bitrate in kbit/s.
    pub bitrate_kbits: i32,
    /// When the input session started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InputState {
    Active,
    Idle,
}

// ---------------------------------------------------------------------------
// Event
// ---------------------------------------------------------------------------

/// A channel event (relay pull start, RTP publisher start, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// Resource name, e.g. "channels/{channelId}/events/{eventId}".
    pub name: String,
    /// Event type discriminator.
    pub event_type: EventType,
    /// Current state.
    pub state: EventState,
    /// Type-specific configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<EventConfig>,
    /// When the event was created.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    /// When the event was last updated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventType {
    RelayPull,
    RtpPublisher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventState {
    Pending,
    Running,
    Succeeded,
    Failed,
}

/// Event type-specific configuration (one-of pattern).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventConfig {
    RelayPull(RelayPullConfig),
    RtpPublisher(RtpPublisherConfig),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayPullConfig {
    /// Source URL to pull from.
    pub url: String,
    /// Number of retry attempts.
    #[serde(default)]
    pub pull_retry_num: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtpPublisherConfig {
    /// Listening port for RTP.
    pub port: u16,
    /// Timeout in milliseconds; 0 means no timeout.
    #[serde(default)]
    pub timeout_ms: Option<u32>,
    /// Whether to use TCP (vs UDP).
    #[serde(default)]
    pub is_tcp: bool,
}

/// Request body for creating an event on a channel.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEventRequest {
    pub event_type: EventType,
    pub config: EventConfig,
}

// ---------------------------------------------------------------------------
// SessionResource
// ---------------------------------------------------------------------------

/// A subscriber or publisher session attached to a channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResource {
    /// Resource name, e.g. "channels/{channelId}/sessions/{sessionId}".
    pub name: String,
    /// Unique session identifier.
    pub session_id: String,
    /// Protocol (e.g. "RTMP", "HTTP-FLV").
    pub protocol: String,
    /// Session role (e.g. "Pub", "Sub", "Pull").
    pub base_type: String,
    /// Remote peer address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_addr: Option<String>,
    /// Total bytes transferred.
    pub bytes: u64,
    /// Current bitrate in kbit/s.
    pub bitrate_kbits: i32,
    /// When the session started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
}

impl From<&StatSession> for SessionResource {
    fn from(s: &StatSession) -> Self {
        SessionResource {
            name: format!("sessions/{}", s.session_id),
            session_id: s.session_id.clone(),
            protocol: s.protocol.clone(),
            base_type: s.base_type.clone(),
            remote_addr: if s.remote_addr.is_empty() {
                None
            } else {
                Some(s.remote_addr.clone())
            },
            bytes: s.read_bytes_sum + s.wrote_bytes_sum,
            bitrate_kbits: s.bitrate_kbits,
            start_time: if s.start_time.is_empty() {
                None
            } else {
                Some(s.start_time.clone())
            },
        }
    }
}

// ---------------------------------------------------------------------------
// ServerInfo
// ---------------------------------------------------------------------------

/// Server metadata resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Server identifier.
    pub server_id: String,
    /// Binary build information.
    pub binary_info: String,
    /// AeroMiku version.
    pub version: String,
    /// HTTP API version.
    pub api_version: String,
    /// Notification protocol version.
    pub notify_version: String,
    /// Server start timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    /// Seconds since server start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_seconds: Option<u64>,
}

impl From<&AeroInfo> for ServerInfo {
    fn from(info: &AeroInfo) -> Self {
        ServerInfo {
            server_id: info.server_id.clone(),
            binary_info: info.bin_info.clone(),
            version: info.aero_version.clone(),
            api_version: info.api_version.clone(),
            notify_version: info.notify_version.clone(),
            start_time: if info.start_time.is_empty() {
                None
            } else {
                Some(info.start_time.clone())
            },
            uptime_seconds: None,
        }
    }
}
