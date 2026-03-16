//! Operator CRUD stubs.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::visionai::{CreateOperatorRequest, Operator};

use crate::api::ApiHandler;

pub struct OperatorsHandler<'a> {
    _handler: &'a ApiHandler,
}

impl<'a> OperatorsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { _handler: handler }
    }

    pub fn list(&self, _req: &ListRequest) -> Result<ListResponse<Operator>, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.operators.list not yet implemented"))
    }

    pub fn get(&self, _operator_id: &str) -> Result<Operator, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.operators.get not yet implemented"))
    }

    pub fn create(&self, _req: &CreateOperatorRequest) -> Result<Operator, ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.operators.create not yet implemented"))
    }

    pub fn delete(&self, _operator_id: &str) -> Result<(), ApiErrorResponse> {
        Err(ApiErrorResponse::unimplemented("visionai.operators.delete not yet implemented"))
    }
}
