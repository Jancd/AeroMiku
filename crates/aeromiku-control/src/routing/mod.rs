//! Configurable API routing subsystem.
//!
//! Provides a [`RouteRegistry`] that maps logical route names to HTTP method +
//! path pairs.  The default route table covers all livestream and Vision AI
//! endpoints; individual paths can be overridden via [`ApiRoutingConfig`].

use std::collections::HashMap;

use serde::Deserialize;

/// Routing configuration section (appears in the server config JSON).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRoutingConfig {
    /// Logical-name → custom-path overrides.
    #[serde(default)]
    pub overrides: HashMap<String, String>,
}

/// HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    Get,
    Post,
    Patch,
    Delete,
    Put,
}

impl std::fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Put => "PUT",
        };
        f.write_str(s)
    }
}

/// A single route entry: logical name + HTTP method + resolved path.
#[derive(Debug, Clone)]
pub struct RouteEntry {
    /// Logical name, e.g. "livestream.channels.list".
    pub name: String,
    /// HTTP method.
    pub method: HttpMethod,
    /// Resolved path (after overrides), e.g. "/v1/channels".
    pub path: String,
}

/// Registry of all API routes, built once at startup.
#[derive(Debug, Clone)]
pub struct RouteRegistry {
    routes: Vec<RouteEntry>,
}

impl RouteRegistry {
    /// Build the registry from configuration; applies overrides on top of
    /// the default route table.
    pub fn build(config: &ApiRoutingConfig) -> Self {
        let mut routes = Self::default_routes();

        for route in &mut routes {
            if let Some(custom) = config.overrides.get(&route.name) {
                route.path = custom.clone();
            }
        }

        Self { routes }
    }

    /// All registered routes.
    pub fn routes(&self) -> &[RouteEntry] {
        &self.routes
    }

    /// Look up a route by logical name.
    pub fn get(&self, name: &str) -> Option<&RouteEntry> {
        self.routes.iter().find(|r| r.name == name)
    }

    // -----------------------------------------------------------------------
    // Default route table
    // -----------------------------------------------------------------------

