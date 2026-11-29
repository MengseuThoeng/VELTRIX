# Contributing to VELTRIX

Thank you for helping improve **VELTRIX Desktop**.

> **Core rule:** Accurate accounting first. Never sacrifice double-entry correctness, exact decimal money handling, or auditability for convenience.

## Reporting Bugs & Suggesting Features
* Please search existing issues before opening a new one.
* Use the structured issue forms in `.github/ISSUE_TEMPLATE/`:
  * **Bug Report** for defects, ledger discrepancies, UI regressions, or migration failures.
  * **Feature Request** for accounting workflows, reports, or UX improvements.
* Never post sensitive personal financial files or real databases to public issues. Reproduce with synthetic demo data whenever possible.
* For security vulnerabilities, **do not** open a public issue — follow [SECURITY.md](SECURITY.md).

## Feedback & Issue Triage Policy
1. **Priority P0 (Critical):** Data loss, backup/restore corruption, ledger imbalance, or security vulnerabilities.
2. **Priority P1 (High):** Broken core workflows (posting, payments, period locks, reports reconciliation, migrations).
3. **Priority P2 (Normal):** UI polish, ergonomics, search/filter enhancements, non-critical bugs.
4. **Future Scope:** Modules listed under *Future modules* in [roadmap.md](roadmap.md) (inventory, payroll, multi-currency, plugins, encrypted sync) are queued only after the accounting MVP remains verified and stable.

## Local Development Setup
See [README.md](README.md) for prerequisites (Node.js 20+, pnpm 10+, Rust stable toolchain, and OS native WebView/C++ dependencies).

### Running Tests Locally
Before submitting any pull request, all workspace checks must pass locally:

```bash
# Rust format, strict Clippy lints, unit tests, and SQLite integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Frontend typecheck, Vitest UI tests, and production bundle
cd apps/desktop
pnpm install --frozen-lockfile
pnpm lint
pnpm test
pnpm build
```

## Coding & Architecture Rules
* **Money:** Never use `f32` or `f64` for monetary quantities, taxes, totals, or balances. Use `rust_decimal::Decimal` and `Money` (`i64` minor units) from `crates/veltrix-shared`.
* **Domain Boundaries:** Keep accounting validation and totals calculation inside `crates/veltrix-domain` and `crates/veltrix-application` — never in React components.
* **Immutability:** Posted journal entries, posted invoices, posted bills, and closed fiscal periods must remain immutable. Corrections go through reversal workflows.
* **Database Integrity:** Never disable `PRAGMA foreign_keys = ON`. Multi-line postings and payment allocations must execute inside atomic database transactions.
* **License:** By submitting a contribution, you agree that it is dual-licensed under `MIT OR Apache-2.0` per [LICENSE](LICENSE).
