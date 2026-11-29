<p align="center">
  <img src="docs/assets/veltrix-logo.png" alt="VELTRIX — Your finances. Your control." width="420" />
</p>

# VELTRIX Desktop

> **Your finances. Your control.**  
> Free, open-source desktop accounting software for individuals and small businesses.

VELTRIX is built on the principle: **Accurate accounting first. A beautiful interface second. Never sacrifice correctness for convenience.**

## Key Capabilities
* **Double-Entry Ledger Engine:** Balanced journal entries, immutable posted records, traceable reversals, and hard fiscal period locks.
* **Exact Decimal Money:** Every monetary calculation uses `rust_decimal::Decimal` and integer minor units (`USD` 2 decimals, `KHR` 0 decimals, `EUR`, `GBP`, `CAD`, `AUD`) — never IEEE-754 floating point.
* **Sales & Purchases:** Customers, items/services, tax-exclusive invoices (`INV-YYYY-XXXX`), customer partial/full payment allocation, vendors, purchase bills (`BILL-YYYY-XXXX`), vendor payments, and AR/AP aging.
* **Ledger-Backed Financial Reports:** Trial Balance, Profit & Loss, Balance Sheet, General Ledger, Cash/Bank Activity, and CSV export.
* **Local-First Integrity & Backups:** Embedded SQLite (WAL mode, `PRAGMA foreign_keys = ON`), atomic `VACUUM INTO` backups, integrity-checked safe restore with pre-restore safety snapshots, audit log, and global transaction search.
* **Built-In Product Demo:** Click **Load Sample Demo Company** on first launch to explore reconciled accounting records clearly labeled as `[Demo Data]`. See [Product Demo & Sample Data Guide](docs/demo-and-screenshots.md).

## Tech Stack
* **Desktop Shell:** [Tauri 2](https://tauri.app/)
* **Native Backend / Domain Engine:** Rust (Double-entry accounting, exact decimal money, SQLite / SQLx, Serde)
* **User Interface:** React, TypeScript, Vite, Tailwind CSS v4, shadcn/ui, Lucide Icons

## Installing Release Builds
Download installers for Windows, macOS, or Linux from GitHub Releases and verify them against the published `SHA256SUMS.txt` file (see [Installation, Checksums & Upgrades](docs/installation-and-upgrades.md)).

## Building From Source

### Prerequisites
* [Node.js](https://nodejs.org/) (v20+ recommended)
* [pnpm](https://pnpm.io/) (`npm install -g pnpm`)
* [Rust](https://rustup.rs/) (stable toolchain via `rustup`)
* **Windows:** Visual Studio 2022 Build Tools with the **Desktop development with C++** workload + WebView2 Runtime
* **macOS:** Xcode Command Line Tools
* **Linux:** `libwebkit2gtk-4.1-dev`, `build-essential`, `libssl-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`

### Development Commands
```bash
# 1. Install frontend dependencies
cd apps/desktop
pnpm install --frozen-lockfile

# 2. Launch the Tauri desktop app locally (frontend + Rust IPC)
pnpm tauri dev

# 3. Build a release desktop installer
pnpm tauri build
```

## Running Tests & Lints Locally
```bash
# Rust formatting, strict Clippy lints, unit tests, and SQLite integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Frontend typecheck, Vitest UI tests, and production bundle
cd apps/desktop
pnpm lint
pnpm test
pnpm build
```

## Documentation & Policies
* [Architecture & CSV Export](docs/architecture.md)
* [Accounting Model](docs/accounting-model.md)
* [Accounting Policy Decisions (ADR 0001)](docs/decisions/0001-accounting-decisions.md)
* [Database Schema](docs/database-schema.md)
* [Backup, Restore & Known Limitations](docs/backup-and-recovery.md)
* [Installation, Checksums & Upgrades](docs/installation-and-upgrades.md)
* [Product Demo & Sample Data Guide](docs/demo-and-screenshots.md)
* [License & Dependency Compatibility](docs/license-and-dependencies.md)
* [Versioning & Release Policy](docs/versioning-and-releases.md)
* [Changelog](CHANGELOG.md)
* [Contributing Guidelines](CONTRIBUTING.md)
* [Code of Conduct](CODE_OF_CONDUCT.md)
* [Security Policy](SECURITY.md)

## License
Dual-licensed under either the **MIT License** ([LICENSE-MIT](LICENSE-MIT)) or **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE)), at your option. See [LICENSE](LICENSE).
