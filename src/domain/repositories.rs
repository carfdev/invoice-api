use crate::domain::{
    company::Company,
    document::Document,
    invoice::Invoice,
    metrics::UsageMetrics,
};
use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;
use bytes::Bytes;

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("Database connection failed or query execution error: {0}")]
    System(String),
    
    #[error("Entity not found.")]
    NotFound,
    
    #[error("Unique constraint violation.")]
    Conflict,
}

#[async_trait]
pub trait CompanyRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Company>, RepositoryError>;
    async fn find_by_cn(&self, common_name: &str) -> Result<Option<Company>, RepositoryError>;
    async fn save(&self, company: &Company) -> Result<(), RepositoryError>;
    async fn list_all(&self) -> Result<Vec<Company>, RepositoryError>;
}

#[async_trait]
pub trait InvoiceRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Invoice>, RepositoryError>;
    async fn list_by_company(
        &self, 
        company_id: Uuid, 
        limit: u32, 
        offset: u32
    ) -> Result<Vec<Invoice>, RepositoryError>;
    async fn cancel(&self, id: Uuid) -> Result<(), RepositoryError>;
    async fn save(&self, invoice: &Invoice) -> Result<(), RepositoryError>;
}

#[async_trait]
pub trait DocumentRepository: Send + Sync {
    async fn find_by_invoice_id(&self, invoice_id: Uuid) -> Result<Vec<Document>, RepositoryError>;
    async fn save(&self, document: &Document) -> Result<(), RepositoryError>;
}

#[async_trait]
pub trait MetricsRepository: Send + Sync {
    async fn get_metrics(
        &self, 
        company_id: Uuid, 
        billing_period: &str
    ) -> Result<Option<UsageMetrics>, RepositoryError>;

    async fn increment_api_calls(
        &self, 
        company_id: Uuid, 
        billing_period: &str
    ) -> Result<(), RepositoryError>;

    async fn increment_invoices(
        &self, 
        company_id: Uuid, 
        billing_period: &str
    ) -> Result<(), RepositoryError>;

    async fn save(&self, metrics: &UsageMetrics) -> Result<(), RepositoryError>;

    async fn get_metrics_for_all_companies(
        &self,
        billing_period: &str,
    ) -> Result<Vec<UsageMetrics>, RepositoryError>;
}

#[async_trait]
pub trait StorageClient: Send + Sync {
    /// Uploads a file and returns the secure, permanent URL.
    async fn upload_document(&self, key: &str, content: Bytes, content_type: &str) -> Result<String, String>;
}