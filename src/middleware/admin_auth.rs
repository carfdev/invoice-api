use axum::{
    extract::FromRequestParts,
    http::request::Parts,
};
use crate::{
    app::state::AppState,
    handlers::error::ApiError,
};

/// Extractor that guarantees the request comes from an authorized internal administrator.
pub struct AdminAuth;

// CHANGE: Now we explicitly specify that our state is AppState
impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        
        let auth_header = parts
            .headers
            .get("x-admin-api-key")
            .and_then(|val| val.to_str().ok());

        // Compare against the key we loaded into memory at startup
        match auth_header {
            Some(key) if key == state.admin_api_key => Ok(AdminAuth),
            _ => Err(ApiError::Unauthorized("Invalid or missing Admin API Key".to_string())),
        }
    }
}