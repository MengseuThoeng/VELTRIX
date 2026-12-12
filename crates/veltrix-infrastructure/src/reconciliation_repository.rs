use chrono::Utc;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciliationRow {
    pub id: String,
    pub account_id: String,
    pub statement_date: String,
    pub ending_balance_minor: i64,
    pub status: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciliationLineRow {
    pub journal_line_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub memo: String,
    /// Signed minor units from the account's perspective (debit − credit).
    pub amount_minor: i64,
    pub cleared: bool,
}

fn map_err(err: sqlx::Error) -> VeltrixError {
    if let sqlx::Error::Database(db) = &err {
        let msg = db.message();
        if msg.contains("UNIQUE constraint failed") {
            return VeltrixError::Conflict(
                "This account already has a reconciliation in progress, or the line is already cleared"
                    .into(),
            );
        }
        if msg.contains("cannot be modified") || msg.contains("cannot be deleted") {
            return VeltrixError::InvalidStateTransition(msg.to_string());
        }
    }
    VeltrixError::Database(err.to_string())
}

fn map_row(row: &sqlx::sqlite::SqliteRow) -> Result<ReconciliationRow, VeltrixError> {
    Ok(ReconciliationRow {
        id: row.try_get("id").map_err(map_err)?,
        account_id: row.try_get("account_id").map_err(map_err)?,
        statement_date: row.try_get("statement_date").map_err(map_err)?,
        ending_balance_minor: row
            .try_get("statement_ending_balance_minor")
            .map_err(map_err)?,
        status: row.try_get("status").map_err(map_err)?,
        completed_at: row.try_get("completed_at").map_err(map_err)?,
    })
}

const COLUMNS: &str =
    "id, account_id, statement_date, statement_ending_balance_minor, status, completed_at";

pub struct ReconciliationRepository;

impl ReconciliationRepository {
    pub async fn create(
        pool: &SqlitePool,
        company_id: Uuid,
        account_id: Uuid,
        statement_date: &str,
        ending_balance_minor: i64,
    ) -> Result<ReconciliationRow, VeltrixError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO bank_reconciliations
                (id, company_id, account_id, statement_date, statement_ending_balance_minor,
                 status, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, 'draft', ?6, ?6)
            "#,
        )
        .bind(&id)
        .bind(company_id.to_string())
        .bind(account_id.to_string())
        .bind(statement_date)
        .bind(ending_balance_minor)
        .bind(&now)
        .execute(pool)
        .await
        .map_err(map_err)?;
        Self::get(pool, company_id, &id).await
    }

    pub async fn get(
        pool: &SqlitePool,
        company_id: Uuid,
        id: &str,
    ) -> Result<ReconciliationRow, VeltrixError> {
        let row = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM bank_reconciliations WHERE id = ?1 AND company_id = ?2"
        ))
        .bind(id)
        .bind(company_id.to_string())
        .fetch_optional(pool)
        .await
        .map_err(map_err)?
        .ok_or_else(|| VeltrixError::NotFound("Reconciliation not found".into()))?;
        map_row(&row)
    }

    pub async fn list(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<ReconciliationRow>, VeltrixError> {
        let rows = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM bank_reconciliations WHERE company_id = ?1 \
             ORDER BY statement_date DESC, created_at DESC"
        ))
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_err)?;
        rows.iter().map(map_row).collect()
    }

    pub async fn delete_draft(
        pool: &SqlitePool,
        company_id: Uuid,
        id: &str,
    ) -> Result<(), VeltrixError> {
        let rec = Self::get(pool, company_id, id).await?;
        if rec.status != "draft" {
            return Err(VeltrixError::InvalidStateTransition(
                "Only in-progress reconciliations can be discarded".into(),
            ));
        }
        sqlx::query("DELETE FROM bank_reconciliations WHERE id = ?1 AND company_id = ?2")
            .bind(id)
            .bind(company_id.to_string())
            .execute(pool)
            .await
            .map_err(map_err)?;
        Ok(())
    }

    /// Ledger lines of `account_id` dated on or before `up_to` that are either
    /// not cleared anywhere yet, or cleared by reconciliation `rec_id`.
    /// For a completed reconciliation only its own cleared lines are returned.
    pub async fn lines_for(
        pool: &SqlitePool,
        company_id: Uuid,
        rec: &ReconciliationRow,
    ) -> Result<Vec<ReconciliationLineRow>, VeltrixError> {
        let completed = rec.status == "completed";
        let rows = sqlx::query(
            r#"
            SELECT l.id AS line_id, e.entry_number, e.entry_date,
                   COALESCE(NULLIF(l.description, ''), e.memo) AS memo,
                   l.debit_minor - l.credit_minor AS amount_minor,
                   (c.reconciliation_id = ?3) AS cleared_here
            FROM journal_lines l
            INNER JOIN journal_entries e ON e.id = l.journal_entry_id
            LEFT JOIN reconciliation_cleared_lines c ON c.journal_line_id = l.id
            WHERE e.company_id = ?1
              AND l.account_id = ?2
              AND e.status IN ('posted', 'reversed')
              AND e.entry_date <= ?4
              AND (
                    c.journal_line_id IS NULL AND ?5 = 0
                    OR c.reconciliation_id = ?3
              )
            ORDER BY e.entry_date ASC, e.entry_number ASC, l.line_number ASC
            "#,
        )
        .bind(company_id.to_string())
        .bind(&rec.account_id)
        .bind(&rec.id)
        .bind(&rec.statement_date)
        .bind(i64::from(completed))
        .fetch_all(pool)
        .await
        .map_err(map_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let cleared: Option<i64> = row.try_get("cleared_here").map_err(map_err)?;
            out.push(ReconciliationLineRow {
                journal_line_id: row.try_get("line_id").map_err(map_err)?,
                entry_number: row.try_get("entry_number").map_err(map_err)?,
                entry_date: row.try_get("entry_date").map_err(map_err)?,
                memo: row.try_get("memo").map_err(map_err)?,
                amount_minor: row.try_get("amount_minor").map_err(map_err)?,
                cleared: cleared == Some(1),
            });
        }
        Ok(out)
    }

    /// Net amount of every line cleared by earlier completed reconciliations of
    /// this account (the reconciled opening balance).
    pub async fn prior_cleared_total(
        pool: &SqlitePool,
        company_id: Uuid,
        rec: &ReconciliationRow,
    ) -> Result<i64, VeltrixError> {
        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(l.debit_minor - l.credit_minor), 0)
            FROM reconciliation_cleared_lines c
            INNER JOIN bank_reconciliations r ON r.id = c.reconciliation_id
            INNER JOIN journal_lines l ON l.id = c.journal_line_id
            WHERE r.company_id = ?1 AND r.account_id = ?2
              AND r.status = 'completed' AND r.id != ?3
            "#,
        )
        .bind(company_id.to_string())
        .bind(&rec.account_id)
        .bind(&rec.id)
        .fetch_one(pool)
        .await
        .map_err(map_err)?;
        Ok(total)
    }

    /// Marks or unmarks a line. Only lines that are eligible for this
    /// reconciliation (same account, posted, on/before the statement date) are
    /// accepted.
    pub async fn set_cleared(
        pool: &SqlitePool,
        company_id: Uuid,
        rec: &ReconciliationRow,
        journal_line_id: &str,
        cleared: bool,
    ) -> Result<(), VeltrixError> {
        if rec.status != "draft" {
            return Err(VeltrixError::InvalidStateTransition(
                "Completed reconciliations cannot be modified".into(),
            ));
        }
        if cleared {
            let eligible: i64 = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM journal_lines l
                INNER JOIN journal_entries e ON e.id = l.journal_entry_id
                WHERE l.id = ?1 AND e.company_id = ?2 AND l.account_id = ?3
                  AND e.status IN ('posted', 'reversed') AND e.entry_date <= ?4
                "#,
            )
            .bind(journal_line_id)
            .bind(company_id.to_string())
            .bind(&rec.account_id)
            .bind(&rec.statement_date)
            .fetch_one(pool)
            .await
            .map_err(map_err)?;
            if eligible == 0 {
                return Err(VeltrixError::Validation(
                    "That ledger line is not eligible for this reconciliation".into(),
                ));
            }
            sqlx::query(
                "INSERT OR IGNORE INTO reconciliation_cleared_lines (reconciliation_id, journal_line_id) \
                 VALUES (?1, ?2)",
            )
            .bind(&rec.id)
            .bind(journal_line_id)
            .execute(pool)
            .await
            .map_err(map_err)?;
            // INSERT OR IGNORE hides a line cleared by a *different* reconciliation.
            let owner: Option<String> = sqlx::query_scalar(
                "SELECT reconciliation_id FROM reconciliation_cleared_lines WHERE journal_line_id = ?1",
            )
            .bind(journal_line_id)
            .fetch_optional(pool)
            .await
            .map_err(map_err)?;
            if owner.as_deref() != Some(rec.id.as_str()) {
                return Err(VeltrixError::Conflict(
                    "That ledger line was already cleared by another reconciliation".into(),
                ));
            }
        } else {
            sqlx::query(
                "DELETE FROM reconciliation_cleared_lines WHERE reconciliation_id = ?1 AND journal_line_id = ?2",
            )
            .bind(&rec.id)
            .bind(journal_line_id)
            .execute(pool)
            .await
            .map_err(map_err)?;
        }
        Ok(())
    }

    pub async fn complete(
        pool: &SqlitePool,
        company_id: Uuid,
        rec: &ReconciliationRow,
        summary: &str,
    ) -> Result<(), VeltrixError> {
        let now = Utc::now().to_rfc3339();
        let mut tx = pool.begin().await.map_err(map_err)?;
        let res = sqlx::query(
            "UPDATE bank_reconciliations SET status = 'completed', completed_at = ?1, updated_at = ?1 \
             WHERE id = ?2 AND company_id = ?3 AND status = 'draft'",
        )
        .bind(&now)
        .bind(&rec.id)
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_err)?;
        if res.rows_affected() == 0 {
            return Err(VeltrixError::InvalidStateTransition(
                "Reconciliation is not in progress".into(),
            ));
        }
        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, 'bank_reconciliation.completed', 'bank_reconciliation', ?3, ?4, ?5)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(&rec.id)
        .bind(summary)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(map_err)?;
        tx.commit().await.map_err(map_err)?;
        Ok(())
    }
}
