//! Vision AI API resource types (stub-only, modelled after Google Vertex AI Vision).

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// VaiStream
// ---------------------------------------------------------------------------

/// A video stream source.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaiStream {
    /// Resource name, e.g. "visionai/streams/{streamId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub state: VaiStreamState,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub labels: std::collections::HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VaiStreamState {
    Active,
    Stopped,
    Provisioning,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVaiStreamRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// VaiEvent
// ---------------------------------------------------------------------------

/// A time-bounded event within a stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaiEvent {
    /// Resource name, e.g. "visionai/streams/{streamId}/events/{eventId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub labels: std::collections::HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVaiEventRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Series
// ---------------------------------------------------------------------------

/// A named data channel within a stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    /// Resource name, e.g. "visionai/streams/{streamId}/series/{seriesId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
}

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

/// A pipeline definition connecting operators together.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// Resource name, e.g. "visionai/analyses/{analysisId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub state: AnalysisState,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub labels: std::collections::HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AnalysisState {
    Active,
    Creating,
    Deleting,
    Failed,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAnalysisRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Operator
// ---------------------------------------------------------------------------

/// A processing unit that performs analysis on video.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operator {
    /// Resource name, e.g. "visionai/operators/{operatorId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub labels: std::collections::HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOperatorRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Process
// ---------------------------------------------------------------------------

/// A running instance of an analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    /// Resource name, e.g. "visionai/processes/{processId}".
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The analysis this process is running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis: Option<String>,
    pub state: ProcessState,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub labels: std::collections::HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProcessState {
    Running,
    Pending,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProcessRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    /// Reference to the analysis to run.
    #[serde(default)]
    pub analysis: Option<String>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, String>,
}
