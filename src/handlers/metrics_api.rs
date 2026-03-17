use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{Datelike, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    app::state::AppState,
    handlers::error::ApiError,
    middleware::auth::AuthenticatedCompany,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsQuery {
    /// Format: "YYYY-MM". If omitted, defaults to the current month.
    pub billing_period: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageMetricsResponse {
    pub billing_period: String,
    pub total_api_calls: u64,
    pub total_invoices_generated: u64,
}

/// GET /api/v1/metrics/usage
pub async fn get_usage_metrics(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    Query(query): Query<MetricsQuery>,
) -> Result<Json<UsageMetricsResponse>, ApiError> {
    
    // 1. Determine the billing period
    let period = query.billing_period.unwrap_or_else(|| {
        let now = Utc::now();
        format!("{:04}-{:02}", now.year(), now.month())
    });

    // Basic validation to prevent database query errors on malformed input
    if period.len() != 7 || !period.contains('-') {
        return Err(ApiError::DomainViolation(
            "Invalid billing_period format. Expected YYYY-MM".to_string(),
        ));
    }

    // 2. Fetch from database
    let metrics_opt = state
        .metrics_repo
        .get_metrics(company.id(), &period)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    // 3. Map to Response. 
    // If no metrics exist for this month yet, return 0 instead of a 404 NotFound.
    // This is much friendlier for client dashboards.
    let response = match metrics_opt {
        Some(metrics) => UsageMetricsResponse {
            billing_period: metrics.billing_period().to_string(),
            total_api_calls: metrics.total_api_calls(),
            total_invoices_generated: metrics.total_invoices_generated(),
        },
        None => UsageMetricsResponse {
            billing_period: period,
            total_api_calls: 0,
            total_invoices_generated: 0,
        },
    };

    Ok(Json(response))
}