use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

/// Represents all possible domain violations for an Invoice.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum InvoiceError {
    #[error("Cannot modify an invoice that is not in the Pending state.")]
    ImmutableState,

    #[error("Invoice must have at least one line item before generation.")]
    EmptyInvoice,

    #[error("Line item quantity must be strictly positive.")]
    InvalidQuantity,

    #[error("Line item unit price cannot be negative.")]
    NegativePrice,

    #[error("Invoice generation failed: {0}")]
    GenerationFailed(String),
}

/// The state of the invoice processing pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvoiceStatus {
    Pending,
    Generating,
    Completed,
    Cancelled,
    Failed(String),
}

/// A line item belonging to an Invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineItem {
    description: String,
    quantity: u32,
    /// Price in the smallest currency unit (e.g., cents) to prevent precision loss.
    unit_price_cents: i64, 
}

impl LineItem {
    pub fn total_cents(&self) -> i64 {
        (self.quantity as i64) * self.unit_price_cents
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn quantity(&self) -> u32 {
        self.quantity
    }

    pub fn unit_price_cents(&self) -> i64 {
        self.unit_price_cents
    }
}

/// The core Invoice aggregate root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invoice {
    id: Uuid,
    company_id: Uuid,
    status: InvoiceStatus,
    items: Vec<LineItem>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Invoice {
    /// Creates a new, empty Invoice for a specific company.
    pub fn new(company_id: Uuid) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            company_id,
            status: InvoiceStatus::Pending,
            items: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    /// Restores an Invoice from persistence.
    pub fn restore(
        id: Uuid,
        company_id: Uuid,
        status: InvoiceStatus,
        items: Vec<LineItem>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            company_id,
            status,
            items,
            created_at,
            updated_at,
        }
    }

    // --- Business Logic ---

    /// Adds a line item to the invoice. Enforces immutability if not pending.
    pub fn add_item(&mut self, description: String, quantity: u32, unit_price_cents: i64) -> Result<(), InvoiceError> {
        if self.status != InvoiceStatus::Pending {
            return Err(InvoiceError::ImmutableState);
        }
        if quantity == 0 {
            return Err(InvoiceError::InvalidQuantity);
        }
        if unit_price_cents < 0 {
            return Err(InvoiceError::NegativePrice);
        }

        self.items.push(LineItem {
            description,
            quantity,
            unit_price_cents,
        });
        self.updated_at = Utc::now();

        Ok(())
    }

    /// Calculates the total amount of the invoice in cents.
    pub fn total_amount_cents(&self) -> i64 {
        self.items.iter().map(|item| item.total_cents()).sum()
    }

    /// Transitions the invoice to the Generating state prior to offloading to the worker pool.
    pub fn mark_as_generating(&mut self) -> Result<(), InvoiceError> {
        if self.status != InvoiceStatus::Pending {
            return Err(InvoiceError::ImmutableState);
        }
        if self.items.is_empty() {
            return Err(InvoiceError::EmptyInvoice);
        }

        self.status = InvoiceStatus::Generating;
        self.updated_at = Utc::now();
        Ok(())
    }

    /// Marks the invoice generation as successful.
    pub fn mark_as_completed(&mut self) {
        self.status = InvoiceStatus::Completed;
        self.updated_at = Utc::now();
    }

    /// Marks the invoice generation as failed.
    pub fn mark_as_failed(&mut self, reason: String) {
        self.status = InvoiceStatus::Failed(reason);
        self.updated_at = Utc::now();
    }

    // --- Getters ---

    pub fn id(&self) -> Uuid { self.id }
    pub fn company_id(&self) -> Uuid { self.company_id }
    pub fn status(&self) -> &InvoiceStatus { &self.status }
    pub fn items(&self) -> &[LineItem] { &self.items }


    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}