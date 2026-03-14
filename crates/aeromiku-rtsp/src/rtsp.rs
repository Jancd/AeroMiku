//! RTSP protocol constants, message parsing, and header utilities.
//!
//! Reference: RFC 2326 (RTSP/1.0), RFC 7826 (RTSP/2.0).

use std::collections::HashMap;

// RTSP Methods

/// RTSP request methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    Options,
    Describe,
    Setup,
    Play,
    Teardown,
    Announce,
    Record,
    Pause,
    GetParameter,
    SetParameter,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Options => "OPTIONS",
            Self::Describe => "DESCRIBE",
            Self::Setup => "SETUP",
            Self::Play => "PLAY",
            Self::Teardown => "TEARDOWN",
            Self::Announce => "ANNOUNCE",
            Self::Record => "RECORD",
            Self::Pause => "PAUSE",
            Self::GetParameter => "GET_PARAMETER",
            Self::SetParameter => "SET_PARAMETER",
        }
    }

    /// Parse a method string (case-insensitive).
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_ascii_uppercase().as_str() {
            "OPTIONS" => Some(Self::Options),
            "DESCRIBE" => Some(Self::Describe),
            "SETUP" => Some(Self::Setup),
            "PLAY" => Some(Self::Play),
            "TEARDOWN" => Some(Self::Teardown),
            "ANNOUNCE" => Some(Self::Announce),
            "RECORD" => Some(Self::Record),
            "PAUSE" => Some(Self::Pause),
            "GET_PARAMETER" => Some(Self::GetParameter),
            "SET_PARAMETER" => Some(Self::SetParameter),
            _ => None,
        }
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// RTSP Status Codes

/// Common RTSP status codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCode(pub u16);

impl StatusCode {
    // 1xx Informational
    pub const CONTINUE: Self = Self(100);

    // 2xx Success
    pub const OK: Self = Self(200);

    // 3xx Redirection
    pub const MOVED_PERMANENTLY: Self = Self(301);
    pub const MOVED_TEMPORARILY: Self = Self(302);

    // 4xx Client Error
    pub const BAD_REQUEST: Self = Self(400);
    pub const UNAUTHORIZED: Self = Self(401);
    pub const FORBIDDEN: Self = Self(403);
    pub const NOT_FOUND: Self = Self(404);
    pub const METHOD_NOT_ALLOWED: Self = Self(405);
    pub const NOT_ACCEPTABLE: Self = Self(406);
    pub const REQUEST_TIMEOUT: Self = Self(408);
    pub const UNSUPPORTED_TRANSPORT: Self = Self(461);
    pub const SESSION_NOT_FOUND: Self = Self(454);

    // 5xx Server Error
    pub const INTERNAL_SERVER_ERROR: Self = Self(500);
    pub const NOT_IMPLEMENTED: Self = Self(501);
    pub const SERVICE_UNAVAILABLE: Self = Self(503);
    pub const RTSP_VERSION_NOT_SUPPORTED: Self = Self(505);

    pub fn reason_phrase(self) -> &'static str {
        match self.0 {
            100 => "Continue",
            200 => "OK",
            301 => "Moved Permanently",
            302 => "Moved Temporarily",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            406 => "Not Acceptable",
            408 => "Request Timeout",
            454 => "Session Not Found",
            461 => "Unsupported Transport",
            500 => "Internal Server Error",
            501 => "Not Implemented",
            503 => "Service Unavailable",
            505 => "RTSP Version Not Supported",
            _ => "Unknown",
        }
    }
}

impl std::fmt::Display for StatusCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.0, self.reason_phrase())
    }
}

// RTSP Version

pub const VERSION_1_0: &str = "RTSP/1.0";

// Common header names

pub const HEADER_CSEQ: &str = "CSeq";
pub const HEADER_CONTENT_TYPE: &str = "Content-Type";
pub const HEADER_CONTENT_LENGTH: &str = "Content-Length";
pub const HEADER_TRANSPORT: &str = "Transport";
pub const HEADER_SESSION: &str = "Session";
pub const HEADER_PUBLIC: &str = "Public";
pub const HEADER_USER_AGENT: &str = "User-Agent";
pub const HEADER_ACCEPT: &str = "Accept";
pub const HEADER_RANGE: &str = "Range";
pub const HEADER_RTP_INFO: &str = "RTP-Info";

