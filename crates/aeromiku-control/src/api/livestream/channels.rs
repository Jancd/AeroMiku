//! Channel CRUD handlers.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::{Channel, CreateChannelRequest};

use crate::api::ApiHandler;

pub struct ChannelsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> ChannelsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    /// `GET /v1/channels`
    pub fn list(&self, _req: &ListRequest) -> Result<ListResponse<Channel>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("channels.list not yet implemented"))
    }

    /// `GET /v1/channels/{channelId}`
    pub fn get(&self, _channel_id: &str) -> Result<Channel, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("channels.get not yet implemented"))
    }

    /// `POST /v1/channels`
    pub fn create(&self, _req: &CreateChannelRequest) -> Result<Channel, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("channels.create not yet implemented"))
    }

    /// `PATCH /v1/channels/{channelId}`
    pub fn update(&self, _channel_id: &str, _body: &serde_json::Value) -> Result<Channel, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("channels.update not yet implemented"))
    }

    /// `DELETE /v1/channels/{channelId}`
    pub fn delete(&self, _channel_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("channels.delete not yet implemented"))
    }
}
