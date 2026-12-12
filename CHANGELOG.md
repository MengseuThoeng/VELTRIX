# Changelog

All notable changes to **VELTRIX Desktop** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as described in [Versioning & Release Policy](docs/versioning-and-releases.md).

## [1.1.0] - 2026-12-12

### Added
* **Invoice Print / Save as PDF:** Preview any non-draft sales invoice with company, customer, lines, tax, totals and balance due, then print or choose *Save as PDF* in the system print dialog.
* **Command Palette (Ctrl+K):** Keyboard-driven navigation, theme toggle and live transaction search (journal entries, invoices, bills).
* **Recurring Invoices & Bills:** Weekly/monthly/quarterly/yearly templates under *Sales* and *Purchases*. *Generate Due Drafts* creates **draft** documents only (never posted automatically), clamps month-end dates, catches up at most 12 missed runs per template, and leaves a template untouched if generation fails (for example in a locked period).
* **Bank Reconciliation:** In *Cash & Banking*, enter a statement ending balance, tick the ledger lines on the statement (or import a bank CSV for exact-amount, ±3-day auto-matching), and complete when the difference is zero. Completed reconciliations are immutable (enforced by database triggers) and audited. Reconciliation never creates or changes journal entries.

### Database
* Migration `0005_recurring_templates` and `0006_bank_reconciliation` (forward-only; restores of older backups migrate automatically).

### Notes
* Bank CSV dates must be `YYYY-MM-DD`; ambiguous `DD/MM` vs `MM/DD` formats are rejected rather than guessed.

## [1.0.1] - 2026-12-12

### Added
* **Safety Backup Before Updates:** Installing an in-app update first creates a database backup; the update is cancelled if the backup fails.
* **Update Progress:** Download percentage and a progress bar while installing an update.
* **Automatic Update Check:** A silent check on launch and an `UPDATE` badge on the Settings sidebar item when a new version is available.

### Security
* **Content Security Policy:** Enabled a restrictive CSP for the webview (was disabled).
* **Reduced Capabilities:** Replaced `process:default` with `process:allow-restart` and dropped unused `opener:default`.

### Removed
* Leftover `greet` template command and its System Status test form.

## [1.0.0] - 2026-11-29

### Added
* **In-App Auto-Updates:** Integrated `tauri-plugin-updater` and `tauri-plugin-process` with signed `latest.json` release manifests and a **Check for Updates** workflow inside *Settings & Backup*.

## [0.1.2] - 2026-11-29

### Fixed & Changed
* **Version Alignment:** Synchronized `0.1.2` across `Cargo.toml`, `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, and `apps/desktop/src-tauri/tauri.conf.json` so Windows/macOS/Linux installer filenames match the release tag.
* **Windows Startup Diagnostics:** Replaced silent `.expect()` panics during Tauri initialization with `initialize_database_at_path`, `startup-error.log` diagnostics, and a native Windows error dialog on failure.
* **Branding & Icons:** Updated desktop `.ico`/`.icns`/PNG icons, sidebar logo, window favicon, and README banner with the VELTRIX mark.

## [0.1.0] - 2026-11-29

Initial public open-source release of **VELTRIX Desktop** — local-first double-entry accounting software built with Tauri 2, Rust, SQLite/SQLx, React, TypeScript, Tailwind CSS v4, and shadcn/ui.

### Added
* **Core Ledger & Fiscal Control:** Company setup (`USD`, `KHR`, `EUR`, `GBP`, `CAD`, `AUD`), default Chart of Accounts, custom accounts, 12 monthly fiscal periods per year, and hard period locks.
* **Double-Entry Engine:** Draft, posted, and reversal journal entries; exact integer/decimal arithmetic (`rust_decimal::Decimal` / minor units); immutable posted records; general ledger queries.
* **Sales & Receivables:** Customer management, item/service catalog, tax-exclusive invoice drafts and posting (`INV-YYYY-XXXX`), customer partial/full payment allocation, and AR aging.
* **Purchases & Payables:** Vendor management, purchase bill drafts and posting (`BILL-YYYY-XXXX`), vendor partial/full payment allocation, and AP aging.
* **Reports, Banking & Dashboard:** Trial Balance, Profit & Loss, Balance Sheet, Cash/Bank activity, AR/AP aging tables, CSV export, and ledger-backed KPI dashboard.
* **Backup, Restore & Audit Trail:** Atomic SQLite `VACUUM INTO` backups, integrity-checked safe restore with pre-restore safety snapshot and forward schema migrations, global transaction search, and audit event log.
* **Open-Source Release Readiness:** Dual `MIT OR Apache-2.0` licensing, dependency audit, contributor/security guidelines, GitHub issue/PR templates, CI + tagged release workflow with `SHA256SUMS.txt` checksums, and a clearly labeled **Sample Demo Company** onboarding flow.
