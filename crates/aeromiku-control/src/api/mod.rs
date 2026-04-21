//! Resource-oriented API handler (v1).
//!
//! This module provides [`ApiHandler`], the top-level entry point for the new
//! REST API.  Individual resource handlers live in submodules.

pub mod error;
pub mod livestream;
pub mod visionai;

use std::fmt;
use std::sync::Arc;

use aeromiku_core::model::AeroInfo;
use aeromiku_core::ports::GroupRegistry;

use crate::routing::RouteRegistry;

use livestream::{ChannelMetadataStore, EventStore};

/// Top-level API handler, holding shared state and the route registry.
pub struct ApiHandler {
    registry: RouteRegistry,
    groups: Arc<dyn GroupRegistry>,
    aero_info: Arc<AeroInfo>,
    event_store: Arc<EventStore>,
    channel_meta_store: Arc<ChannelMetadataStore>,
}

impl fmt::Debug for ApiHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiHandler")
            .field("registry", &self.registry)
            .field("aero_info", &self.aero_info)
            .finish_non_exhaustive()
    }
}

impl ApiHandler {
    pub fn new(
        registry: RouteRegistry,
        groups: Arc<dyn GroupRegistry>,
        aero_info: Arc<AeroInfo>,
    ) -> Self {
        Self {
            registry,
            groups,
            aero_info,
            event_store: Arc::new(EventStore::new()),
            channel_meta_store: Arc::new(ChannelMetadataStore::new()),
        }
    }

    /// Access the underlying route registry.
    pub fn registry(&self) -> &RouteRegistry {
        &self.registry
    }

    /// Access the group registry (channels).
    pub fn groups(&self) -> &Arc<dyn GroupRegistry> {
        &self.groups
    }

    /// Access server metadata.
    pub fn aero_info(&self) -> &Arc<AeroInfo> {
        &self.aero_info
    }

    /// Get the livestream sub-handler.
    pub fn livestream(&self) -> livestream::LivestreamApi<'_> {
        livestream::LivestreamApi::new(self, &self.event_store, &self.channel_meta_store)
    }

    /// Get the Vision AI sub-handler.
    pub fn visionai(&self) -> visionai::VisionAiApi<'_> {
        visionai::VisionAiApi::new(self)
    }
}
