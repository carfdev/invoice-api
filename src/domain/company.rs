use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

/// Represents all possible domain violations for a Company.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CompanyError {
    #[error("Company '{0}' is inactive and cannot perform operations.")]
    AccountSuspended(String),

    #[error("Company Common Name (CN) cannot be empty or solely whitespace.")]
    InvalidCommonName,
}

/// The core B2B tenant aggregate root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Company {
    id: Uuid,
    common_name: String,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Company {
    /// Creates a new Company instance, enforcing initial business invariants.
    pub fn new(common_name: impl Into<String>) -> Result<Self, CompanyError> {
        let cn = common_name.into();
        let trimmed_cn = cn.trim();

        if trimmed_cn.is_empty() {
            return Err(CompanyError::InvalidCommonName);
        }

        let now = Utc::now();

        Ok(Self {
            id: Uuid::new_v4(),
            // Ensure we store the sanitized CN
            common_name: trimmed_cn.to_string(), 
            is_active: true,
            created_at: now,
            updated_at: now,
        })
    }

    /// Reconstitutes a Company from persistence without triggering domain events/rules.
    /// This should ONLY be called by the repository layer.
    pub fn restore(
        id: Uuid,
        common_name: String,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            common_name,
            is_active,
            created_at,
            updated_at,
        }
    }

    // --- Business Logic ---

    /// Verifies if the company is authorized to perform system operations.
    pub fn check_active_status(&self) -> Result<(), CompanyError> {
        if !self.is_active {
            return Err(CompanyError::AccountSuspended(self.common_name.clone()));
        }
        Ok(())
    }

    /// Revokes the company's access to the API.
    pub fn suspend(&mut self) {
        self.is_active = false;
        self.updated_at = Utc::now();
    }

    /// Restores the company's access to the API.
    pub fn activate(&mut self) {
        self.is_active = true;
        self.updated_at = Utc::now();
    }

    // --- Getters (Read-only access) ---

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn common_name(&self) -> &str {
        &self.common_name
    }

    pub fn is_active(&self) -> bool {
        self.is_active
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}