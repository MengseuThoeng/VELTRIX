# Backup, Restore & Data Integrity

## How Backups Work
VELTRIX stores all company data locally inside a single SQLite database (`veltrix.db` in your OS application data directory).

1. **Atomic Snapshots (`VACUUM INTO`):**
   * Triggering **Create Backup Snapshot** in *Settings & Backup* runs SQLite `VACUUM INTO` into a temporary `.tmp` file.
   * This captures all committed WAL frames into a self-contained, single-file `.db` archive without locking readers.
   * Before finalizing, VELTRIX runs `PRAGMA integrity_check` and verifies `_sqlx_migrations` and `companies` readability.

2. **Safe Restore Workflow:**
   * Before replacing `veltrix.db`, VELTRIX verifies that the candidate backup passes `PRAGMA integrity_check == 'ok'` and contains valid VELTRIX schema migration history.
   * If a backup is corrupted, truncated, or missing VELTRIX tables, **restore is aborted immediately and your live database is untouched.**
   * Prior to swapping files, VELTRIX creates an automatic safety snapshot (`veltrix.pre-restore.safety.db`), stages and runs any pending forward schema migrations on the restored file, closes the active pool cleanly, swaps the file atomically, and re-enables `PRAGMA foreign_keys = ON`.

## Known Limitations (Security & Encryption)
* **Local Encryption at Rest:** The current SQLite storage uses standard unencrypted SQLite (WAL mode). Users who require encrypted-at-rest protection on disk should store their OS user profile on an encrypted volume (e.g., Windows BitLocker, macOS FileVault, or Linux LUKS) until SQLCipher integration is added in a future hardening release.
* **Single-Writer Local Workspace:** VELTRIX Desktop is designed for single-machine local operation and does not currently perform multi-user network file locking over SMB/NFS shares.
