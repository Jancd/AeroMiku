//! Control plane — HTTP API, HTTP notifications, and authentication.

pub mod http_api;
pub mod http_notify;
pub mod simple_auth;

pub use http_api::HttpApiHandler;
pub use http_notify::HttpNotifySink;
pub use simple_auth::SimpleAuthenticator;
