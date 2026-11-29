# Versioning & Release Policy

## Semantic Versioning
VELTRIX follows **Semantic Versioning (`MAJOR.MINOR.PATCH`)**:
* **`0.1.x` (Pre-1.0 MVP):** Rapid stability and usability improvements; SQLite schema upgrades are always forward-migrated automatically via embedded SQLx migrations.
* **`PATCH` (`x.y.Z`):** Bug fixes, security patches, dependency updates, and documentation fixes with zero breaking schema or IPC changes.
* **`MINOR` (`x.Y.0`):** New accounting reports, UX features, or backward-compatible schema additions.
* **`MAJOR` (`X.0.0`):** Breaking application workflows or major platform upgrades with documented migration instructions.

## Release Checklist
1. Ensure CI passes on `main` (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `pnpm lint`, `pnpm test`, `pnpm build`).
2. Bump the version in:
   * `Cargo.toml` (`[workspace.package].version`)
   * `apps/desktop/package.json` (`"version"`)
   * `apps/desktop/src-tauri/Cargo.toml` (`version`)
   * `apps/desktop/src-tauri/tauri.conf.json` (`"version"`)
3. Move changes from `[Unreleased]` into a dated release heading in `CHANGELOG.md`.
4. Tag the release commit as `vX.Y.Z` and push the tag to trigger `.github/workflows/release.yml`, which builds platform installers and publishes `SHA256SUMS.txt`.
