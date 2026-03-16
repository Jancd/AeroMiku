//! VaiEvent CRUD stubs.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::visionai::{CreateVaiEventRequest, VaiEvent};

use crate::api::ApiHandler;

pub struct VaiEventsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> VaiEventsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    pub fn list(&self, _stream_id: &str, _req: &ListRequest) -> Result<ListResponse<VaiEvent>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.events.list not yet implemented"))
    }

    pub fn get(&self, _stream_id: &str, _event_id: &str) -> Result<VaiEvent, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.events.get not yet implemented"))
    }

    pub fn create(&self, _stream_id: &str, _req: &CreateVaiEventRequest) -> Result<VaiEvent, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.events.create not yet implemented"))
    }

    pub fn delete(&self, _stream_id: &str, _event_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.events.delete not yet implemented"))
    }
}
