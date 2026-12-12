-- v1.1.0: Recurring invoice and bill templates.
-- Templates only ever generate DRAFT documents; posting stays a manual, auditable step.

CREATE TABLE IF NOT EXISTS recurring_templates (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('invoice', 'bill')),
    name TEXT NOT NULL,
    party_id TEXT NOT NULL,
    frequency TEXT NOT NULL CHECK (frequency IN ('weekly', 'monthly', 'quarterly', 'yearly')),
    next_run_date TEXT NOT NULL,
    end_date TEXT,
    due_days INTEGER NOT NULL DEFAULT 30 CHECK (due_days >= 0),
    payload_json TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    last_generated_on TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_recurring_templates_due
    ON recurring_templates (company_id, is_active, next_run_date);
