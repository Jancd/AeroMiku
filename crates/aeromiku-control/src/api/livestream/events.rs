//! Event CRUD handlers (relay pull, RTP publisher).
//!
//! Events represent user-initiated operations on a channel (e.g. starting a
//! relay pull or an RTP publisher). They are stored in an in-memory map
//! shared via `Arc<EventStore>`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::{
    CreateEventRequest, Event, EventConfig, EventState, EventType,
};
use aeromiku_core::model::StreamId;

use crate::api::ApiHandler;

/// In-memory store for events, keyed by `(channel_id, event_id)`.
#[derive(Debug, Default)]
pub struct EventStore {
    inner: Mutex<EventStoreInner>,
}

#[derive(Debug, Default)]
struct EventStoreInner {
    next_id: u64,
    events: HashMap<String, Vec<Event>>,
}

impl EventStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert(&self, channel_id: &str, mut event: Event) -> Event {
        let mut inner = self.inner.lock().unwrap();
        inner.next_id += 1;
        let event_id = format!("evt-{}", inner.next_id);
        event.name = format!("channels/{}/events/{}", channel_id, event_id);
        inner
            .events
            .entry(channel_id.to_owned())
            .or_default()
            .push(event.clone());
        event
    }

    fn list(&self, channel_id: &str) -> Vec<Event> {
        let inner = self.inner.lock().unwrap();
        inner
            .events
            .get(channel_id)
            .cloned()
            .unwrap_or_default()
    }

    fn get(&self, channel_id: &str, event_id: &str) -> Option<Event> {
        let expected_name = format!("channels/{}/events/{}", channel_id, event_id);
        let inner = self.inner.lock().unwrap();
        inner
            .events
            .get(channel_id)
            .and_then(|evts| evts.iter().find(|e| e.name == expected_name).cloned())
    }

    fn delete(&self, channel_id: &str, event_id: &str) -> bool {
        let expected_name = format!("channels/{}/events/{}", channel_id, event_id);
        let mut inner = self.inner.lock().unwrap();
        if let Some(evts) = inner.events.get_mut(channel_id) {
            let before = evts.len();
            evts.retain(|e| e.name != expected_name);
            return evts.len() < before;
        }
        false
    }

    /// Remove all events for a channel. Called when a channel is deleted.
    pub fn remove_channel(&self, channel_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.events.remove(channel_id);
    }
}

pub struct EventsHandler<'a> {
    handler: &'a ApiHandler,
    store: &'a Arc<EventStore>,
}

impl<'a> EventsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler, store: &'a Arc<EventStore>) -> Self {
        Self { handler, store }
    }

    /// `GET /v1/channels/{channelId}/events`
    pub fn list(
        &self,
        channel_id: &str,
        req: &ListRequest,
    ) -> Result<ListResponse<Event>, ApiErrorResponse> {
        self.ensure_channel_exists(channel_id)?;
        let events = self.store.list(channel_id);

        Ok(ListResponse::paginate(events, req.page_size))
    }

    /// `GET /v1/channels/{channelId}/events/{eventId}`
    pub fn get(
        &self,
        channel_id: &str,
        event_id: &str,
    ) -> Result<Event, ApiErrorResponse> {
        self.ensure_channel_exists(channel_id)?;
        self.store
            .get(channel_id, event_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!(
                    "event '{}' not found in channel '{}'",
                    event_id, channel_id
                ))
            })
    }

    /// `POST /v1/channels/{channelId}/events`
    pub fn create(
        &self,
        channel_id: &str,
        req: &CreateEventRequest,
    ) -> Result<Event, ApiErrorResponse> {
        self.ensure_channel_exists(channel_id)?;

        // Reject mismatched event_type / config variant.
        match (&req.event_type, &req.config) {
            (EventType::RelayPull, EventConfig::RelayPull(_))
            | (EventType::RtpPublisher, EventConfig::RtpPublisher(_)) => {}
            _ => {
                return Err(ApiErrorResponse::invalid_argument(format!(
                    "event_type {:?} does not match config variant",
                    req.event_type
                )));
            }
        }

        let event = Event {
            name: String::new(), // Will be assigned by store.
            event_type: req.event_type,
            state: EventState::Pending,
            config: Some(req.config.clone()),
            create_time: None,
            update_time: None,
        };

        Ok(self.store.insert(channel_id, event))
    }

    /// `DELETE /v1/channels/{channelId}/events/{eventId}`
    pub fn delete(
        &self,
        channel_id: &str,
        event_id: &str,
    ) -> Result<(), ApiErrorResponse> {
        self.ensure_channel_exists(channel_id)?;
        if !self.store.delete(channel_id, event_id) {
            return Err(ApiErrorResponse::not_found(format!(
                "event '{}' not found in channel '{}'",
                event_id, channel_id
            )));
        }
        Ok(())
    }

    fn ensure_channel_exists(&self, channel_id: &str) -> Result<(), ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        if self.handler.groups().get(&stream_id).is_none() {
            return Err(ApiErrorResponse::not_found(format!(
                "channel '{}' not found",
                channel_id
            )));
        }
        Ok(())
    }
}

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
    use aeromiku_core::api_model::livestream::{EventConfig, EventType, RelayPullConfig};

    #[test]
    fn event_store_crud() {
        let store = EventStore::new();
        let channel = "live/test";

        // Empty initially.
        assert!(store.list(channel).is_empty());

        // Insert.
        let evt = Event {
            name: String::new(),
            event_type: EventType::RelayPull,
            state: EventState::Pending,
            config: Some(EventConfig::RelayPull(RelayPullConfig {
                url: "rtmp://src/live/key".into(),
                pull_retry_num: Some(3),
            })),
            create_time: None,
            update_time: None,
        };
        let created = store.insert(channel, evt);
        assert!(created.name.starts_with("channels/live/test/events/evt-"));

        // List returns 1.
        assert_eq!(store.list(channel).len(), 1);

        // Get by extracted event_id.
        let event_id = created.name.rsplit('/').next().unwrap();
        assert!(store.get(channel, event_id).is_some());

        // Delete.
        assert!(store.delete(channel, event_id));
        assert!(store.list(channel).is_empty());

        // Delete non-existent returns false.
        assert!(!store.delete(channel, "non-existent"));
    }
}
