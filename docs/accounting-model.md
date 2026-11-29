# VELTRIX Accounting Model

## Invariants & Principles

1. **Double-Entry Bookkeeping:**
   * Every posted journal entry must contain at least two lines.
   * Total debits must equal total credits exactly: `Σ Debits == Σ Credits`.
   * Unbalanced entries are rejected by domain validation.

2. **Money Precision:**
   * Floating-point numbers (`f32`, `f64`) are **strictly prohibited** for money.
   * Stored using exact decimals (`rust_decimal::Decimal`) or integer minor units.
   * Currency codes are explicit (e.g. `USD`, `KHR`, `EUR`).

3. **Immutability of Posted Records:**
   * Drafts can be edited.
   * Posted journal entries cannot be edited or deleted.
   * Corrections must use reversal transactions or adjustment entries, preserving complete audit trails.

4. **Source Document Traceability:**
   * Invoices and bills generate journal entries atomically in a single database transaction.
   * Every journal entry references its source document ID.
