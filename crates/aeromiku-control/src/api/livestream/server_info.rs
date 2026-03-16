//! ServerInfo get handler.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::livestream::ServerInfo;

use crate::api::ApiHandler;

pub struct ServerInfoHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> ServerInfoHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    /// `GET /v1/serverInfo`
    pub fn get(&self) -> Result<ServerInfo, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("serverInfo.get not yet implemented"))
    }
}
