use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DocumentError {
    #[error("Document storage URL cannot be empty.")]
    EmptyStorageUrl,

    #[error("Document hash cannot be empty.")]
    EmptyHash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentType {
    Pdf,
    Xml,
}

/// Represents a generated physical artifact tied to an Invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    id: Uuid,
    invoice_id: Uuid,
    document_type: DocumentType,
    storage_url: String,
    /// The SHA-256 hash of the generated file for integrity verification.
    file_hash: String, 
    created_at: DateTime<Utc>,
}

impl Document {
    /// Creates a new Document record after the file has been successfully generated and stored.
    pub fn new(
        invoice_id: Uuid,
        document_type: DocumentType,
        storage_url: impl Into<String>,
        file_hash: impl Into<String>,
    ) -> Result<Self, DocumentError> {
        let url = storage_url.into();
        let hash = file_hash.into();

        if url.trim().is_empty() {
            return Err(DocumentError::EmptyStorageUrl);
        }
        if hash.trim().is_empty() {
            return Err(DocumentError::EmptyHash);
        }

        Ok(Self {
            id: Uuid::new_v4(),
            invoice_id,
            document_type,
            storage_url: url,
            file_hash: hash,
            created_at: Utc::now(),
        })
    }

    /// Restores a Document from persistence.
    pub fn restore(
        id: Uuid,
        invoice_id: Uuid,
        document_type: DocumentType,
        storage_url: String,
        file_hash: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            invoice_id,
            document_type,
            storage_url,
            file_hash,
            created_at,
        }
    }

    // --- Getters ---
    pub fn id(&self) -> Uuid { self.id }
    pub fn invoice_id(&self) -> Uuid { self.invoice_id }
    pub fn document_type(&self) -> &DocumentType { &self.document_type }
    pub fn storage_url(&self) -> &str { &self.storage_url }
    pub fn file_hash(&self) -> &str { &self.file_hash }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}