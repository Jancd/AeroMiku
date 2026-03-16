//! Event CRUD handlers (relay pull, RTP publisher).

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::{CreateEventRequest, Event};

use crate::api::ApiHandler;

pub struct EventsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> EventsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    /// `GET /v1/channels/{channelId}/events`
    pub fn list(&self, _channel_id: &str, _req: &ListRequest) -> Result<ListResponse<Event>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("events.list not yet implemented"))
    }

    /// `GET /v1/channels/{channelId}/events/{eventId}`
    pub fn get(&self, _channel_id: &str, _event_id: &str) -> Result<Event, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("events.get not yet implemented"))
    }

    /// `POST /v1/channels/{channelId}/events`
    pub fn create(&self, _channel_id: &str, _req: &CreateEventRequest) -> Result<Event, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("events.create not yet implemented"))
    }

    /// `DELETE /v1/channels/{channelId}/events/{eventId}`
    pub fn delete(&self, _channel_id: &str, _event_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("events.delete not yet implemented"))
    }
}
