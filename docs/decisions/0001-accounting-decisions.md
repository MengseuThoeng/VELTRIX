# ADR 0001: Core Accounting Policy Decisions

Status: **Confirmed** (Approved 2026-11-29)

The following core accounting rules govern VELTRIX MVP implementation across domain validation, database migrations, and reporting:

| Policy Area | Confirmed Decision | Implementation Rule |
|---|---|---|
| **Supported currencies & precision** | Configurable per company at setup | Support `USD` (2 dec), `KHR` (0 dec), `EUR` (2 dec), `GBP` (2 dec), `CAD` (2 dec), `AUD` (2 dec). Centralize precision and rounding in `veltrix-shared::Money` using exact `rust_decimal::Decimal`. |
| **Fiscal year start & periods** | Configurable start month, monthly periods | Company sets `fiscal_year_start_month` (`1..=12`, default `1` = Jan–Dec). Generate 12 monthly `accounting_periods` per fiscal year. |
| **Reporting basis** | Accrual basis | Double-entry posting recognizes revenue on invoice posting and expenses on bill posting. |
| **Date locking & period closing** | Hard-lock closed periods | Transactions cannot be posted into a `Closed` accounting period; corrections require reversal/adjustment in an `Open` period. |
| **Tax configuration** | Tax-exclusive pricing (default) | Line unit prices exclude tax by default; tax is computed per line/document in the domain layer. |
| **Document numbering** | Yearly prefix format | Format `<PREFIX>-<YEAR>-<SEQUENCE>` (e.g., `INV-2026-0001`), tracked per company and sequence scope. |
| **Multi-currency & FX gain/loss** | Deferred | Out of initial single-currency company MVP scope. |
| **Negative inventory** | Deferred | Out of MVP scope (future inventory module). |
