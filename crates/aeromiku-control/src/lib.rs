//! Control plane — HTTP API, HTTP notifications, and authentication.

pub mod api;
pub mod http_notify;
pub mod routing;
pub mod simple_auth;

pub use http_notify::HttpNotifySink;
pub use api::ApiHandler;
pub use routing::{ApiRoutingConfig, RouteRegistry};
pub use simple_auth::SimpleAuthenticator;
