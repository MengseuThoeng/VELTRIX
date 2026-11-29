# Security Policy

## Supported Versions
Only the latest `0.1.x` release line receives security fixes during the initial public release cycle.

| Version | Supported |
| ------- | --------- |
| `0.1.x` | Yes       |

## Reporting a Vulnerability
If you discover a security vulnerability in **VELTRIX Desktop** (for example: path traversal in backup/restore, SQL injection, arbitrary command execution via Tauri IPC capabilities, or memory/integer safety bugs):

1. **Do not open a public GitHub issue.**
2. Report privately through **GitHub Security Advisories** ("Report a vulnerability" in the repository's Security tab), or contact the repository maintainers directly with reproduction details.
3. Include:
   * Affected version, operating system, and commit hash if built from source.
   * Step-by-step reproduction instructions (using synthetic/demo data only).
   * Potential impact on local database integrity, filesystem access, or Tauri IPC permissions.

## Known Security Boundaries (v0.1.0)
* **Local SQLite Storage (Unencrypted at Rest):** Company data in `veltrix.db` and `.db` backup snapshots is stored locally using standard unencrypted SQLite (WAL mode). Users requiring encryption at rest should store OS user profiles and backup folders on an encrypted filesystem (BitLocker, FileVault, or LUKS).
* **Tauri Desktop Threat Model:** VELTRIX runs locally with offline SQLite storage and no cloud sync or telemetry endpoints. External links are restricted via `tauri-plugin-opener`.
* **No Warranty:** See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