// Request / Response parsing (skeleton)

/// A parsed RTSP request.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub uri: String,
    pub version: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// A parsed RTSP response.
#[derive(Debug, Clone)]
pub struct Response {
    pub version: String,
    pub status_code: StatusCode,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// Parse RTSP headers from a `\r\n`-delimited header block.
///
/// The input should NOT include the request/status line.
pub fn parse_headers(header_block: &str) -> HashMap<String, String> {
    let mut headers = HashMap::new();
    for line in header_block.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_owned(), value.trim().to_owned());
        }
    }
    headers
}

/// Try to parse a request line (`METHOD uri RTSP/1.0`).
///
/// Returns `(Method, uri, version)` on success.
pub fn parse_request_line(line: &str) -> Option<(Method, String, String)> {
    let mut parts = line.splitn(3, ' ');
    let method_str = parts.next()?;
    let uri = parts.next()?;
    let version = parts.next()?;
    let method = Method::from_str(method_str)?;
    Some((method, uri.to_owned(), version.trim().to_owned()))
}

/// Try to parse a status line (`RTSP/1.0 200 OK`).
///
/// Returns `(version, StatusCode)` on success.
pub fn parse_status_line(line: &str) -> Option<(String, StatusCode)> {
    let mut parts = line.splitn(3, ' ');
    let version = parts.next()?;
    let code_str = parts.next()?;
    let code: u16 = code_str.parse().ok()?;
    // Ignore the reason phrase — we derive it from the code.
    Some((version.to_owned(), StatusCode(code)))
}

/// Build a simple RTSP response as a byte buffer.
pub fn build_response(
    status: StatusCode,
    cseq: u32,
    extra_headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Vec<u8> {
    let mut resp = format!(
        "{} {}\r\n{}: {}\r\n",
        VERSION_1_0, status, HEADER_CSEQ, cseq
    );
    for &(k, v) in extra_headers {
        resp.push_str(&format!("{}: {}\r\n", k, v));
    }
    if let Some(b) = body {
        resp.push_str(&format!("{}: {}\r\n", HEADER_CONTENT_LENGTH, b.len()));
    }
    resp.push_str("\r\n");

    let mut buf = resp.into_bytes();
    if let Some(b) = body {
        buf.extend_from_slice(b);
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_round_trip() {
        for m in [
            Method::Options,
            Method::Describe,
            Method::Setup,
            Method::Play,
            Method::Teardown,
            Method::Announce,
            Method::Record,
            Method::Pause,
            Method::GetParameter,
            Method::SetParameter,
        ] {
            assert_eq!(Method::from_str(m.as_str()), Some(m));
        }
    }

    #[test]
    fn parse_request_line_ok() {
        let (m, uri, ver) = parse_request_line("OPTIONS rtsp://example.com RTSP/1.0").unwrap();
        assert_eq!(m, Method::Options);
        assert_eq!(uri, "rtsp://example.com");
        assert_eq!(ver, "RTSP/1.0");
    }

    #[test]
    fn parse_status_line_ok() {
        let (ver, code) = parse_status_line("RTSP/1.0 200 OK").unwrap();
        assert_eq!(ver, "RTSP/1.0");
        assert_eq!(code, StatusCode::OK);
    }

    #[test]
    fn parse_headers_basic() {
        let hdrs = parse_headers("CSeq: 1\r\nTransport: RTP/AVP;unicast\r\n");
        assert_eq!(hdrs.get("CSeq"), Some(&"1".to_owned()));
        assert_eq!(
            hdrs.get("Transport"),
            Some(&"RTP/AVP;unicast".to_owned())
        );
    }

    #[test]
    fn build_response_no_body() {
        let resp = build_response(StatusCode::OK, 3, &[("Session", "12345678")], None);
        let s = String::from_utf8(resp).unwrap();
        assert!(s.starts_with("RTSP/1.0 200 OK\r\n"));
        assert!(s.contains("CSeq: 3\r\n"));
        assert!(s.contains("Session: 12345678\r\n"));
        assert!(s.ends_with("\r\n\r\n"));
    }
}
