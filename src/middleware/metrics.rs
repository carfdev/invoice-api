use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use chrono::{Datelike, Utc};

use crate::{
    app::state::AppState,
    domain::metrics::UsageMetrics,
    middleware::auth::AuthenticatedCompany,
};

pub async fn track_api_calls(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    req: Request,
    next: Next,
) -> Result<Response, crate::handlers::error::ApiError> {
    
    let response = next.run(req).await;

    let now = Utc::now();
    let period = format!("{:04}-{:02}", now.year(), now.month());

    let mut metrics = state.metrics_repo.get_metrics(company.id(), &period).await
        .unwrap_or(None)
        .unwrap_or_else(|| UsageMetrics::new(company.id(), period.clone()));

    metrics.record_api_call();

    let repo = state.metrics_repo.clone();
    let company_id = company.id();
    let period_clone = period.clone();
    tokio::spawn(async move {
        let _ = repo.increment_api_calls(company_id, &period_clone).await;
        let _ = repo.save(&metrics).await;
    });

    Ok(response)
}
