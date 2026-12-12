-- v1.1.0: Bank reconciliation.
-- Reconciliation only MARKS existing posted ledger lines as cleared against a
-- bank statement ending balance. It never creates or modifies journal entries.

CREATE TABLE IF NOT EXISTS bank_reconciliations (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    statement_date TEXT NOT NULL,
    statement_ending_balance_minor INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'completed')),
    completed_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE,
    FOREIGN KEY (account_id) REFERENCES accounts(id)
);

-- At most one in-progress reconciliation per account.
CREATE UNIQUE INDEX IF NOT EXISTS idx_bank_reconciliations_one_draft
    ON bank_reconciliations (account_id) WHERE status = 'draft';

CREATE INDEX IF NOT EXISTS idx_bank_reconciliations_company
    ON bank_reconciliations (company_id, statement_date DESC);

-- A ledger line can be cleared by at most one reconciliation, ever.
CREATE TABLE IF NOT EXISTS reconciliation_cleared_lines (
    reconciliation_id TEXT NOT NULL,
    journal_line_id TEXT NOT NULL PRIMARY KEY,
    FOREIGN KEY (reconciliation_id) REFERENCES bank_reconciliations(id) ON DELETE CASCADE,
    FOREIGN KEY (journal_line_id) REFERENCES journal_lines(id)
);

CREATE INDEX IF NOT EXISTS idx_reconciliation_cleared_by_rec
    ON reconciliation_cleared_lines (reconciliation_id);

-- Completed reconciliations are immutable.
CREATE TRIGGER IF NOT EXISTS trg_bank_reconciliations_immutable_update
BEFORE UPDATE ON bank_reconciliations
FOR EACH ROW
WHEN OLD.status = 'completed'
BEGIN
    SELECT RAISE(ABORT, 'Completed reconciliations cannot be modified');
END;

CREATE TRIGGER IF NOT EXISTS trg_bank_reconciliations_immutable_delete
BEFORE DELETE ON bank_reconciliations
FOR EACH ROW
WHEN OLD.status = 'completed'
BEGIN
    SELECT RAISE(ABORT, 'Completed reconciliations cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_reconciliation_cleared_immutable_insert
BEFORE INSERT ON reconciliation_cleared_lines
FOR EACH ROW
WHEN (SELECT status FROM bank_reconciliations WHERE id = NEW.reconciliation_id) = 'completed'
BEGIN
    SELECT RAISE(ABORT, 'Completed reconciliations cannot be modified');
END;

CREATE TRIGGER IF NOT EXISTS trg_reconciliation_cleared_immutable_delete
BEFORE DELETE ON reconciliation_cleared_lines
FOR EACH ROW
WHEN (SELECT status FROM bank_reconciliations WHERE id = OLD.reconciliation_id) = 'completed'
BEGIN
    SELECT RAISE(ABORT, 'Completed reconciliations cannot be modified');
END;
