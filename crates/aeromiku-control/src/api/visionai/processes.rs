//! Process CRUD stubs.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::visionai::{CreateProcessRequest, Process};

use crate::api::ApiHandler;

pub struct ProcessesHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> ProcessesHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    pub fn list(&self, _req: &ListRequest) -> Result<ListResponse<Process>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.processes.list not yet implemented"))
    }

    pub fn get(&self, _process_id: &str) -> Result<Process, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.processes.get not yet implemented"))
    }

    pub fn create(&self, _req: &CreateProcessRequest) -> Result<Process, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.processes.create not yet implemented"))
    }

    pub fn delete(&self, _process_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.processes.delete not yet implemented"))
    }
}
