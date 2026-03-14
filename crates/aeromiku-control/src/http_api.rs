//! HTTP API handler — exposes REST endpoints for querying server state and
//! controlling relay sessions.
//!
//! Route summary:
//!
//! | Method | Path                          | Handler            |
//! |--------|-------------------------------|--------------------|
//! | GET    | `/api/stat/group`             | `stat_group`       |
//! | GET    | `/api/stat/all_group`         | `all_group`        |
//! | GET    | `/api/stat/aero_info`          | `aero_info`         |
//! | POST   | `/api/ctrl/start_relay_pull`  | `start_relay_pull` |
//! | POST   | `/api/ctrl/stop_relay_pull`   | `stop_relay_pull`  |
//! | POST   | `/api/ctrl/kick_session`      | `kick_session`     |
//! | POST   | `/api/ctrl/start_rtp_pub`     | `start_rtp_pub`    |

use serde::{Deserialize, Serialize};

use aeromiku_core::model::{AeroInfo, StatGroup};

// Request / Response types

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T: Serialize> {
    pub error_code: i32,
    pub desp: String,
    pub data: T,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            error_code: 0,
            desp: "succ".to_owned(),
            data,
        }
    }

    pub fn err(code: i32, desp: impl Into<String>, data: T) -> Self {
        Self {
            error_code: code,
            desp: desp.into(),
            data,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatGroupRequest {
    pub stream_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartRelayPullRequest {
    pub url: String,
    pub pull_retry_num: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StopRelayPullRequest {
    pub stream_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KickSessionRequest {
    pub stream_name: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartRtpPubRequest {
    pub stream_name: String,
    pub port: u16,
    /// Timeout in milliseconds; 0 means no timeout.
    pub timeout_ms: u32,
    /// Whether this is a TCP-based RTP stream (as opposed to UDP).
    pub is_tcp: bool,
}

// HttpApiHandler

/// HTTP API handler.
///
/// Holds references to server state needed to service API requests. The
/// actual HTTP server integration (e.g. with hyper or axum) is done at the
/// application layer — this struct only provides the handler logic.
#[derive(Debug)]
pub struct HttpApiHandler {
    // TODO: Arc<GroupRegistry>, Arc<AeroInfo>, relay controller handle, etc.
}

impl HttpApiHandler {
    pub fn new() -> Self {
        Self {}
    }

    /// `GET /api/stat/group?stream_name=<name>`
    ///
    /// Returns statistics for a single stream group.
    pub fn stat_group(&self, req: &StatGroupRequest) -> ApiResponse<Option<StatGroup>> {
        // TODO: Look up group by stream_name, return its stats
        let _ = req;
        tracing::debug!(stream = %req.stream_name, "stat_group (stub)");
        ApiResponse::err(
            -1,
            "not implemented",
            None,
        )
    }

    /// `GET /api/stat/all_group`
    ///
    /// Returns statistics for all active stream groups.
    pub fn all_group(&self) -> ApiResponse<Vec<StatGroup>> {
        // TODO: Iterate over all groups in the registry
        tracing::debug!("all_group (stub)");
        ApiResponse::ok(Vec::new())
    }

    /// `GET /api/stat/aero_info`
    ///
    /// Returns server metadata (version, uptime, etc.).
    pub fn aero_info(&self) -> ApiResponse<AeroInfo> {
        // TODO: Return actual server info
        tracing::debug!("aero_info (stub)");
        ApiResponse::ok(AeroInfo::default())
    }

    /// `POST /api/ctrl/start_relay_pull`
    ///
    /// Start a relay pull session from the given URL.
    pub fn start_relay_pull(&self, req: &StartRelayPullRequest) -> ApiResponse<()> {
        // TODO: Parse URL, create relay pull session
        let _ = req;
        tracing::debug!(url = %req.url, "start_relay_pull (stub)");
        ApiResponse::err(-1, "not implemented", ())
    }

    /// `POST /api/ctrl/stop_relay_pull`
    ///
    /// Stop a relay pull session for the given stream.
    pub fn stop_relay_pull(&self, req: &StopRelayPullRequest) -> ApiResponse<()> {
        // TODO: Find and stop the relay pull session
        let _ = req;
        tracing::debug!(stream = %req.stream_name, "stop_relay_pull (stub)");
        ApiResponse::err(-1, "not implemented", ())
    }

    /// `POST /api/ctrl/kick_session`
    ///
    /// Forcibly disconnect a specific session.
    pub fn kick_session(&self, req: &KickSessionRequest) -> ApiResponse<()> {
        // TODO: Find session by ID in the group and dispose it
        let _ = req;
        tracing::debug!(
            stream = %req.stream_name,
            session = %req.session_id,
            "kick_session (stub)"
        );
        ApiResponse::err(-1, "not implemented", ())
    }

    /// `POST /api/ctrl/start_rtp_pub`
    ///
    /// Start listening for an RTP publisher on the given port.
    pub fn start_rtp_pub(&self, req: &StartRtpPubRequest) -> ApiResponse<()> {
        // TODO: Bind UDP/TCP socket, create GB28181 pub session
        let _ = req;
        tracing::debug!(
            stream = %req.stream_name,
            port = req.port,
            "start_rtp_pub (stub)"
        );
        ApiResponse::err(-1, "not implemented", ())
    }
}

impl Default for HttpApiHandler {
    fn default() -> Self {
        Self::new()
    }
}
