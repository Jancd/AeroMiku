//! Simple authentication — validates publish/subscribe requests using a
//! shared secret passed as a URL query parameter (`aero_secret`).
//!
//! Implements the `Authenticator` trait from `aeromiku-core`.

use aeromiku_core::error::{CoreError, CoreResult};
use aeromiku_core::ports::{Authenticator, PubStartInfo, SubStartInfo};

// Configuration

/// Configuration for simple authentication.
#[derive(Debug, Clone)]
pub struct SimpleAuthConfig {
    /// Whether authentication is enabled.
    pub enable: bool,
    /// The expected secret value. Clients must pass
    /// `?aero_secret=<this value>` in the URL.
    pub secret: String,
    /// Whether to also authenticate HLS requests.
    pub enable_hls: bool,
}

impl Default for SimpleAuthConfig {
    fn default() -> Self {
        Self {
            enable: false,
            secret: String::new(),
            enable_hls: false,
        }
    }
}

// SimpleAuthenticator

/// Authenticator that checks for a `aero_secret` query parameter.
#[derive(Debug)]
pub struct SimpleAuthenticator {
    config: SimpleAuthConfig,
}

impl SimpleAuthenticator {
    pub fn new(config: SimpleAuthConfig) -> Self {
        Self { config }
    }

    /// Extract the `aero_secret` value from a URL query string.
    ///
    /// Expects the query string without the leading `?`.
    fn extract_secret(raw_query: &str) -> Option<String> {
        for pair in raw_query.split('&') {
            if let Some((key, value)) = pair.split_once('=') {
                if key == "aero_secret" {
                    return Some(value.to_owned());
                }
            }
        }
        None
    }

    /// Validate the secret from a URL parameter string.
    fn validate(&self, url_param: &str) -> CoreResult<()> {
        if !self.config.enable {
            return Ok(());
        }
        match Self::extract_secret(url_param) {
            Some(s) if s == self.config.secret => Ok(()),
            Some(_) => Err(CoreError::SimpleAuthFailed),
            None => Err(CoreError::SimpleAuthParamNotFound),
        }
    }
}

impl Authenticator for SimpleAuthenticator {
    fn on_pub_start(&self, info: &PubStartInfo) -> CoreResult<()> {
        self.validate(&info.url_param)
    }

    fn on_sub_start(&self, info: &SubStartInfo) -> CoreResult<()> {
        self.validate(&info.url_param)
    }

    fn on_hls(&self, _stream_name: &str, raw_query: &str) -> CoreResult<()> {
        if !self.config.enable || !self.config.enable_hls {
            return Ok(());
        }
        self.validate(raw_query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_secret_found() {
        let s = SimpleAuthenticator::extract_secret("foo=bar&aero_secret=mysecret&baz=1");
        assert_eq!(s, Some("mysecret".to_owned()));
    }

    #[test]
    fn extract_secret_not_found() {
        let s = SimpleAuthenticator::extract_secret("foo=bar&baz=1");
        assert_eq!(s, None);
    }

    #[test]
    fn validate_disabled() {
        let auth = SimpleAuthenticator::new(SimpleAuthConfig::default());
        assert!(auth.validate("").is_ok());
    }

    #[test]
    fn validate_correct_secret() {
        let auth = SimpleAuthenticator::new(SimpleAuthConfig {
            enable: true,
            secret: "abc123".to_owned(),
            enable_hls: false,
        });
        assert!(auth.validate("aero_secret=abc123").is_ok());
    }

    #[test]
    fn validate_wrong_secret() {
        let auth = SimpleAuthenticator::new(SimpleAuthConfig {
            enable: true,
            secret: "abc123".to_owned(),
            enable_hls: false,
        });
        let err = auth.validate("aero_secret=wrong").unwrap_err();
        assert!(matches!(err, CoreError::SimpleAuthFailed));
    }

    #[test]
    fn validate_missing_secret() {
        let auth = SimpleAuthenticator::new(SimpleAuthConfig {
            enable: true,
            secret: "abc123".to_owned(),
            enable_hls: false,
        });
        let err = auth.validate("foo=bar").unwrap_err();
        assert!(matches!(err, CoreError::SimpleAuthParamNotFound));
    }
}
