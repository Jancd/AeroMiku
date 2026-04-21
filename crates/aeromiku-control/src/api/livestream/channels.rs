//! Channel CRUD handlers.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::{Channel, CreateChannelRequest};
use aeromiku_core::model::StreamId;

use super::events::EventStore;
use crate::api::ApiHandler;

/// Per-channel metadata that lives outside the Group/StatGroup layer
/// (which only tracks runtime streaming state, not user-supplied fields).
#[derive(Debug, Clone, Default)]
struct ChannelMetadata {
    display_name: Option<String>,
}

/// Shared, in-memory store for channel metadata keyed by channel_id
/// (`"app_name/stream_name"`).
#[derive(Debug, Default)]
pub struct ChannelMetadataStore {
    inner: Mutex<HashMap<String, ChannelMetadata>>,
}

impl ChannelMetadataStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn get(&self, channel_id: &str) -> Option<ChannelMetadata> {
        self.inner.lock().unwrap().get(channel_id).cloned()
    }

    fn set(&self, channel_id: &str, meta: ChannelMetadata) {
        self.inner
            .lock()
            .unwrap()
            .insert(channel_id.to_owned(), meta);
    }

    fn remove(&self, channel_id: &str) {
        self.inner.lock().unwrap().remove(channel_id);
    }

    /// Overlay persisted metadata onto a `Channel` built from `StatGroup`.
    fn apply(&self, channel_id: &str, channel: &mut Channel) {
        if let Some(meta) = self.get(channel_id) {
            if meta.display_name.is_some() {
                channel.display_name = meta.display_name;
            }
        }
    }
}

pub struct ChannelsHandler<'a> {
    handler: &'a ApiHandler,
    meta_store: &'a Arc<ChannelMetadataStore>,
    event_store: &'a Arc<EventStore>,
}

impl<'a> ChannelsHandler<'a> {
    pub(crate) fn new(
        handler: &'a ApiHandler,
        meta_store: &'a Arc<ChannelMetadataStore>,
        event_store: &'a Arc<EventStore>,
    ) -> Self {
        Self {
            handler,
            meta_store,
            event_store,
        }
    }

    /// `GET /v1/channels`
    pub fn list(&self, req: &ListRequest) -> Result<ListResponse<Channel>, ApiErrorResponse> {
        let groups = self.handler.groups();
        let max_subs = 100;

        let mut channels = Vec::new();
        groups.for_each(&mut |g| {
            let stat = g.stats(max_subs);
            let channel_id = format!("{}/{}", stat.app_name, stat.stream_name);
            let mut ch = Channel::from(&stat);
            self.meta_store.apply(&channel_id, &mut ch);
            channels.push(ch);
        });

        Ok(ListResponse::paginate(channels, req.page_size))
    }

    /// `GET /v1/channels/{channelId}`
    ///
    /// `channel_id` is expected as `"{app_name}/{stream_name}"`.
    pub fn get(&self, channel_id: &str) -> Result<Channel, ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        let group = self
            .handler
            .groups()
            .get(&stream_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("channel '{}' not found", channel_id)))?;

        let stat = group.stats(100);
        let mut ch = Channel::from(&stat);
        self.meta_store.apply(channel_id, &mut ch);
        Ok(ch)
    }

    /// `POST /v1/channels`
    pub fn create(&self, req: &CreateChannelRequest) -> Result<Channel, ApiErrorResponse> {
        if req.app_name.is_empty() || req.stream_name.is_empty() {
            return Err(ApiErrorResponse::invalid_argument(
                "app_name and stream_name are required",
            ));
        }

        let stream_id = StreamId::new(&req.app_name, &req.stream_name);
        let (group, created) = self.handler.groups().get_or_create(&stream_id);

        if !created {
            return Err(ApiErrorResponse::already_exists(format!(
                "channel '{}/{}' already exists",
                req.app_name, req.stream_name
            )));
        }

        let channel_id = format!("{}/{}", req.app_name, req.stream_name);

        // Persist user-supplied metadata.
        if req.display_name.is_some() {
            self.meta_store.set(
                &channel_id,
                ChannelMetadata {
                    display_name: req.display_name.clone(),
                },
            );
        }

        let mut channel = Channel::from(&group.stats(0));
        self.meta_store.apply(&channel_id, &mut channel);
        Ok(channel)
    }

    /// `PATCH /v1/channels/{channelId}`
    ///
    /// Only `display_name` is updatable at this time.
    pub fn update(
        &self,
        channel_id: &str,
        body: &serde_json::Value,
    ) -> Result<Channel, ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        let group = self
            .handler
            .groups()
            .get(&stream_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("channel '{}' not found", channel_id)))?;

        // Read existing metadata, apply patch, and persist.
        let mut meta = self.meta_store.get(channel_id).unwrap_or_default();
        if let Some(display_name) = body.get("displayName").and_then(|v| v.as_str()) {
            meta.display_name = Some(display_name.to_owned());
        }
        self.meta_store.set(channel_id, meta);

        let mut channel = Channel::from(&group.stats(100));
        self.meta_store.apply(channel_id, &mut channel);
        Ok(channel)
    }

    /// `DELETE /v1/channels/{channelId}`
    pub fn delete(&self, channel_id: &str) -> Result<(), ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;

        // Verify existence first.
        if self.handler.groups().get(&stream_id).is_none() {
            return Err(ApiErrorResponse::not_found(format!(
                "channel '{}' not found",
                channel_id
            )));
        }

        let target_app = stream_id.app_name.clone();
        let target_stream = stream_id.stream_name.clone();
        self.handler.groups().remove_if(&mut |g| {
            let sid = g.stream_id();
            sid.app_name == target_app && sid.stream_name == target_stream
        });

        // Clean up associated state.
        self.meta_store.remove(channel_id);
        self.event_store.remove_channel(channel_id);

        Ok(())
    }
}

/// Parse a channel_id like `"live/stream1"` into a [`StreamId`].
fn parse_channel_id(channel_id: &str) -> Result<StreamId, ApiErrorResponse> {
    let parts: Vec<&str> = channel_id.splitn(2, '/').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(ApiErrorResponse::invalid_argument(format!(
            "channel_id must be in 'app_name/stream_name' format, got '{}'",
            channel_id
        )));
    }
    Ok(StreamId::new(parts[0], parts[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_channel_id_ok() {
        let sid = parse_channel_id("live/stream1").unwrap();
        assert_eq!(sid.app_name, "live");
        assert_eq!(sid.stream_name, "stream1");
    }

    #[test]
    fn parse_channel_id_missing_slash() {
        assert!(parse_channel_id("livestream1").is_err());
    }

    #[test]
    fn parse_channel_id_empty_parts() {
        assert!(parse_channel_id("/stream1").is_err());
        assert!(parse_channel_id("live/").is_err());
    }
}
