use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    metrics::UsageMetrics,
    repositories::{MetricsRepository, RepositoryError},
};
use super::error::map_sqlx_error;

pub struct PostgresMetricsRepository {
    pool: PgPool,
}

impl PostgresMetricsRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MetricsRepository for PostgresMetricsRepository {
    async fn get_metrics(
        &self,
        company_id: Uuid,
        billing_period: &str,
    ) -> Result<Option<UsageMetrics>, RepositoryError> {
        let record = sqlx::query!(
            r#"
            SELECT company_id, billing_period, total_api_calls, total_invoices_generated, last_updated
            FROM usage_metrics
            WHERE company_id = $1 AND billing_period = $2
            "#,
            company_id,
            billing_period
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(record.map(|r| {
            UsageMetrics::restore(
                r.company_id,
                r.billing_period,
                r.total_api_calls as u64,
                r.total_invoices_generated as u64,
                r.last_updated,
            )
        }))
    }

    async fn increment_api_calls(
        &self,
        company_id: Uuid,
        billing_period: &str,
    ) -> Result<(), RepositoryError> {
        // Atomic UPSERT query prevents race conditions at high concurrency
        sqlx::query!(
            r#"
            INSERT INTO usage_metrics (company_id, billing_period, total_api_calls, total_invoices_generated, last_updated)
            VALUES ($1, $2, 1, 0, NOW())
            ON CONFLICT (company_id, billing_period) DO UPDATE SET
                total_api_calls = usage_metrics.total_api_calls + 1,
                last_updated = NOW()
            "#,
            company_id,
            billing_period
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(())
    }

    async fn increment_invoices(
        &self,
        company_id: Uuid,
        billing_period: &str,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            r#"
            INSERT INTO usage_metrics (company_id, billing_period, total_api_calls, total_invoices_generated, last_updated)
            VALUES ($1, $2, 0, 1, NOW())
            ON CONFLICT (company_id, billing_period) DO UPDATE SET
                total_invoices_generated = usage_metrics.total_invoices_generated + 1,
                last_updated = NOW()
            "#,
            company_id,
            billing_period
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(())
    }

    async fn save(&self, metrics: &UsageMetrics) -> Result<(), RepositoryError> {
        // We use an upsert just in case the record is new
        sqlx::query!(
            r#"
            INSERT INTO usage_metrics (company_id, billing_period, total_api_calls, total_invoices_generated, last_updated)
            VALUES ($1, $2, $3, $4, NOW())
            ON CONFLICT (company_id, billing_period) DO UPDATE SET
                total_api_calls = EXCLUDED.total_api_calls,
                total_invoices_generated = EXCLUDED.total_invoices_generated,
                last_updated = NOW()
            "#,
            metrics.company_id(),
            metrics.billing_period(),
            metrics.total_api_calls() as i64,
            metrics.total_invoices_generated() as i64
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(())
    }

    async fn get_metrics_for_all_companies(
        &self,
        billing_period: &str,
    ) -> Result<Vec<UsageMetrics>, RepositoryError> {
        let records = sqlx::query!(
            r#"
            SELECT company_id, billing_period, total_api_calls, total_invoices_generated, last_updated
            FROM usage_metrics
            WHERE billing_period = $1
            "#,
            billing_period
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(records
            .into_iter()
            .map(|r| {
                UsageMetrics::restore(
                    r.company_id,
                    r.billing_period,
                    r.total_api_calls as u64,
                    r.total_invoices_generated as u64,
                    r.last_updated,
                )
            })
            .collect())
    }
}