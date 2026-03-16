//! Input list/get handlers.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::Input;

use crate::api::ApiHandler;

pub struct InputsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> InputsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    /// `GET /v1/channels/{channelId}/inputs`
    pub fn list(&self, _channel_id: &str, _req: &ListRequest) -> Result<ListResponse<Input>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("inputs.list not yet implemented"))
    }

    /// `GET /v1/channels/{channelId}/inputs/{inputId}`
    pub fn get(&self, _channel_id: &str, _input_id: &str) -> Result<Input, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("inputs.get not yet implemented"))
    }
}
