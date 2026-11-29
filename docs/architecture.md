# VELTRIX Architecture

## Overview
VELTRIX is an open-source, local-first desktop accounting application built with **Tauri 2**, **Rust**, and **React + TypeScript**.

## System Diagram
```text
+------------------------------------------------------+
|                  VELTRIX DESKTOP                     |
+------------------------------------------------------+
|                 React + TypeScript                   |
|                                                      |
|  Dashboard | Sales | Purchases | Banking | Reports   |
|  shadcn/ui | Tailwind | TanStack Table | Forms       |
+--------------------------+---------------------------+
                           |
                    Tauri Commands
                    Typed DTOs
                           |
+--------------------------v---------------------------+
|                    Rust Application                  |
|                                                      |
|  Command/API Layer (`apps/desktop/src-tauri`)        |
|       |                                              |
|  Application Services (`crates/veltrix-application`) |
|       |                                              |
|  Domain Layer (`crates/veltrix-domain`)              |
|  Accounting | Invoicing | Payments | Reporting       |
|       |                                              |
|  Repository / SQLx Layer (`crates/infra`)            |
+--------------------------+---------------------------+
                           |
+--------------------------v---------------------------+
|                       SQLite                         |
|                                                      |
|  Migrations | Constraints | Indexes | Transactions   |
+------------------------------------------------------+
```

## Layer Responsibilities
* **Frontend (`apps/desktop`):** Pure presentation, form validation feedback, UI navigation. Never computes authoritative ledger balances or accounting math.
* **Tauri Commands Boundary:** Strongly-typed IPC boundary using Serde DTOs.
* **Application Services (`crates/veltrix-application`):** Use cases, multi-step transaction boundaries, audit trail logging.
* **Domain Layer (`crates/veltrix-domain`):** Double-entry invariants, money arithmetic, posting state machine. Zero UI dependencies.
* **Infrastructure (`crates/veltrix-infrastructure`):** SQLite connection pool, explicit SQLx migrations, database constraints.

## Financial Report Export Behavior
* **Authoritative Generation:** All Trial Balance, Profit & Loss, and Balance Sheet CSV files are formatted in Rust (`crates/veltrix-domain/src/reports.rs`) using RFC 4180 escaping (`csv_escape`) strictly from posted/reversed journal entries (`status IN ('posted', 'reversed')`). Draft entries, draft invoices, and draft bills are never included.
* **Explicit Dates:** Every exported CSV includes the explicit statement `asOfDate` or `start_date..end_date` range and currency code in the header row.
* **Desktop Delivery:** The frontend invokes `export_report_csv` over Tauri IPC and initiates a standard UTF-8 CSV file download without exposing arbitrary host filesystem write permissions.
