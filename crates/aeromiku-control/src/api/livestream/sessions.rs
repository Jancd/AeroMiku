//! Session list/get/delete (kick) handlers.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::SessionResource;

use crate::api::ApiHandler;

pub struct SessionsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> SessionsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    /// `GET /v1/channels/{channelId}/sessions`
    pub fn list(&self, _channel_id: &str, _req: &ListRequest) -> Result<ListResponse<SessionResource>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("sessions.list not yet implemented"))
    }

    /// `GET /v1/channels/{channelId}/sessions/{sessionId}`
    pub fn get(&self, _channel_id: &str, _session_id: &str) -> Result<SessionResource, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("sessions.get not yet implemented"))
    }

    /// `DELETE /v1/channels/{channelId}/sessions/{sessionId}` (kick)
    pub fn delete(&self, _channel_id: &str, _session_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("sessions.delete not yet implemented"))
    }
}
