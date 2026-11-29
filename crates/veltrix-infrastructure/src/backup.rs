use chrono::Utc;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use tokio::sync::RwLock;
use uuid::Uuid;
use veltrix_shared::VeltrixError;

use crate::database::{create_sqlite_pool, run_migrations};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFileInfo {
    pub file_name: String,
    pub full_path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseDiagnostics {
    pub database_path: String,
    pub backups_dir: String,
    pub database_size_bytes: u64,
    pub applied_migrations_count: i64,
    pub integrity_status: String,
}

fn map_err(err: impl std::fmt::Display) -> VeltrixError {
    VeltrixError::Database(err.to_string())
}

/// Validates that `candidate_path` is a readable, uncorrupted SQLite database
/// containing VELTRIX schema migrations and core tables.
async fn verify_backup_file(candidate_path: &Path) -> Result<(), VeltrixError> {
    if !candidate_path.exists() || !candidate_path.is_file() {
        return Err(VeltrixError::NotFound(format!(
            "Backup file does not exist: {}",
            candidate_path.display()
        )));
    }
    let meta = std::fs::metadata(candidate_path).map_err(map_err)?;
    if meta.len() < 1024 {
        return Err(VeltrixError::Validation(
            "Backup file is empty or too small to be a valid SQLite database".to_string(),
        ));
    }

    let ro_opts = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(candidate_path)
        .read_only(true)
        .foreign_keys(true);
    let check_pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(ro_opts)
        .await
        .map_err(|_| {
            VeltrixError::Validation("Backup file is not a valid SQLite database".to_string())
        })?;

    let integrity_res: Result<String, _> = sqlx::query_scalar("PRAGMA integrity_check;")
        .fetch_one(&check_pool)
        .await;

    let migrations_res: Result<i64, _> =
        sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1;")
            .fetch_one(&check_pool)
            .await;

    let companies_res: Result<i64, _> = sqlx::query_scalar("SELECT COUNT(*) FROM companies;")
        .fetch_one(&check_pool)
        .await;

    check_pool.close().await;

    let integrity = integrity_res.map_err(|e| {
        VeltrixError::Validation(format!("Backup file failed SQLite integrity check: {e}"))
    })?;
    if integrity.to_lowercase() != "ok" {
        return Err(VeltrixError::Validation(format!(
            "Backup database is corrupted: {integrity}"
        )));
    }

    let mig_count = migrations_res.map_err(|_| {
        VeltrixError::Validation(
            "Backup file is missing VELTRIX schema migration history".to_string(),
        )
    })?;
    if mig_count < 1 {
        return Err(VeltrixError::Validation(
            "Backup file has no applied VELTRIX migrations".to_string(),
        ));
    }

    companies_res.map_err(|_| {
        VeltrixError::Validation("Backup file is missing required VELTRIX tables".to_string())
    })?;

    Ok(())
}

pub struct BackupManager;

impl BackupManager {
    /// Creates an atomic, self-contained SQLite backup snapshot using `VACUUM INTO`
    /// and verifies its integrity before moving it to its final destination.
    pub async fn create_backup(
        pool: &SqlitePool,
        destination_path: &Path,
    ) -> Result<BackupFileInfo, VeltrixError> {
        if let Some(parent) = destination_path.parent() {
            std::fs::create_dir_all(parent).map_err(map_err)?;
        }

        let tmp_path = destination_path.with_extension(format!("tmp.{}", Uuid::new_v4()));
        if tmp_path.exists() {
            let _ = std::fs::remove_file(&tmp_path);
        }

        let tmp_str = tmp_path.to_string_lossy().to_string();
        sqlx::query("VACUUM INTO ?1")
            .bind(&tmp_str)
            .execute(pool)
            .await
            .map_err(|e| VeltrixError::Database(format!("Backup snapshot failed: {e}")))?;

        if let Err(e) = verify_backup_file(&tmp_path).await {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e);
        }

        if destination_path.exists() {
            std::fs::remove_file(destination_path).map_err(map_err)?;
        }
        std::fs::rename(&tmp_path, destination_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            VeltrixError::Database(format!("Failed to finalize backup file: {e}"))
        })?;

        let meta = std::fs::metadata(destination_path).map_err(map_err)?;
        let file_name = destination_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "backup.db".to_string());

        Ok(BackupFileInfo {
            file_name,
            full_path: destination_path.to_string_lossy().to_string(),
            size_bytes: meta.len(),
            created_at: Utc::now().to_rfc3339(),
        })
    }

    pub fn list_backups(backups_dir: &Path) -> Result<Vec<BackupFileInfo>, VeltrixError> {
        if !backups_dir.exists() {
            return Ok(Vec::new());
        }

        let mut list = Vec::new();
        for entry in std::fs::read_dir(backups_dir).map_err(map_err)? {
            let entry = entry.map_err(map_err)?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("db") {
                let meta = entry.metadata().map_err(map_err)?;
                let modified = meta
                    .modified()
                    .ok()
                    .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
                    .unwrap_or_default();
                list.push(BackupFileInfo {
                    file_name: entry.file_name().to_string_lossy().to_string(),
                    full_path: path.to_string_lossy().to_string(),
                    size_bytes: meta.len(),
                    created_at: modified,
                });
            }
        }
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(list)
    }

    /// Safely restores `backup_path` into `active_db_path`, swapping the live `RwLock<SqlitePool>`.
    /// If validation or staging fails, the original active database remains completely intact.
    pub async fn restore_backup(
        pool_lock: &RwLock<SqlitePool>,
        active_db_path: &Path,
        backup_path: &Path,
    ) -> Result<(), VeltrixError> {
        // 1. Verify candidate backup BEFORE touching the live database
        verify_backup_file(backup_path).await?;

        let parent_dir = active_db_path
            .parent()
            .ok_or_else(|| VeltrixError::Database("Invalid active database path".into()))?;
        std::fs::create_dir_all(parent_dir).map_err(map_err)?;

        // 2. Stage copy and run any pending schema migrations safely on the staged file
        let staged_path = parent_dir.join(format!("veltrix.restore.staged.{}.db", Uuid::new_v4()));
        std::fs::copy(backup_path, &staged_path)
            .map_err(|e| VeltrixError::Database(format!("Failed to stage backup file: {e}")))?;

        let staged_url = format!("sqlite://{}", staged_path.display());
        let staged_pool = match create_sqlite_pool(&staged_url).await {
            Ok(p) => p,
            Err(e) => {
                let _ = std::fs::remove_file(&staged_path);
                return Err(e);
            }
        };

        if let Err(e) = run_migrations(&staged_pool).await {
            staged_pool.close().await;
            let _ = std::fs::remove_file(&staged_path);
            return Err(VeltrixError::Database(format!(
                "Backup schema upgrade failed; original data preserved: {e}"
            )));
        }
        staged_pool.close().await;

        // Remove any WAL/SHM created on staged file before swap
        let _ = std::fs::remove_file(format!("{}-wal", staged_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", staged_path.display()));

        // 3. Acquire write lock on active pool, take safety snapshot, close pool, swap atomically
        let mut pool_guard = pool_lock.write().await;

        let safety_backup = parent_dir.join("veltrix.pre-restore.safety.db");
        if active_db_path.exists() {
            let _ = Self::create_backup(&pool_guard, &safety_backup).await;
        }

        // Close old pool so Windows releases file locks on veltrix.db / -wal / -shm
        pool_guard.close().await;

        let _ = std::fs::remove_file(format!("{}-wal", active_db_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", active_db_path.display()));

        if active_db_path.exists() {
            if let Err(e) = std::fs::remove_file(active_db_path) {
                let _ = std::fs::remove_file(&staged_path);
                let active_url = format!("sqlite://{}", active_db_path.display());
                if let Ok(reopened) = create_sqlite_pool(&active_url).await {
                    *pool_guard = reopened;
                }
                return Err(VeltrixError::Database(format!(
                    "Could not replace active database: {e}"
                )));
            }
        }

        if let Err(e) = std::fs::rename(&staged_path, active_db_path) {
            // Rollback from safety backup if rename failed
            if safety_backup.exists() {
                let _ = std::fs::copy(&safety_backup, active_db_path);
            }
            let _ = std::fs::remove_file(&staged_path);
            let active_url = format!("sqlite://{}", active_db_path.display());
            if let Ok(reopened) = create_sqlite_pool(&active_url).await {
                *pool_guard = reopened;
            }
            return Err(VeltrixError::Database(format!(
                "Restore file replacement failed; original restored: {e}"
            )));
        }

        let active_url = format!("sqlite://{}", active_db_path.display());
        let new_pool = create_sqlite_pool(&active_url).await?;
        *pool_guard = new_pool;

        Ok(())
    }

    pub async fn get_diagnostics(
        pool: &SqlitePool,
        active_db_path: &Path,
        backups_dir: &Path,
    ) -> Result<DatabaseDiagnostics, VeltrixError> {
        let size_bytes = std::fs::metadata(active_db_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let applied_migrations_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1;")
                .fetch_one(pool)
                .await
                .map_err(map_err)?;
        let integrity_status: String = sqlx::query_scalar("PRAGMA quick_check;")
            .fetch_one(pool)
            .await
            .map_err(map_err)?;

        Ok(DatabaseDiagnostics {
            database_path: active_db_path.to_string_lossy().to_string(),
            backups_dir: backups_dir.to_string_lossy().to_string(),
            database_size_bytes: size_bytes,
            applied_migrations_count,
            integrity_status,
        })
    }
}

pub fn default_backup_filename() -> PathBuf {
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    PathBuf::from(format!("veltrix-backup-{stamp}.db"))
}
