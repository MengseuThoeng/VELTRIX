# VELTRIX Database Schema

## Core Tables

| Table | Purpose | Key Constraints |
|---|---|---|
| `companies` | Business/workspace profile | Single active company per workspace |
| `accounts` | Chart of accounts | Unique code, account type enum |
| `accounting_periods` | Fiscal years and periods | Locked dates, period status |
| `journal_entries` | Journal entry headers | Unique entry number, posted status |
| `journal_lines` | Debit and credit entry lines | Foreign key to `journal_entries` and `accounts` |
| `customers` | Customer profiles | Unique customer code/email |
| `vendors` | Vendor profiles | Unique vendor code |
| `items` | Products and services | Unique item code |
| `sales_invoices` | Sales invoices | Unique invoice number, draft/posted status |
| `sales_invoice_lines` | Invoice lines | Item ID, unit price, quantity, tax |
| `customer_payments` | Customer payment receipts | Payment method, allocation mapping |
| `purchase_bills` | Vendor purchase bills | Unique bill number |
| `purchase_bill_lines` | Bill lines | Account ID or Item ID, amount |
| `vendor_payments` | Vendor disbursements | Bank account ID, allocation |
| `bank_accounts` | Bank and cash registers | Linked GL account ID |
| `audit_events` | Immutable business action log | Timestamp UTC, actor, payload |
| `recurring_templates` | Recurring invoice/bill schedules (v1.1.0) | Generates drafts only; frequency enum, next run date |
| `bank_reconciliations` | Bank reconciliation sessions (v1.1.0) | One draft per account; completed rows immutable |
| `reconciliation_cleared_lines` | Ledger lines cleared by a reconciliation (v1.1.0) | A journal line can be cleared once; no ledger changes |
