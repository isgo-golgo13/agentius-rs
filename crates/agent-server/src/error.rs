//! API failures as HTTP responses.

use agent_core::wire::ApiError;
use agent_runtime::RuntimeError;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use thiserror::Error;

/// Why a request failed.
#[derive(Debug, Error)]
pub enum ApiFailure {
    /// The request body broke a rule.
    #[error("{0}")]
    BadRequest(String),
    /// The model or one of its tools failed.
    #[error("{0}")]
    Upstream(#[from] RuntimeError),
}

impl IntoResponse for ApiFailure {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
        };
        if status.is_server_error() {
            tracing::error!(error = %self, "request failed");
        }
        let body = ApiError {
            error: self.to_string(),
        };
        (status, Json(body)).into_response()
    }
}
