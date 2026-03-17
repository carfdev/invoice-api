use axum::{
    extract::{Path, State, Query},
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    app::state::AppState,
    domain::invoice::Invoice,
    handlers::error::ApiError,
    middleware::auth::AuthenticatedCompany,
};

#[derive(Deserialize)]
pub struct CreateInvoiceRequest {
    pub items: Vec<LineItemDto>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineItemDto {
    pub description: String,
    pub quantity: u32,
    pub unit_price_cents: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceResponse {
    pub id: Uuid,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_cents: Option<i64>,
}

#[derive(Deserialize)]
pub struct PaginationQuery {
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default = "default_offset")]
    pub offset: u32,
}

fn default_limit() -> u32 { 50 }
fn default_offset() -> u32 { 0 }

#[derive(Serialize)]
pub struct PaginatedResponse<T> {
    pub data: Vec<T>,
    pub limit: u32,
    pub offset: u32,
}

/// POST /api/v1/invoices
pub async fn create_invoice(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany, 
    Json(payload): Json<CreateInvoiceRequest>,
) -> Result<(axum::http::StatusCode, Json<InvoiceResponse>), ApiError> {
    
    // 1. Instantiate the Aggregate Root
    let mut invoice = Invoice::new(company.id());
    
    // Simulate failure
    if payload.items.len() > 100 {
        return Err(ApiError::from(crate::domain::invoice::InvoiceError::GenerationFailed("Too many items to generate".to_string())));
    }
    
    // 2. Hydrate the Entity
    for item in payload.items {
        invoice.add_item(item.description, item.quantity, item.unit_price_cents)?;
    }

    // 3. Transition to Generating state
    invoice.mark_as_generating()?;

    // 4. Save to DB atomically
    state.invoice_repo.save(&invoice).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    // 5. Fire and Forget: Spawn background thread
    let doc_service = state.document_service.clone();
    let doc_gen_invoice = invoice.clone();
    tokio::spawn(async move {
        // THE SERVICE HANDLES ATOMIC INCREMENT UPON SUCCESSFUL COMPLETION
        doc_service.process_invoice(doc_gen_invoice).await;
    });

    // 6. Immediate response
    let response = InvoiceResponse {
        id: invoice.id(),
        status: "Generating".to_string(),
        total_cents: Some(invoice.total_amount_cents()),
    };

    Ok((axum::http::StatusCode::CREATED, Json(response)))
}

/// GET /api/v1/invoices/:id
pub async fn get_invoice(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    Path(invoice_id): Path<Uuid>,
) -> Result<Json<InvoiceResponse>, ApiError> {
    
    let invoice = state.invoice_repo.find_by_id(invoice_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
        .ok_or(ApiError::NotFound)?;

    // TENANT ISOLATION CHECK: Prevent IDOR (Insecure Direct Object Reference)
    // Even if they have a valid cert, they cannot fetch another company's invoice.
    if invoice.company_id() != company.id() {
        return Err(ApiError::Forbidden("You do not own this invoice".to_string()));
    }

    let response = InvoiceResponse {
        id: invoice.id(),
        status: format!("{:?}", invoice.status()),
        total_cents: Some(invoice.total_amount_cents()),
    };

    Ok(Json(response))
}

/// GET /api/v1/invoices
pub async fn list_invoices(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    Query(pagination): Query<PaginationQuery>,
) -> Result<Json<PaginatedResponse<InvoiceResponse>>, ApiError> {
    
    // SECURITY: Hard bound the maximum limit to prevent memory exhaustion
    // and database overload, even if the client requests 1,000,000.
    let safe_limit = std::cmp::min(pagination.limit, 100);

    let invoices = state
        .invoice_repo
        .list_by_company(company.id(), safe_limit, pagination.offset)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    // Map domain entities to DTOs
    let response_data: Vec<InvoiceResponse> = invoices
        .into_iter()
        .map(|inv| InvoiceResponse {
            id: inv.id(),
            status: format!("{:?}", inv.status()),
            total_cents: None,
        })
        .collect();

    let response = PaginatedResponse {
        data: response_data,
        limit: safe_limit,
        offset: pagination.offset,
    };

    Ok(Json(response))
}

#[derive(Serialize)]
pub struct DocumentResponse {
    pub id: Uuid,
    pub document_type: String,
    pub storage_url: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// GET /api/v1/invoices/:id/documents
pub async fn get_invoice_documents(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    Path(invoice_id): Path<Uuid>,
) -> Result<Json<Vec<DocumentResponse>>, ApiError> {
    
    let invoice = state.invoice_repo.find_by_id(invoice_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
        .ok_or(ApiError::NotFound)?;

    if invoice.company_id() != company.id() {
        return Err(ApiError::Forbidden("You do not own this invoice".to_string()));
    }

    let documents = state.document_repo.find_by_invoice_id(invoice_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    let response_data: Vec<DocumentResponse> = documents
        .into_iter()
        .map(|doc| DocumentResponse {
            id: doc.id(),
            document_type: format!("{:?}", doc.document_type()),
            storage_url: doc.storage_url().to_string(),
            created_at: doc.created_at(),
        })
        .collect();

    Ok(Json(response_data))
}

/// PATCH /api/v1/invoices/:id/cancel
pub async fn cancel_invoice(
    State(state): State<AppState>,
    AuthenticatedCompany(company): AuthenticatedCompany,
    Path(invoice_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, ApiError> {
    
    let invoice = state.invoice_repo.find_by_id(invoice_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
        .ok_or(ApiError::NotFound)?;

    if invoice.company_id() != company.id() {
        return Err(ApiError::Forbidden("You do not own this invoice".to_string()));
    }

    state.invoice_repo.cancel(invoice_id).await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;

    Ok(axum::http::StatusCode::OK)
}
