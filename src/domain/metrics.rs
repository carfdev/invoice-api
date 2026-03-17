use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Tracks API usage and generated resources for a specific company over a billing period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageMetrics {
    company_id: Uuid,
    /// The billing period, formatted as "YYYY-MM".
    billing_period: String,
    total_api_calls: u64,
    total_invoices_generated: u64,
    last_updated: DateTime<Utc>,
}

impl UsageMetrics {
    /// Creates a new, empty metrics tracker for a given period.
    pub fn new(company_id: Uuid, billing_period: String) -> Self {
        Self {
            company_id,
            billing_period,
            total_api_calls: 0,
            total_invoices_generated: 0,
            last_updated: Utc::now(),
        }
    }

    /// Restores a metrics record from persistence.
    pub fn restore(
        company_id: Uuid,
        billing_period: String,
        total_api_calls: u64,
        total_invoices_generated: u64,
        last_updated: DateTime<Utc>,
    ) -> Self {
        Self {
            company_id,
            billing_period,
            total_api_calls,
            total_invoices_generated,
            last_updated,
        }
    }

    // --- Business Logic ---

    /// Increments the API call counter safely.
    pub fn record_api_call(&mut self) {
        self.total_api_calls = self.total_api_calls.saturating_add(1);
        self.last_updated = Utc::now();
    }

    // --- Getters ---
    pub fn company_id(&self) -> Uuid { self.company_id }
    pub fn billing_period(&self) -> &str { &self.billing_period }
    pub fn total_api_calls(&self) -> u64 { self.total_api_calls }
    pub fn total_invoices_generated(&self) -> u64 { self.total_invoices_generated }
}