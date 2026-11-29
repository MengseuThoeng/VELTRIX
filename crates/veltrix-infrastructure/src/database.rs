use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;
use veltrix_shared::VeltrixError;

/// Creates a SQLite connection pool from a filesystem path with strict foreign-key enforcement and WAL mode.
pub async fn create_sqlite_pool_from_path(db_path: &Path) -> Result<SqlitePool, VeltrixError> {
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .map_err(|e| VeltrixError::Database(format!("Failed to connect to SQLite: {e}")))?;

    Ok(pool)
}

/// Convenience helper to connect to a filesystem SQLite database and apply migrations.
pub async fn initialize_database_at_path(db_path: &Path) -> Result<SqlitePool, VeltrixError> {
    let pool = create_sqlite_pool_from_path(db_path).await?;
    run_migrations(&pool).await?;
    Ok(pool)
}

/// Creates a SQLite connection pool with strict foreign-key enforcement and WAL mode.
pub async fn create_sqlite_pool(database_url: &str) -> Result<SqlitePool, VeltrixError> {
    let options = SqliteConnectOptions::from_str(database_url)
        .map_err(|e| VeltrixError::Database(format!("Invalid SQLite URL: {e}")))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .map_err(|e| VeltrixError::Database(format!("Failed to connect to SQLite: {e}")))?;

    Ok(pool)
}

/// Runs embedded SQLx database migrations reliably.
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), VeltrixError> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|e| VeltrixError::Database(format!("Migration failed: {e}")))?;
    Ok(())
}

/// Convenience helper to connect and apply migrations in one step.
pub async fn initialize_database(database_url: &str) -> Result<SqlitePool, VeltrixError> {
    let pool = create_sqlite_pool(database_url).await?;
    run_migrations(&pool).await?;
    Ok(pool)
}
