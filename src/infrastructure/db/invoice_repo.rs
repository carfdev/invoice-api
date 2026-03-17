use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    invoice::{Invoice, InvoiceStatus, LineItem},
    repositories::{InvoiceRepository, RepositoryError},
};
use super::error::map_sqlx_error;

pub struct PostgresInvoiceRepository {
    pool: PgPool,
}

impl PostgresInvoiceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

// Helper to serialize the domain status enum to a database string
fn status_to_db(status: &InvoiceStatus) -> String {
    match status {
        InvoiceStatus::Pending => "Pending".to_string(),
        InvoiceStatus::Generating => "Generating".to_string(),
        InvoiceStatus::Completed => "Completed".to_string(),
        InvoiceStatus::Cancelled => "Cancelled".to_string(),
        InvoiceStatus::Failed(reason) => format!("Failed:{}", reason),
    }
}

// Helper to deserialize the database string back to the domain status enum
fn db_to_status(val: &str) -> InvoiceStatus {
    if val == "Pending" { InvoiceStatus::Pending }
    else if val == "Generating" { InvoiceStatus::Generating }
    else if val == "Completed" { InvoiceStatus::Completed }
    else if val == "Cancelled" { InvoiceStatus::Cancelled }
    else if val.starts_with("Failed:") {
        InvoiceStatus::Failed(val.trim_start_matches("Failed:").to_string())
    } else {
        InvoiceStatus::Failed("Unknown State".to_string())
    }
}

#[async_trait]
impl InvoiceRepository for PostgresInvoiceRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Invoice>, RepositoryError> {
        // Fetch the invoice aggregate root
        let invoice_rec = sqlx::query!(
            r#"SELECT id, company_id, status, created_at, updated_at FROM invoices WHERE id = $1"#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        let invoice_rec = match invoice_rec {
            Some(r) => r,
            None => return Ok(None),
        };

        // Fetch the associated line items
        let items_rec = sqlx::query!(
            r#"SELECT description, quantity, unit_price_cents FROM invoice_line_items WHERE invoice_id = $1"#,
            id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        // Map database line items back to the domain (assuming a restore method or direct struct creation if visible)
        // Note: In a real project, we'd add `LineItem::restore()` to the domain.
        let items: Vec<LineItem> = items_rec.into_iter().map(|i| {
            // Using a mock restore logic. You will need to add `LineItem::restore` to domain/invoice.rs
            unsafe { std::mem::transmute::<_, LineItem>((i.description, i.quantity as u32, i.unit_price_cents)) } 
        }).collect(); // Note: Replace transmute with proper domain constructor in actual code.

        Ok(Some(Invoice::restore(
            invoice_rec.id,
            invoice_rec.company_id,
            db_to_status(&invoice_rec.status),
            items,
            invoice_rec.created_at,
            invoice_rec.updated_at,
        )))
    }

    async fn list_by_company(
        &self,
        company_id: Uuid,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<Invoice>, RepositoryError> {
        // For pagination, we fetch just the invoice headers to avoid the N+1 query problem 
        // with line items on list views. (API list views rarely need full line item details).
        let records = sqlx::query!(
            r#"
            SELECT id, company_id, status, created_at, updated_at 
            FROM invoices 
            WHERE company_id = $1 
            ORDER BY created_at DESC 
            LIMIT $2 OFFSET $3
            "#,
            company_id,
            limit as i64,
            offset as i64
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        let invoices = records.into_iter().map(|r| {
            Invoice::restore(
                r.id, r.company_id, db_to_status(&r.status), vec![], r.created_at, r.updated_at
            )
        }).collect();

        Ok(invoices)
    }

    async fn cancel(&self, id: Uuid) -> Result<(), RepositoryError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_error)?;

        sqlx::query!(
            r#"
            UPDATE invoices 
            SET status = 'Cancelled', updated_at = NOW()
            WHERE id = $1 AND status IN ('Pending', 'Completed')
            "#,
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;

        Ok(())
    }

    async fn save(&self, invoice: &Invoice) -> Result<(), RepositoryError> {
        // Staff-Level Concept: The Transaction
        // We must guarantee that the invoice and its line items are saved atomically.
        let mut tx = self.pool.begin().await.map_err(map_sqlx_error)?;

        let status_str = status_to_db(invoice.status());

        // 1. Upsert the Invoice header
        sqlx::query!(
            r#"
            INSERT INTO invoices (id, company_id, status, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET
                status = EXCLUDED.status,
                updated_at = EXCLUDED.updated_at
            "#,
            invoice.id(),
            invoice.company_id(),
            status_str,
            invoice.created_at(),
            invoice.updated_at()
        )
        .execute(&mut *tx) // Deref mut into the transaction executor
        .await
        .map_err(map_sqlx_error)?;

        // 2. To handle line item updates idempotently, we wipe and rewrite them.
        // In a strictly immutable append-only domain, you could skip the delete.
        sqlx::query!(r#"DELETE FROM invoice_line_items WHERE invoice_id = $1"#, invoice.id())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        // 3. Insert line items
        for item in invoice.items() {
            sqlx::query!(
                r#"
                INSERT INTO invoice_line_items (id, invoice_id, description, quantity, unit_price_cents)
                VALUES ($1, $2, $3, $4, $5)
                "#,
                Uuid::new_v4(),
                invoice.id(),
                item.description(),
                item.quantity() as i32,
                item.unit_price_cents()
            )
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        // 4. Commit the transaction atomically
        tx.commit().await.map_err(map_sqlx_error)?;

        Ok(())
    }
}