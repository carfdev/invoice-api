use axum::{
    extract::{State, Path, Query},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Datelike, Utc};
use std::collections::HashMap;

use crate::{
    app::state::AppState,
    domain::company::Company,
    handlers::error::ApiError,
    middleware::{auth::AuthenticatedCompany, admin_auth::AdminAuth},
};

// --- DTOs ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyProfileResponse {
    pub id: Uuid,
    pub common_name: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCompanyRequest {
    /// The exact CN that will be embedded in the company's mTLS certificate
    pub common_name: String, 
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyWithMetricsResponse {
    pub id: Uuid,
    pub common_name: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub billing_period: String,
    pub total_api_calls: u64,
    pub total_invoices_generated: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListCompaniesQuery {
    /// Format: "YYYY-MM". If omitted, defaults to the current month.
    pub billing_period: Option<String>,
}

// --- Tenant-Facing Handlers (mTLS Secured) ---

/// GET /api/v1/company/me
/// Returns the profile of the currently authenticated company.
pub async fn get_current_company(
    // SECURITY: The extractor guarantees the company is active and verified via mTLS
    AuthenticatedCompany(company): AuthenticatedCompany,
) -> Result<Json<CompanyProfileResponse>, ApiError> {
    
    // Notice how there are ZERO database calls in this handler.
    // The `AuthenticatedCompany` extractor already fetched the company during the 
    // mTLS authorization phase. We simply map the domain entity to the DTO.
    
    let response = CompanyProfileResponse {
        id: company.id(),
        common_name: company.common_name().to_string(),
        is_active: company.is_active(),
        created_at: company.created_at(),
    };

    Ok(Json(response))
}

// --- Internal Admin Handlers (Strictly isolated routing) ---

/// POST /admin/v1/companies
/// Provisions a new company in the system. 
/// IMPORTANT: This should NEVER be exposed to the public internet. It should be bound 
/// to an internal admin router/port accessible only via VPN or internal microservices.
pub async fn provision_company(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Json(payload): Json<CreateCompanyRequest>,
) -> Result<(StatusCode, Json<CompanyProfileResponse>), ApiError> {
    
    // 1. Enforce domain rules (e.g., CN cannot be empty)
    let company = Company::new(payload.common_name)?;

    // 2. Save to database. If the CN already exists, our map_sqlx_error will 
    // automatically catch the unique constraint violation and return a Conflict error.
    state.company_repo.save(&company).await
        .map_err(|e| match e {
            crate::domain::repositories::RepositoryError::Conflict => {
                ApiError::DomainViolation("A company with this Common Name already exists".to_string())
            }
            _ => ApiError::InternalServerError(e.to_string()),
        })?;

    // 3. Return the provisioned profile
    let response = CompanyProfileResponse {
        id: company.id(),
        common_name: company.common_name().to_string(),
        is_active: company.is_active(),
        created_at: company.created_at(),
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// PUT /admin/v1/companies/:id/suspend
pub async fn suspend_company(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(company_id): Path<Uuid>,
) -> Result<Json<CompanyProfileResponse>, ApiError> {
    let mut company = state.company_repo.find_by_id(company_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
        .ok_or(ApiError::NotFound)?;

    company.suspend();

    state.company_repo.save(&company).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    let response = CompanyProfileResponse {
        id: company.id(),
        common_name: company.common_name().to_string(),
        is_active: company.is_active(),
        created_at: company.created_at(),
    };

    Ok(Json(response))
}

/// PUT /admin/v1/companies/:id/activate
pub async fn activate_company(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(company_id): Path<Uuid>,
) -> Result<Json<CompanyProfileResponse>, ApiError> {
    let mut company = state.company_repo.find_by_id(company_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
        .ok_or(ApiError::NotFound)?;

    company.activate();

    state.company_repo.save(&company).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    let response = CompanyProfileResponse {
        id: company.id(),
        common_name: company.common_name().to_string(),
        is_active: company.is_active(),
        created_at: company.created_at(),
    };

    Ok(Json(response))
}

/// GET /admin/v1/companies
/// Lists all companies in the system with their usage metrics for the specified
/// billing period (defaults to the current month).
pub async fn list_all_companies(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Query(query): Query<ListCompaniesQuery>,
) -> Result<Json<Vec<CompanyWithMetricsResponse>>, ApiError> {
    // 1. Determine the billing period
    let period = query.billing_period.unwrap_or_else(|| {
        let now = Utc::now();
        format!("{:04}-{:02}", now.year(), now.month())
    });

    if period.len() != 7 || !period.contains('-') {
        return Err(ApiError::DomainViolation(
            "Invalid billing_period format. Expected YYYY-MM".to_string(),
        ));
    }

    // 2. Fetch all companies
    let companies = state.company_repo.list_all().await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    // 3. Fetch all metrics for the period and index by company_id for O(1) lookup
    let metrics_list = state.metrics_repo
        .get_metrics_for_all_companies(&period)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    let metrics_map: HashMap<Uuid, _> = metrics_list
        .into_iter()
        .map(|m| (m.company_id(), m))
        .collect();

    // 4. Combine companies with their metrics
    let response: Vec<CompanyWithMetricsResponse> = companies
        .into_iter()
        .map(|company| {
            let metrics = metrics_map.get(&company.id());
            CompanyWithMetricsResponse {
                id: company.id(),
                common_name: company.common_name().to_string(),
                is_active: company.is_active(),
                created_at: company.created_at(),
                billing_period: period.clone(),
                total_api_calls: metrics.map_or(0, |m| m.total_api_calls()),
                total_invoices_generated: metrics.map_or(0, |m| m.total_invoices_generated()),
            }
        })
        .collect();

    Ok(Json(response))
}