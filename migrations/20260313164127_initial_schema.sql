-- 1. Create the companies table
CREATE TABLE companies (
    id UUID PRIMARY KEY,
    common_name VARCHAR(255) NOT NULL UNIQUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Index the common_name since we query by it in the mTLS middleware
CREATE INDEX idx_companies_common_name ON companies(common_name);

-- 2. Create the invoices table
CREATE TABLE invoices (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE RESTRICT,
    status VARCHAR(50) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invoices_company_id ON invoices(company_id);

-- 3. Create the line items table (1-to-many with invoices)
CREATE TABLE invoice_line_items (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    description TEXT NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price_cents BIGINT NOT NULL CHECK (unit_price_cents >= 0)
);

CREATE INDEX idx_invoice_line_items_invoice_id ON invoice_line_items(invoice_id);

-- 4. Create the documents table
CREATE TABLE documents (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    document_type VARCHAR(10) NOT NULL, -- 'Pdf' or 'Xml'
    storage_url TEXT NOT NULL,
    file_hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_documents_invoice_id ON documents(invoice_id);

-- 5. Create the usage metrics table
CREATE TABLE usage_metrics (
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    billing_period VARCHAR(7) NOT NULL, -- Format: YYYY-MM
    total_api_calls BIGINT NOT NULL DEFAULT 0,
    total_invoices_generated BIGINT NOT NULL DEFAULT 0,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (company_id, billing_period)
);
