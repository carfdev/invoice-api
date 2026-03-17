use std::sync::Arc;
use tokio::task::JoinHandle;
use bytes::Bytes;
use sha2::{Sha256, Digest};
use chrono::Datelike;

use crate::domain::{
    document::{Document, DocumentType},
    invoice::Invoice,
    repositories::{DocumentRepository, InvoiceRepository, MetricsRepository, StorageClient},
};

/// Holds the results of our CPU-bound generation task
struct GeneratedArtifacts {
    pdf_bytes: Bytes,
    pdf_hash: String,
    xml_bytes: Bytes,
    xml_hash: String,
}

pub struct DocumentGenerationService {
    invoice_repo: Arc<dyn InvoiceRepository>,
    document_repo: Arc<dyn DocumentRepository>,
    metrics_repo: Arc<dyn MetricsRepository>,
    storage_client: Arc<dyn StorageClient>,
}

impl DocumentGenerationService {
    pub fn new(
        invoice_repo: Arc<dyn InvoiceRepository>,
        document_repo: Arc<dyn DocumentRepository>,
        metrics_repo: Arc<dyn MetricsRepository>,
        storage_client: Arc<dyn StorageClient>,
    ) -> Self {
        Self {
            invoice_repo,
            document_repo,
            metrics_repo,
            storage_client,
        }
    }

    /// The main entry point called by the HTTP handler.
    /// This function is entirely asynchronous and non-blocking.
    pub async fn process_invoice(&self, mut invoice: Invoice) {
        let invoice_id = invoice.id();
        let company_id = invoice.company_id();

        tracing::info!(%invoice_id, %company_id, "Starting background document generation");

        // 1. Clone the data needed for the CPU-bound thread.
        // The Invoice domain struct is cheap to clone (a few strings and integers).
        let invoice_clone = invoice.clone();

        // 2. Escape the Tokio runtime for heavy computations
        let cpu_task: JoinHandle<Result<GeneratedArtifacts, String>> = tokio::task::spawn_blocking(move || {
            Self::heavy_compute_generation(invoice_clone)
        });

        // 3. Await the result of the blocking thread
        let artifacts = match cpu_task.await {
            Ok(Ok(data)) => data,
            Ok(Err(generation_err)) => {
                self.fail_invoice(&mut invoice, generation_err).await;
                return;
            }
            Err(panic_err) => {
                // Catches if the background thread panicked (e.g., memory exhaustion in the PDF library)
                tracing::error!(%invoice_id, "Background thread panicked during generation: {:?}", panic_err);
                self.fail_invoice(&mut invoice, "Internal generation engine failure".to_string()).await;
                return;
            }
        };

        // 4. We are back in the async world! Now we perform I/O to upload the files.
        let pdf_path = format!("invoices/{}/invoice.pdf", invoice_id);
        let pdf_upload = self.storage_client.upload_document(
            &pdf_path,
            artifacts.pdf_bytes,
            "application/pdf",
        );

        let xml_path = format!("invoices/{}/invoice.xml", invoice_id);
        let xml_upload = self.storage_client.upload_document(
            &xml_path,
            artifacts.xml_bytes,
            "application/xml",
        );

        // Upload concurrently to save latency
        let (pdf_res, xml_res) = tokio::join!(pdf_upload, xml_upload);

        let (pdf_url, xml_url) = match (pdf_res, xml_res) {
            (Ok(p), Ok(x)) => (p, x),
            (Err(e), _) | (_, Err(e)) => {
                self.fail_invoice(&mut invoice, format!("Storage upload failed: {}", e)).await;
                return;
            }
        };

        // 5. Save the Document metadata to the database
        let pdf_doc = Document::new(invoice_id, DocumentType::Pdf, pdf_url, artifacts.pdf_hash).unwrap();
        let xml_doc = Document::new(invoice_id, DocumentType::Xml, xml_url, artifacts.xml_hash).unwrap();

        if let Err(e) = self.document_repo.save(&pdf_doc).await {
             tracing::error!(%invoice_id, "Failed to save PDF document metadata: {}", e);
             // In a robust system, you would implement a retry or saga pattern here
        }
        let _ = self.document_repo.save(&xml_doc).await;

        // 6. Mark Invoice as Completed
        invoice.mark_as_completed();
        if let Err(e) = self.invoice_repo.save(&invoice).await {
            tracing::error!(%invoice_id, "Failed to mark invoice as completed: {}", e);
        }

        // 7. Update usage metrics asynchronously
        let now = chrono::Utc::now();
        let period = format!("{:04}-{:02}", now.year(), now.month());
        if let Err(e) = self.metrics_repo.increment_invoices(company_id, &period).await {
            tracing::warn!(%company_id, "Failed to increment usage metrics: {}", e);
        }

        tracing::info!(%invoice_id, "Successfully generated and stored all invoice documents");
    }

    /// This function executes on a dedicated OS thread pool.
    /// IT MUST NEVER CALL `.await` OR PERFORM NETWORK I/O.
    fn heavy_compute_generation(invoice: Invoice) -> Result<GeneratedArtifacts, String> {
        // Mocking the PDF Rendering Engine...
        // In reality, this might use crates like `printpdf` or bindings to `wkhtmltopdf`
        let pdf_content = format!("PDF for Invoice {}\nTotal: {}", invoice.id(), invoice.total_amount_cents());
        
        // Mocking Digital Signature (RSA/ECDSA)...
        let signed_pdf_bytes = Bytes::from(pdf_content); 

        // Generating cryptographic hash for database integrity
        let mut hasher = Sha256::new();
        hasher.update(&signed_pdf_bytes);
        let pdf_hash = hex::encode(hasher.finalize());

        // Mocking XML Generation (e.g., UBL standard for European B2B invoices)...
        let xml_content = format!("<invoice><id>{}</id></invoice>", invoice.id());
        let signed_xml_bytes = Bytes::from(xml_content);
        
        let mut hasher = Sha256::new();
        hasher.update(&signed_xml_bytes);
        let xml_hash = hex::encode(hasher.finalize());

        Ok(GeneratedArtifacts {
            pdf_bytes: signed_pdf_bytes,
            pdf_hash,
            xml_bytes: signed_xml_bytes,
            xml_hash,
        })
    }

    /// Helper to reliably update state on failure
    async fn fail_invoice(&self, invoice: &mut Invoice, reason: String) {
        tracing::error!(invoice_id = %invoice.id(), "Failing invoice: {}", reason);
        invoice.mark_as_failed(reason);
        let _ = self.invoice_repo.save(invoice).await;
    }
}