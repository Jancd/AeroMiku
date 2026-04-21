//! ServerInfo get handler.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::livestream::ServerInfo;

use crate::api::ApiHandler;

pub struct ServerInfoHandler<'a> {
    handler: &'a ApiHandler,
}

impl<'a> ServerInfoHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { handler }
    }

    /// `GET /v1/serverInfo`
    pub fn get(&self) -> Result<ServerInfo, ApiErrorResponse> {
        let info = self.handler.aero_info();
        Ok(ServerInfo::from(info.as_ref()))
    }
}
