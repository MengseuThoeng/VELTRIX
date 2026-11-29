-- Phase 3: Double-Entry Accounting Engine & Immutability Triggers

CREATE TABLE IF NOT EXISTS document_sequences (
    company_id TEXT NOT NULL,
    doc_type TEXT NOT NULL,
    fiscal_year INTEGER NOT NULL,
    next_number INTEGER NOT NULL DEFAULT 1 CHECK (next_number >= 1),
    PRIMARY KEY (company_id, doc_type, fiscal_year),
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS journal_entries (
    id TEXT PRIMARY KEY NOT NULL,
    company_id TEXT NOT NULL,
    entry_number TEXT NOT NULL,
    entry_date TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'reversed')),
    currency TEXT NOT NULL,
    memo TEXT NOT NULL,
    source_type TEXT,
    source_id TEXT,
    reversal_of_id TEXT,
    reversed_by_id TEXT,
    posted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (company_id, entry_number),
    FOREIGN KEY (company_id) REFERENCES companies(id) ON DELETE CASCADE,
    FOREIGN KEY (reversal_of_id) REFERENCES journal_entries(id),
    FOREIGN KEY (reversed_by_id) REFERENCES journal_entries(id)
);

CREATE INDEX IF NOT EXISTS idx_journal_entries_company_date_status
    ON journal_entries (company_id, entry_date DESC, status);

CREATE TABLE IF NOT EXISTS journal_lines (
    id TEXT PRIMARY KEY NOT NULL,
    journal_entry_id TEXT NOT NULL,
    line_number INTEGER NOT NULL CHECK (line_number >= 1),
    account_id TEXT NOT NULL,
    debit_minor INTEGER NOT NULL CHECK (debit_minor >= 0),
    credit_minor INTEGER NOT NULL CHECK (credit_minor >= 0),
    description TEXT,
    CHECK ((debit_minor > 0 AND credit_minor = 0) OR (credit_minor > 0 AND debit_minor = 0)),
    UNIQUE (journal_entry_id, line_number),
    FOREIGN KEY (journal_entry_id) REFERENCES journal_entries(id) ON DELETE CASCADE,
    FOREIGN KEY (account_id) REFERENCES accounts(id)
);

CREATE INDEX IF NOT EXISTS idx_journal_lines_account
    ON journal_lines (account_id, journal_entry_id);

-- Enforce posted entry immutability at the SQLite engine level

CREATE TRIGGER IF NOT EXISTS trg_journal_entries_prevent_delete_posted
BEFORE DELETE ON journal_entries
FOR EACH ROW
WHEN OLD.status != 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Posted or reversed journal entries cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_journal_entries_prevent_mutate_posted
BEFORE UPDATE ON journal_entries
FOR EACH ROW
WHEN OLD.status != 'draft'
  AND NOT (
      OLD.status = 'posted'
      AND NEW.status = 'reversed'
      AND OLD.reversed_by_id IS NULL
      AND NEW.reversed_by_id IS NOT NULL
      AND NEW.company_id = OLD.company_id
      AND NEW.entry_number = OLD.entry_number
      AND NEW.entry_date = OLD.entry_date
      AND NEW.currency = OLD.currency
      AND NEW.memo = OLD.memo
      AND NEW.posted_at IS OLD.posted_at
      AND NEW.created_at = OLD.created_at
  )
BEGIN
    SELECT RAISE(ABORT, 'Posted or reversed journal entries cannot be silently modified');
END;

CREATE TRIGGER IF NOT EXISTS trg_journal_lines_prevent_insert_posted
BEFORE INSERT ON journal_lines
FOR EACH ROW
WHEN (SELECT status FROM journal_entries WHERE id = NEW.journal_entry_id) != 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Cannot insert lines into a posted or reversed journal entry');
END;

CREATE TRIGGER IF NOT EXISTS trg_journal_lines_prevent_update_posted
BEFORE UPDATE ON journal_lines
FOR EACH ROW
WHEN (SELECT status FROM journal_entries WHERE id = OLD.journal_entry_id) != 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Cannot modify lines of a posted or reversed journal entry');
END;

CREATE TRIGGER IF NOT EXISTS trg_journal_lines_prevent_delete_posted
BEFORE DELETE ON journal_lines
FOR EACH ROW
WHEN (SELECT status FROM journal_entries WHERE id = OLD.journal_entry_id) != 'draft'
BEGIN
    SELECT RAISE(ABORT, 'Cannot delete lines from a posted or reversed journal entry');
END;
