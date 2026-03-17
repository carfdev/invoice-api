use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    company::Company,
    repositories::{CompanyRepository, RepositoryError},
};
use super::error::map_sqlx_error;

/// The concrete PostgreSQL implementation of the CompanyRepository port.
pub struct PostgresCompanyRepository {
    pool: PgPool,
}

impl PostgresCompanyRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CompanyRepository for PostgresCompanyRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Company>, RepositoryError> {
        let record = sqlx::query!(
            r#"
            SELECT id, common_name, is_active, created_at, updated_at
            FROM companies
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(record.map(|r| {
            Company::restore(r.id, r.common_name, r.is_active, r.created_at, r.updated_at)
        }))
    }

    async fn find_by_cn(&self, common_name: &str) -> Result<Option<Company>, RepositoryError> {
        let record = sqlx::query!(
            r#"
            SELECT id, common_name, is_active, created_at, updated_at
            FROM companies
            WHERE common_name = $1
            "#,
            common_name
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(record.map(|r| {
            Company::restore(r.id, r.common_name, r.is_active, r.created_at, r.updated_at)
        }))
    }

    async fn save(&self, company: &Company) -> Result<(), RepositoryError> {
        sqlx::query!(
            r#"
            INSERT INTO companies (id, common_name, is_active, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET
                common_name = EXCLUDED.common_name,
                is_active = EXCLUDED.is_active,
                updated_at = EXCLUDED.updated_at
            "#,
            company.id(),
            company.common_name(),
            company.is_active(),
            // Assuming we added simple getters for these in the domain
            company.created_at(), 
            company.updated_at()
        )
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(())
    }

    async fn list_all(&self) -> Result<Vec<Company>, RepositoryError> {
        let records = sqlx::query!(
            r#"
            SELECT id, common_name, is_active, created_at, updated_at
            FROM companies
            ORDER BY created_at DESC
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        Ok(records
            .into_iter()
            .map(|r| Company::restore(r.id, r.common_name, r.is_active, r.created_at, r.updated_at))
            .collect())
    }
}