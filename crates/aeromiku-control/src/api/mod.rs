//! Resource-oriented API handler (v1).
//!
//! This module provides [`ApiHandler`], the top-level entry point for the new
//! REST API.  Individual resource handlers live in submodules.

pub mod error;
pub mod livestream;
pub mod visionai;

use crate::routing::RouteRegistry;

/// Top-level API handler, holding shared state and the route registry.
#[derive(Debug)]
pub struct ApiHandler {
    registry: RouteRegistry,
    // TODO: Add Arc<GroupRegistry>, Arc<AeroInfo>, etc. when available.
}

impl ApiHandler {
    pub fn new(registry: RouteRegistry) -> Self {
        Self { registry }
    }

    /// Access the underlying route registry.
    pub fn registry(&self) -> &RouteRegistry {
        &self.registry
    }

    /// Get the livestream sub-handler.
    pub fn livestream(&self) -> livestream::LivestreamApi<'_> {
        livestream::LivestreamApi::new(self)
    }

    /// Get the Vision AI sub-handler.
    pub fn visionai(&self) -> visionai::VisionAiApi<'_> {
        visionai::VisionAiApi::new(self)
    }
}
