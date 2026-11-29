# License & Dependency Compatibility Review

## Project License
VELTRIX Desktop and all workspace crates are dual-licensed under **`MIT OR Apache-2.0`**.
* [LICENSE](../LICENSE)
* [LICENSE-MIT](../LICENSE-MIT)
* [LICENSE-APACHE](../LICENSE-APACHE)

## Dependency Audit Summary
Audited on 2026-11-29 against `Cargo.lock` (via `cargo metadata --format-version 1 --offline --filter-platform x86_64-pc-windows-msvc`) and `apps/desktop/node_modules`.

### Rust Workspace (344 resolved packages)
* **Copyleft check:** Zero `GPL`, `AGPL`, `SSPL`, or `BUSL` crates.
* **Primary licenses:** `MIT`, `Apache-2.0`, `MIT OR Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unlicense`, `0BSD`, `CC0-1.0`, `Zlib`, `BSL-1.0`, `Unicode-3.0`.
* **Weak file-level copyleft (`MPL-2.0`, 5 crates):** `cssparser@0.37.0`, `cssparser-macros@0.7.1`, `dtoa-short@0.3.5`, `option-ext@0.2.0`, `selectors@0.38.0` (pulled transitively via Tauri UI dependencies). File-level `MPL-2.0` is compatible with binary distribution under `MIT OR Apache-2.0` provided any modifications to those MPL files remain under MPL-2.0.
* **Workspace crate alignment:** Added `license.workspace = true` to `apps/desktop/src-tauri/Cargo.toml` so all 5 workspace members declare `MIT OR Apache-2.0`.

### Frontend (`apps/desktop`, 104 resolved packages)
* **Copyleft check:** Zero `GPL`, `AGPL`, `SSPL`, `BUSL`, or unspecified-license packages.
* **Primary licenses:** `MIT` (82), `Apache-2.0` (8), `MIT OR Apache-2.0` (3), `ISC` (3), `BSD-2-Clause` (2), `BSD-3-Clause` (2), `BlueOak-1.0.0` (2).
* **Weak file-level copyleft (`MPL-2.0`, 2 build-tool packages):** `lightningcss@1.33.0` and `lightningcss-win32-x64-msvc@1.33.0` (used strictly at Tailwind CSS v4 build time).

## Re-Running the Audit
```bash
cargo metadata --format-version 1 --locked
```
And inside `apps/desktop`:
```bash
pnpm licenses list
```
