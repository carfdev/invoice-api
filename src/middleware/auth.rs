use axum::{
    extract::FromRequestParts,
    http::request::Parts,
};
use crate::{
    app::state::AppState,
    domain::company::Company,
    handlers::error::ApiError,
};

/// Represents the extracted data from the mTLS connection handshake.
/// Injected into the request by the TLS Acceptor before hitting the router.
#[derive(Clone, Debug)]
pub struct TlsClientInfo {
    pub common_name: String,
}

/// The Type-Safe Authenticated Identity
pub struct AuthenticatedCompany(pub Company);

impl FromRequestParts<AppState> for AuthenticatedCompany {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // 1. Extract the CN from the mTLS connection info
        let tls_info = parts
            .extensions
            .get::<TlsClientInfo>()
            .ok_or_else(|| ApiError::Unauthorized("Missing mTLS Client Certificate".to_string()))?;

        // 2. Query the database for the company using the CN
        let company_opt = state
            .company_repo
            .find_by_cn(&tls_info.common_name)
            .await
            .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

        let company = company_opt.ok_or_else(|| {
            ApiError::Unauthorized("Certificate CN not registered to any company".to_string())
        })?;

        // 3. Domain Logic Verification: Is the company suspended?
        // This maps to ApiError::Forbidden automatically via our From implementation
        company.check_active_status()?;

        // 4. Return the fully hydrated, authorized domain entity
        Ok(AuthenticatedCompany(company))
    }
}