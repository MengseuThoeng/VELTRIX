use chrono::Utc;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringTemplateRow {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub party_id: String,
    pub frequency: String,
    pub next_run_date: String,
    pub end_date: Option<String>,
    pub due_days: i64,
    pub payload_json: String,
    pub is_active: bool,
    pub last_generated_on: Option<String>,
}

fn map_err(err: sqlx::Error) -> VeltrixError {
    VeltrixError::Database(err.to_string())
}

const COLUMNS: &str = "id, kind, name, party_id, frequency, next_run_date, end_date, due_days, \
                       payload_json, is_active, last_generated_on";

fn map_row(row: &sqlx::sqlite::SqliteRow) -> Result<RecurringTemplateRow, VeltrixError> {
    Ok(RecurringTemplateRow {
        id: row.try_get("id").map_err(map_err)?,
        kind: row.try_get("kind").map_err(map_err)?,
        name: row.try_get("name").map_err(map_err)?,
        party_id: row.try_get("party_id").map_err(map_err)?,
        frequency: row.try_get("frequency").map_err(map_err)?,
        next_run_date: row.try_get("next_run_date").map_err(map_err)?,
        end_date: row.try_get("end_date").map_err(map_err)?,
        due_days: row.try_get("due_days").map_err(map_err)?,
        payload_json: row.try_get("payload_json").map_err(map_err)?,
        is_active: row.try_get::<i64, _>("is_active").map_err(map_err)? == 1,
        last_generated_on: row.try_get("last_generated_on").map_err(map_err)?,
    })
}

pub struct RecurringRepository;

impl RecurringRepository {
    pub async fn create(
        pool: &SqlitePool,
        company_id: Uuid,
        row: &RecurringTemplateRow,
    ) -> Result<(), VeltrixError> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO recurring_templates
                (id, company_id, kind, name, party_id, frequency, next_run_date, end_date,
                 due_days, payload_json, is_active, last_generated_on, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)
            "#,
        )
        .bind(&row.id)
        .bind(company_id.to_string())
        .bind(&row.kind)
        .bind(&row.name)
        .bind(&row.party_id)
        .bind(&row.frequency)
        .bind(&row.next_run_date)
        .bind(&row.end_date)
        .bind(row.due_days)
        .bind(&row.payload_json)
        .bind(i64::from(row.is_active))
        .bind(&row.last_generated_on)
        .bind(now)
        .execute(pool)
        .await
        .map_err(map_err)?;
        Ok(())
    }

    pub async fn list(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<RecurringTemplateRow>, VeltrixError> {
        let rows = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM recurring_templates WHERE company_id = ?1 \
             ORDER BY next_run_date ASC, name ASC"
        ))
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_err)?;
        rows.iter().map(map_row).collect()
    }

    /// Active templates whose next run date is on or before `today` (YYYY-MM-DD).
    pub async fn list_due(
        pool: &SqlitePool,
        company_id: Uuid,
        today: &str,
    ) -> Result<Vec<RecurringTemplateRow>, VeltrixError> {
        let rows = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM recurring_templates \
             WHERE company_id = ?1 AND is_active = 1 AND next_run_date <= ?2 \
             ORDER BY next_run_date ASC, name ASC"
        ))
        .bind(company_id.to_string())
        .bind(today)
        .fetch_all(pool)
        .await
        .map_err(map_err)?;
        rows.iter().map(map_row).collect()
    }

    pub async fn set_active(
        pool: &SqlitePool,
        company_id: Uuid,
        id: &str,
        active: bool,
    ) -> Result<(), VeltrixError> {
        let res = sqlx::query(
            "UPDATE recurring_templates SET is_active = ?1, updated_at = ?2 \
             WHERE id = ?3 AND company_id = ?4",
        )
        .bind(i64::from(active))
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .bind(company_id.to_string())
        .execute(pool)
        .await
        .map_err(map_err)?;
        if res.rows_affected() == 0 {
            return Err(VeltrixError::NotFound(
                "Recurring template not found".into(),
            ));
        }
        Ok(())
    }

    pub async fn advance(
        pool: &SqlitePool,
        company_id: Uuid,
        id: &str,
        next_run_date: &str,
        generated_on: &str,
        deactivate: bool,
    ) -> Result<(), VeltrixError> {
        sqlx::query(
            "UPDATE recurring_templates SET next_run_date = ?1, last_generated_on = ?2, \
             is_active = CASE WHEN ?3 = 1 THEN 0 ELSE is_active END, updated_at = ?4 \
             WHERE id = ?5 AND company_id = ?6",
        )
        .bind(next_run_date)
        .bind(generated_on)
        .bind(i64::from(deactivate))
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .bind(company_id.to_string())
        .execute(pool)
        .await
        .map_err(map_err)?;
        Ok(())
    }

    pub async fn delete(pool: &SqlitePool, company_id: Uuid, id: &str) -> Result<(), VeltrixError> {
        let res = sqlx::query("DELETE FROM recurring_templates WHERE id = ?1 AND company_id = ?2")
            .bind(id)
            .bind(company_id.to_string())
            .execute(pool)
            .await
            .map_err(map_err)?;
        if res.rows_affected() == 0 {
            return Err(VeltrixError::NotFound(
                "Recurring template not found".into(),
            ));
        }
        Ok(())
    }
}
