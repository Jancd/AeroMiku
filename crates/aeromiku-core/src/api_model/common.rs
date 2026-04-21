//! Common API types: pagination, field masks, operations, timestamps.

use serde::{Deserialize, Serialize};

/// Pagination request parameters.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListRequest {
    /// Maximum number of items to return (server may return fewer).
    #[serde(default)]
    pub page_size: Option<u32>,
    /// Opaque token from a previous `ListResponse.next_page_token`.
    #[serde(default)]
    pub page_token: Option<String>,
    /// CEL filter expression.
    #[serde(default)]
    pub filter: Option<String>,
    /// Sort order (e.g. "createTime desc").
    #[serde(default)]
    pub order_by: Option<String>,
}

/// Paginated list response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResponse<T: Serialize> {
    /// The page of results.
    pub items: Vec<T>,
    /// Token for the next page, empty if this is the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_page_token: Option<String>,
    /// Estimated total number of items across all pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_size: Option<u32>,
}

impl<T: Serialize> ListResponse<T> {
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            next_page_token: None,
            total_size: Some(0),
        }
    }

    pub fn single_page(items: Vec<T>) -> Self {
        let total = items.len() as u32;
        Self {
            items,
            next_page_token: None,
            total_size: Some(total),
        }
    }

    /// Build a response from a full result set, applying `page_size` truncation
    /// while preserving the true `total_size`.
    pub fn paginate(mut items: Vec<T>, page_size: Option<u32>) -> Self {
        let total = items.len() as u32;
        if let Some(ps) = page_size {
            items.truncate(ps as usize);
        }
        Self {
            items,
            next_page_token: None,
            total_size: Some(total),
        }
    }
}

/// Long-running operation (simplified; no real LRO infra yet).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// Operation resource name (e.g. "operations/abc123").
    pub name: String,
    /// Whether the operation is complete.
    pub done: bool,
    /// Operation metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    /// Result on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response: Option<serde_json::Value>,
    /// Error on failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<serde_json::Value>,
}

/// Comma-separated field mask for partial updates.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct FieldMask {
    pub paths: Vec<String>,
}

impl FieldMask {
    pub fn from_param(param: &str) -> Self {
        Self {
            paths: param.split(',').map(|s| s.trim().to_owned()).collect(),
        }
    }

    pub fn contains(&self, path: &str) -> bool {
        self.paths.iter().any(|p| p == path)
    }
}

/// ISO-8601 timestamp wrapper for consistent serialization.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Timestamp(pub String);

impl Timestamp {
    pub fn now_placeholder() -> Self {
        // Real implementation would use chrono or time crate
        Self(String::new())
    }
}
