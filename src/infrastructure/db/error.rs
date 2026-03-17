use sqlx::Error as SqlxError;
use crate::domain::repositories::RepositoryError;

pub fn map_sqlx_error(err: SqlxError) -> RepositoryError {
    match err {
        SqlxError::RowNotFound => RepositoryError::NotFound,
        SqlxError::Database(db_err) if db_err.is_unique_violation() => {
            RepositoryError::Conflict
        }
        _ => RepositoryError::System(err.to_string()),
    }
}