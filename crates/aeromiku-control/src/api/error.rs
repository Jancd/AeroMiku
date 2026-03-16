//! Conversion from [`CoreError`] to [`ApiErrorResponse`].

use aeromiku_core::api_error::{ApiErrorResponse, ApiStatus};
use aeromiku_core::error::CoreError;

/// Convert a [`CoreError`] into an [`ApiErrorResponse`].
pub fn core_error_to_api(err: CoreError) -> ApiErrorResponse {
    match &err {
        CoreError::ShortBuffer { .. } => {
            ApiErrorResponse::new(500, ApiStatus::Internal, err.to_string())
        }
        CoreError::FileNotExist(_) => {
            ApiErrorResponse::new(404, ApiStatus::NotFound, err.to_string())
        }
        CoreError::InvalidUrl(_) => {
            ApiErrorResponse::new(400, ApiStatus::InvalidArgument, err.to_string())
        }
        CoreError::DupInStream => {
            ApiErrorResponse::new(409, ApiStatus::AlreadyExists, err.to_string())
        }
        CoreError::DisposedInStream => {
            ApiErrorResponse::new(400, ApiStatus::FailedPrecondition, err.to_string())
        }
        CoreError::SimpleAuthParamNotFound | CoreError::SimpleAuthFailed => {
            ApiErrorResponse::new(403, ApiStatus::PermissionDenied, err.to_string())
        }
        CoreError::Io(_) => {
            ApiErrorResponse::new(500, ApiStatus::Internal, err.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_error_maps_correctly() {
        let err = CoreError::FileNotExist("test.flv".into());
        let resp = core_error_to_api(err);
        assert_eq!(resp.error.code, 404);
        assert_eq!(resp.error.status, ApiStatus::NotFound);
    }

    #[test]
    fn dup_in_stream_maps_to_conflict() {
        let resp = core_error_to_api(CoreError::DupInStream);
        assert_eq!(resp.error.code, 409);
        assert_eq!(resp.error.status, ApiStatus::AlreadyExists);
    }
}