    fn default_routes() -> Vec<RouteEntry> {
        vec![
            // -- Livestream: Channels ----------------------------------------
            r("livestream.channels.list",   HttpMethod::Get,    "/v1/channels"),
            r("livestream.channels.get",    HttpMethod::Get,    "/v1/channels/{channelId}"),
            r("livestream.channels.create", HttpMethod::Post,   "/v1/channels"),
            r("livestream.channels.update", HttpMethod::Patch,  "/v1/channels/{channelId}"),
            r("livestream.channels.delete", HttpMethod::Delete, "/v1/channels/{channelId}"),

            // -- Livestream: Server Info -------------------------------------
            r("livestream.server_info.get", HttpMethod::Get,    "/v1/serverInfo"),

            // -- Livestream: Inputs ------------------------------------------
            r("livestream.inputs.list",     HttpMethod::Get,    "/v1/channels/{channelId}/inputs"),
            r("livestream.inputs.get",      HttpMethod::Get,    "/v1/channels/{channelId}/inputs/{inputId}"),

            // -- Livestream: Sessions ----------------------------------------
            r("livestream.sessions.list",   HttpMethod::Get,    "/v1/channels/{channelId}/sessions"),
            r("livestream.sessions.get",    HttpMethod::Get,    "/v1/channels/{channelId}/sessions/{sessionId}"),
            r("livestream.sessions.delete", HttpMethod::Delete, "/v1/channels/{channelId}/sessions/{sessionId}"),

            // -- Livestream: Events ------------------------------------------
            r("livestream.events.list",     HttpMethod::Get,    "/v1/channels/{channelId}/events"),
            r("livestream.events.get",      HttpMethod::Get,    "/v1/channels/{channelId}/events/{eventId}"),
            r("livestream.events.create",   HttpMethod::Post,   "/v1/channels/{channelId}/events"),
            r("livestream.events.delete",   HttpMethod::Delete, "/v1/channels/{channelId}/events/{eventId}"),

            // -- Vision AI: Streams ------------------------------------------
            r("visionai.streams.list",      HttpMethod::Get,    "/v1/visionai/streams"),
            r("visionai.streams.get",       HttpMethod::Get,    "/v1/visionai/streams/{streamId}"),
            r("visionai.streams.create",    HttpMethod::Post,   "/v1/visionai/streams"),
            r("visionai.streams.update",    HttpMethod::Patch,  "/v1/visionai/streams/{streamId}"),
            r("visionai.streams.delete",    HttpMethod::Delete, "/v1/visionai/streams/{streamId}"),

            // -- Vision AI: Events -------------------------------------------
            r("visionai.events.list",       HttpMethod::Get,    "/v1/visionai/streams/{streamId}/events"),
            r("visionai.events.get",        HttpMethod::Get,    "/v1/visionai/streams/{streamId}/events/{eventId}"),
            r("visionai.events.create",     HttpMethod::Post,   "/v1/visionai/streams/{streamId}/events"),
            r("visionai.events.delete",     HttpMethod::Delete, "/v1/visionai/streams/{streamId}/events/{eventId}"),

            // -- Vision AI: Series -------------------------------------------
            r("visionai.series.list",       HttpMethod::Get,    "/v1/visionai/streams/{streamId}/series"),

            // -- Vision AI: Analyses -----------------------------------------
            r("visionai.analyses.list",     HttpMethod::Get,    "/v1/visionai/analyses"),
            r("visionai.analyses.get",      HttpMethod::Get,    "/v1/visionai/analyses/{analysisId}"),
            r("visionai.analyses.create",   HttpMethod::Post,   "/v1/visionai/analyses"),
            r("visionai.analyses.update",   HttpMethod::Patch,  "/v1/visionai/analyses/{analysisId}"),
            r("visionai.analyses.delete",   HttpMethod::Delete, "/v1/visionai/analyses/{analysisId}"),

            // -- Vision AI: Operators ----------------------------------------
            r("visionai.operators.list",    HttpMethod::Get,    "/v1/visionai/operators"),
            r("visionai.operators.get",     HttpMethod::Get,    "/v1/visionai/operators/{operatorId}"),
            r("visionai.operators.create",  HttpMethod::Post,   "/v1/visionai/operators"),
            r("visionai.operators.delete",  HttpMethod::Delete, "/v1/visionai/operators/{operatorId}"),

            // -- Vision AI: Processes ----------------------------------------
            r("visionai.processes.list",    HttpMethod::Get,    "/v1/visionai/processes"),
            r("visionai.processes.get",     HttpMethod::Get,    "/v1/visionai/processes/{processId}"),
            r("visionai.processes.create",  HttpMethod::Post,   "/v1/visionai/processes"),
            r("visionai.processes.delete",  HttpMethod::Delete, "/v1/visionai/processes/{processId}"),
        ]
    }
}

/// Shorthand for building a [`RouteEntry`].
fn r(name: &str, method: HttpMethod, path: &str) -> RouteEntry {
    RouteEntry {
        name: name.to_owned(),
        method,
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_registry_has_all_routes() {
        let cfg = ApiRoutingConfig::default();
        let reg = RouteRegistry::build(&cfg);
        // 16 livestream + 22 visionai = 38 total
        assert_eq!(reg.routes().len(), 38);
    }

    #[test]
    fn override_replaces_path() {
        let mut cfg = ApiRoutingConfig::default();
        cfg.overrides.insert(
            "livestream.channels.list".into(),
            "/api/v2/streams".into(),
        );
        let reg = RouteRegistry::build(&cfg);
        let entry = reg.get("livestream.channels.list").unwrap();
        assert_eq!(entry.path, "/api/v2/streams");
    }
}
