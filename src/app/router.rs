use axum::{
    routing::{get, post, put, patch},
    Router,
    http::StatusCode,
};
use std::time::Duration;
use tower_http::timeout::TimeoutLayer;

use crate::{
    app::{state::AppState, logger::request_trace_layer},
    handlers::{
        company_api::{get_current_company, provision_company, suspend_company, activate_company, list_all_companies},
        invoice_api::{create_invoice, get_invoice, list_invoices, get_invoice_documents, cancel_invoice},
        metrics_api::get_usage_metrics,
    },
};



pub fn create_public_api_router(state: AppState) -> Router {
    Router::new()
        .nest("/api/v1", Router::new()
            .route("/company/me", get(get_current_company))
            .route("/invoices", post(create_invoice).get(list_invoices))
            .route("/invoices/{id}", get(get_invoice))
            .route("/invoices/{id}/documents", get(get_invoice_documents))
            .route("/invoices/{id}/cancel", patch(cancel_invoice))
            .route("/metrics/usage", get(get_usage_metrics))
            .route_layer(axum::middleware::from_fn_with_state(state.clone(), crate::middleware::metrics::track_api_calls))
        )
        .with_state(state)
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
        .layer(request_trace_layer())
}

pub fn create_internal_admin_router(state: AppState) -> Router {
    Router::new()
        .nest("/admin/v1", Router::new()
            .route("/companies", post(provision_company).get(list_all_companies))
            .route("/companies/{id}/suspend", put(suspend_company))
            .route("/companies/{id}/activate", put(activate_company))
        )
        .with_state(state)
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
        .layer(request_trace_layer())
}