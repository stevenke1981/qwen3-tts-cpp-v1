use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("authentication failed")]
    Unauthorized,
    #[error("payload exceeds configured limit")]
    PayloadTooLarge,
    #[error("TTS queue is full or timed out")]
    QueueTimeout,
    #[error("TTS generation timed out")]
    BackendTimeout,
    #[error("TTS backend is not ready: {0}")]
    BackendUnavailable(String),
    #[error("TTS backend failed: {0}")]
    BackendFailed(String),
    #[error("multipart error: {0}")]
    Multipart(String),
    #[error("I/O error: {0}")]
    Io(String),
    #[error("configuration error: {0}")]
    Config(String),
    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    message: String,
    #[serde(rename = "type")]
    kind: &'static str,
    param: Option<String>,
    code: &'static str,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, kind, code) = match &self {
            Self::BadRequest(_) | Self::Multipart(_) => (
                StatusCode::BAD_REQUEST,
                "invalid_request_error",
                "invalid_request",
            ),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "authentication_error",
                "invalid_api_key",
            ),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "invalid_request_error",
                "payload_too_large",
            ),
            Self::QueueTimeout => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limit_error",
                "queue_timeout",
            ),
            Self::BackendTimeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "backend_error",
                "backend_timeout",
            ),
            Self::BackendUnavailable(_) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "backend_error",
                "backend_unavailable",
            ),
            Self::BackendFailed(_) => (StatusCode::BAD_GATEWAY, "backend_error", "backend_failed"),
            Self::Config(_) | Self::Io(_) | Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                "internal_error",
            ),
        };

        let public_message = match &self {
            Self::BackendUnavailable(_) => "TTS backend is unavailable".to_owned(),
            Self::BackendFailed(_) => "TTS backend failed".to_owned(),
            Self::Config(_) | Self::Io(_) | Self::Internal(_) => "internal server error".to_owned(),
            _ => self.to_string(),
        };
        if matches!(
            self,
            Self::BackendUnavailable(_)
                | Self::BackendFailed(_)
                | Self::Config(_)
                | Self::Io(_)
                | Self::Internal(_)
        ) {
            tracing::warn!(error = %self, "request failed");
        }
        let body = ErrorEnvelope {
            error: ErrorBody {
                message: public_message,
                kind,
                param: None,
                code,
            },
        };

        (status, Json(body)).into_response()
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}
