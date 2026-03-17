use std::sync::Arc;
use crate::domain::repositories::{
    CompanyRepository, DocumentRepository, InvoiceRepository, MetricsRepository,
};
use crate::services::document_gen::DocumentGenerationService;

#[derive(Clone)]
pub struct AppState {
    pub company_repo: Arc<dyn CompanyRepository>,
    pub invoice_repo: Arc<dyn InvoiceRepository>,
    pub document_repo: Arc<dyn DocumentRepository>,
    pub document_service: Arc<DocumentGenerationService>,
    pub metrics_repo: Arc<dyn MetricsRepository>,
    pub admin_api_key: String
}