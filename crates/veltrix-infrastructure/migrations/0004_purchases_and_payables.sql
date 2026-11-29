-- Phase 5: Vendors, Purchase Bills, Vendor Payments, and Payables

CREATE TABLE IF NOT EXISTS vendors (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    email TEXT,
    phone TEXT,
    address TEXT,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (company_id, code),
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_vendors_company_name
    ON vendors (company_id, name);

CREATE TABLE IF NOT EXISTS purchase_bills (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    bill_number TEXT NOT NULL,
    vendor_reference TEXT,
    vendor_id TEXT NOT NULL,
    bill_date TEXT NOT NULL,
    due_date TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'partially_paid', 'paid', 'void')),
    currency TEXT NOT NULL,
    subtotal_minor INTEGER NOT NULL CHECK (subtotal_minor >= 0),
    tax_total_minor INTEGER NOT NULL CHECK (tax_total_minor >= 0),
    total_minor INTEGER NOT NULL CHECK (total_minor > 0),
    amount_paid_minor INTEGER NOT NULL DEFAULT 0 CHECK (amount_paid_minor >= 0),
    notes TEXT,
    journal_entry_id TEXT,
    posted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (company_id, bill_number),
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE,
    FOREIGN KEY (vendor_id) REFERENCES vendors(id),
    FOREIGN KEY (journal_entry_id) REFERENCES journal_entries(id)
);

CREATE INDEX IF NOT EXISTS idx_purchase_bills_company_vendor_status
    ON purchase_bills (company_id, vendor_id, status, due_date);

CREATE TABLE IF NOT EXISTS purchase_bill_lines (
    id TEXT PRIMARY KEY NOT NULL,
    bill_id TEXT NOT NULL,
    line_number INTEGER NOT NULL CHECK (line_number >= 1),
    description TEXT NOT NULL,
    expense_account_id TEXT NOT NULL,
    quantity TEXT NOT NULL,
    unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor >= 0),
    tax_rate_percent TEXT NOT NULL,
    line_subtotal_minor INTEGER NOT NULL CHECK (line_subtotal_minor >= 0),
    line_tax_minor INTEGER NOT NULL CHECK (line_tax_minor >= 0),
    line_total_minor INTEGER NOT NULL CHECK (line_total_minor >= 0),
    UNIQUE (bill_id, line_number),
    FOREIGN KEY (bill_id) REFERENCES purchase_bills(id) ON DELETE CASCADE,
    FOREIGN KEY (expense_account_id) REFERENCES accounts(id)
);

CREATE TABLE IF NOT EXISTS vendor_payments (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    payment_number TEXT NOT NULL,
    vendor_id TEXT NOT NULL,
    payment_date TEXT NOT NULL,
    payment_account_id TEXT NOT NULL,
    currency TEXT NOT NULL,
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    reference TEXT,
    journal_entry_id TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (company_id, payment_number),
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE,
    FOREIGN KEY (vendor_id) REFERENCES vendors(id),
    FOREIGN KEY (payment_account_id) REFERENCES accounts(id),
    FOREIGN KEY (journal_entry_id) REFERENCES journal_entries(id)
);

CREATE TABLE IF NOT EXISTS vendor_payment_allocations (
    id TEXT PRIMARY KEY NOT NULL,
    payment_id TEXT NOT NULL,
    bill_id TEXT NOT NULL,
    amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
    UNIQUE (payment_id, bill_id),
    FOREIGN KEY (payment_id) REFERENCES vendor_payments(id) ON DELETE CASCADE,
    FOREIGN KEY (bill_id) REFERENCES purchase_bills(id)
);
