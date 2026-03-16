//! Analysis CRUD stubs.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::visionai::{Analysis, CreateAnalysisRequest};

use crate::api::ApiHandler;

pub struct AnalysesHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> AnalysesHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    pub fn list(&self, _req: &ListRequest) -> Result<ListResponse<Analysis>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.analyses.list not yet implemented"))
    }

    pub fn get(&self, _analysis_id: &str) -> Result<Analysis, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.analyses.get not yet implemented"))
    }

    pub fn create(&self, _req: &CreateAnalysisRequest) -> Result<Analysis, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.analyses.create not yet implemented"))
    }

    pub fn update(&self, _analysis_id: &str, _body: &serde_json::Value) -> Result<Analysis, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.analyses.update not yet implemented"))
    }

    pub fn delete(&self, _analysis_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.analyses.delete not yet implemented"))
    }
}
