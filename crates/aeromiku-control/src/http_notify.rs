//! HTTP notification sender — pushes event notifications to a configured
//! callback URL.
//!
//! Implements the `NotifySink` trait from `aeromiku-core`.

use aeromiku_core::model::AeroInfo;
use aeromiku_core::ports::{
    NotifySink, PubStartInfo, PubStopInfo, PullStartInfo, PullStopInfo,
    RtmpConnectInfo, SubStartInfo, SubStopInfo, UpdateInfo,
};

// Configuration

/// Configuration for the HTTP notification sender.
#[derive(Debug, Clone)]
pub struct HttpNotifyConfig {
    /// Whether notifications are enabled.
    pub enable: bool,
    /// Callback URL to POST events to (e.g.
    /// `http://127.0.0.1:10101/on_event`).
    pub on_server_start: String,
    pub on_update: String,
    pub on_pub_start: String,
    pub on_pub_stop: String,
    pub on_sub_start: String,
    pub on_sub_stop: String,
    pub on_relay_pull_start: String,
    pub on_relay_pull_stop: String,
    pub on_rtmp_connect: String,
}

impl Default for HttpNotifyConfig {
    fn default() -> Self {
        Self {
            enable: false,
            on_server_start: String::new(),
            on_update: String::new(),
            on_pub_start: String::new(),
            on_pub_stop: String::new(),
            on_sub_start: String::new(),
            on_sub_stop: String::new(),
            on_relay_pull_start: String::new(),
            on_relay_pull_stop: String::new(),
            on_rtmp_connect: String::new(),
        }
    }
}

// HttpNotifySink

/// Sends HTTP POST notifications for streaming events.
#[derive(Debug)]
pub struct HttpNotifySink {
    config: HttpNotifyConfig,
    // TODO: HTTP client handle (reqwest or hyper client)
}

impl HttpNotifySink {
    pub fn new(config: HttpNotifyConfig) -> Self {
        Self { config }
    }

    /// Post a JSON payload to the given URL.
    ///
    /// This is a fire-and-forget operation — errors are logged but not
    /// propagated.
    fn post_json(&self, url: &str, body: &str) {
        if !self.config.enable || url.is_empty() {
            return;
        }
        // TODO: Phase 2 — use an async HTTP client to POST the body.
        // For now, just log.
        tracing::debug!(url = %url, body_len = body.len(), "post_json (stub)");
    }
}

impl NotifySink for HttpNotifySink {
    fn on_server_start(&self, info: AeroInfo) {
        let body = serde_json::to_string(&info).unwrap_or_default();
        self.post_json(&self.config.on_server_start, &body);
    }

    fn on_update(&self, info: UpdateInfo) {
        let body = serde_json::to_string(&info.groups).unwrap_or_default();
        self.post_json(&self.config.on_update, &body);
    }

    fn on_pub_start(&self, info: PubStartInfo) {
        let body = serde_json::to_string(&PubStartSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_pub_start, &body);
    }

    fn on_pub_stop(&self, info: PubStopInfo) {
        let body = serde_json::to_string(&PubStopSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_pub_stop, &body);
    }

    fn on_sub_start(&self, info: SubStartInfo) {
        let body = serde_json::to_string(&SubStartSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_sub_start, &body);
    }

    fn on_sub_stop(&self, info: SubStopInfo) {
        let body = serde_json::to_string(&SubStopSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_sub_stop, &body);
    }

    fn on_relay_pull_start(&self, info: PullStartInfo) {
        let body = serde_json::to_string(&PullStartSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_relay_pull_start, &body);
    }

    fn on_relay_pull_stop(&self, info: PullStopInfo) {
        let body = serde_json::to_string(&PullStopSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_relay_pull_stop, &body);
    }

    fn on_rtmp_connect(&self, info: RtmpConnectInfo) {
        let body =
            serde_json::to_string(&RtmpConnectSerde::from(&info)).unwrap_or_default();
        self.post_json(&self.config.on_rtmp_connect, &body);
    }
}

// Serde wrappers for notification info types
//
// The core info types don't derive Serialize (they're plain data structs),
// so we provide thin wrappers here.

#[derive(serde::Serialize)]
struct PubStartSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
    has_in_session: bool,
    has_out_session: bool,
}

impl From<&PubStartInfo> for PubStartSerde {
    fn from(v: &PubStartInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
            has_in_session: v.has_in_session,
            has_out_session: v.has_out_session,
        }
    }
}

#[derive(serde::Serialize)]
struct PubStopSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
    has_in_session: bool,
    has_out_session: bool,
}

impl From<&PubStopInfo> for PubStopSerde {
    fn from(v: &PubStopInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
            has_in_session: v.has_in_session,
            has_out_session: v.has_out_session,
        }
    }
}

#[derive(serde::Serialize)]
struct SubStartSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
    has_in_session: bool,
    has_out_session: bool,
}

impl From<&SubStartInfo> for SubStartSerde {
    fn from(v: &SubStartInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
            has_in_session: v.has_in_session,
            has_out_session: v.has_out_session,
        }
    }
}

#[derive(serde::Serialize)]
struct SubStopSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
    has_in_session: bool,
    has_out_session: bool,
}

impl From<&SubStopInfo> for SubStopSerde {
    fn from(v: &SubStopInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
            has_in_session: v.has_in_session,
            has_out_session: v.has_out_session,
        }
    }
}

#[derive(serde::Serialize)]
struct PullStartSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
}

impl From<&PullStartInfo> for PullStartSerde {
    fn from(v: &PullStartInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
        }
    }
}

#[derive(serde::Serialize)]
struct PullStopSerde {
    session_id: String,
    protocol: String,
    url: String,
    app_name: String,
    stream_name: String,
    url_param: String,
    remote_addr: String,
}

impl From<&PullStopInfo> for PullStopSerde {
    fn from(v: &PullStopInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            protocol: v.protocol.clone(),
            url: v.url.clone(),
            app_name: v.app_name.clone(),
            stream_name: v.stream_name.clone(),
            url_param: v.url_param.clone(),
            remote_addr: v.remote_addr.clone(),
        }
    }
}

#[derive(serde::Serialize)]
struct RtmpConnectSerde {
    session_id: String,
    remote_addr: String,
    app: String,
    flash_ver: String,
    tc_url: String,
}

impl From<&RtmpConnectInfo> for RtmpConnectSerde {
    fn from(v: &RtmpConnectInfo) -> Self {
        Self {
            session_id: v.session_id.clone(),
            remote_addr: v.remote_addr.clone(),
            app: v.app.clone(),
            flash_ver: v.flash_ver.clone(),
            tc_url: v.tc_url.clone(),
        }
    }
}
