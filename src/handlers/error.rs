use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use crate::domain::{company::CompanyError, invoice::InvoiceError};

pub enum ApiError {
    Unauthorized(String),
    Forbidden(String),
    DomainViolation(String),
    NotFound,
    InternalServerError(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            ApiError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg),
            ApiError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg),
            ApiError::DomainViolation(msg) => (StatusCode::BAD_REQUEST, msg),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "Resource not found".to_string()),
            ApiError::InternalServerError(msg) => {
                // In production, log the actual `msg` to tracing/stdout, 
                // but only return a generic message to the client.
                tracing::error!("Internal Server Error: {}", msg);
                (StatusCode::INTERNAL_SERVER_ERROR, "An internal error occurred".to_string())
            }
        };

        let body = Json(json!({
            "error": {
                "message": error_message,
                "status": status.as_u16()
            }
        }));

        (status, body).into_response()
    }
}

// Map domain errors automatically to HTTP errors
impl From<CompanyError> for ApiError {
    fn from(err: CompanyError) -> Self {
        match err {
            CompanyError::AccountSuspended(_) => ApiError::Forbidden(err.to_string()),
            _ => ApiError::DomainViolation(err.to_string()),
        }
    }
}

impl From<InvoiceError> for ApiError {
    fn from(err: InvoiceError) -> Self {
        match err {
            InvoiceError::GenerationFailed(msg) => ApiError::InternalServerError(msg),
            _ => ApiError::DomainViolation(err.to_string()),
        }
    }
}