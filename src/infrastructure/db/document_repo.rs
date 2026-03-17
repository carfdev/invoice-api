use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    document::{Document, DocumentType},
    repositories::{DocumentRepository, RepositoryError},
};
use super::error::map_sqlx_error;

pub struct PostgresDocumentRepository {
    pool: PgPool,
}

impl PostgresDocumentRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

// Map the enum for the database
fn type_to_db(doc_type: &DocumentType) -> &'static str {
    match doc_type {
        DocumentType::Pdf => "Pdf",
        DocumentType::Xml => "Xml",
    }
}

fn db_to_type(val: &str) -> DocumentType {
    if val == "Xml" { DocumentType::Xml } else { DocumentType::Pdf }
}

#[async_trait]
impl DocumentRepository for PostgresDocumentRepository {
    async fn find_by_invoice_id(&self, invoice_id: Uuid) -> Result<Vec<Document>, RepositoryError> {
        let records = sqlx::query!(
            r#"
            SELECT id, invoice_id, document_type, storage_url, file_hash, created_at
            FROM documents
            WHERE invoice_id = $1
            ORDER BY created_at ASC
            "#,
            invoice_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        let documents = records.into_iter().map(|r| {
            Document::restore(
                r.id,
                r.invoice_id,
                db_to_type(&r.document_type),
                r.storage_url,
                r.file_hash,
                r.created_at,
            )
        }).collect();

        Ok(documents)
    }

    async fn save(&self, document: &Document) -> Result<(), RepositoryError> {
        sqlx::query!(
            r#"
            INSERT INTO documents (id, invoice_id, document_type, storage_url, file_hash, created_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (id) DO NOTHING
            "#,
            document.id(),
            document.invoice_id(),
            type_to_db(document.document_type()),
            document.storage_url(),
            document.file_hash(),
            document.created_at() // Note: Requires adding getter to Document
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(())
    }
}