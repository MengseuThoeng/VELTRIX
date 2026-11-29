use thiserror::Error;

#[derive(Debug, Error)]
pub enum VeltrixError {
    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Accounting invariant violation: {0}")]
    AccountingInvariant(String),

    #[error("Currency mismatch: expected {expected}, got {actual}")]
    CurrencyMismatch {
        expected: &'static str,
        actual: &'static str,
    },

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Accounting period is locked or closed: {0}")]
    LockedPeriod(String),

    #[error("Invalid state transition: {0}")]
    InvalidStateTransition(String),

    #[error("Database error: {0}")]
    Database(String),
}
