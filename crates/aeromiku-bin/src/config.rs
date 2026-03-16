// Server configuration, loaded from JSON or using defaults.

use serde::Deserialize;

use aeromiku_control::routing::ApiRoutingConfig;

/// Top-level server configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// RTMP listen address (default "0.0.0.0:1935").
    #[serde(default = "default_rtmp_addr")]
    pub rtmp_addr: String,

    /// HTTP-FLV listen address (default "0.0.0.0:8080").
    #[serde(default = "default_httpflv_addr")]
    pub httpflv_addr: String,

    /// HTTP-TS listen address (default "0.0.0.0:8082").
    #[serde(default = "default_httpts_addr")]
    pub httpts_addr: String,

    /// HLS listen address (default "0.0.0.0:8083").
    #[serde(default = "default_hls_addr")]
    pub hls_addr: String,

    /// RTSP listen address (default "0.0.0.0:5544").
    #[serde(default = "default_rtsp_addr")]
    pub rtsp_addr: String,

    /// HTTP API listen address (default "0.0.0.0:8084").
    #[serde(default = "default_api_addr")]
    pub api_addr: String,

    /// GOP cache size (number of GOPs to buffer for new subscribers).
    #[serde(default = "default_gop_num")]
    pub gop_num: usize,

    /// API routing configuration (path overrides, legacy toggle).
    #[serde(default)]
    pub api_routing: ApiRoutingConfig,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            rtmp_addr: default_rtmp_addr(),
            httpflv_addr: default_httpflv_addr(),
            httpts_addr: default_httpts_addr(),
            hls_addr: default_hls_addr(),
            rtsp_addr: default_rtsp_addr(),
            api_addr: default_api_addr(),
            gop_num: default_gop_num(),
            api_routing: ApiRoutingConfig::default(),
        }
    }
}

impl ServerConfig {
    pub fn load(path: &str) -> std::io::Result<Self> {
        let data = std::fs::read_to_string(path)?;
        serde_json::from_str(&data).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

fn default_rtmp_addr() -> String {
    "0.0.0.0:1935".into()
}
fn default_httpflv_addr() -> String {
    "0.0.0.0:8080".into()
}
fn default_httpts_addr() -> String {
    "0.0.0.0:8082".into()
}
fn default_hls_addr() -> String {
    "0.0.0.0:8083".into()
}
fn default_rtsp_addr() -> String {
    "0.0.0.0:5544".into()
}
fn default_api_addr() -> String {
    "0.0.0.0:8084".into()
}
fn default_gop_num() -> usize {
    2
}
