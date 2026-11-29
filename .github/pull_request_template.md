## Summary
Describe what changed and which roadmap phase or issue this PR addresses.

## Accounting & Integrity Checklist
- [ ] Monetary amounts use `Decimal` / integer minor units (`Money`) — no `f32`/`f64`.
- [ ] All accounting calculations and validation remain in `veltrix-domain` / `veltrix-application` (not React).
- [ ] Posted records and closed periods remain immutable (`PRAGMA foreign_keys = ON` preserved).
- [ ] Tests added or updated for both happy paths and failure cases.

## Local Verification
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cd apps/desktop && pnpm lint && pnpm test && pnpm build`
