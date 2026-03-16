//! VaiStream CRUD stubs.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::visionai::{CreateVaiStreamRequest, VaiStream};

use crate::api::ApiHandler;

pub struct StreamsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> StreamsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    pub fn list(&self, _req: &ListRequest) -> Result<ListResponse<VaiStream>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.streams.list not yet implemented"))
    }

    pub fn get(&self, _stream_id: &str) -> Result<VaiStream, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.streams.get not yet implemented"))
    }

    pub fn create(&self, _req: &CreateVaiStreamRequest) -> Result<VaiStream, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.streams.create not yet implemented"))
    }

    pub fn update(&self, _stream_id: &str, _body: &serde_json::Value) -> Result<VaiStream, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.streams.update not yet implemented"))
    }

    pub fn delete(&self, _stream_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.streams.delete not yet implemented"))
    }
}
