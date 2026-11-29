use sqlx::{Row, SqlitePool};
use uuid::Uuid;
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEventRow {
    pub id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionSearchHit {
    pub kind: String,
    pub id: String,
    pub reference_number: String,
    pub date: String,
    pub status: String,
    pub summary: String,
}

fn map_err(err: sqlx::Error) -> VeltrixError {
    VeltrixError::Database(err.to_string())
}

pub struct AuditRepository;

impl AuditRepository {
    pub async fn list_recent(
        pool: &SqlitePool,
        company_id: Uuid,
        limit: i64,
    ) -> Result<Vec<AuditEventRow>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, event_type, entity_type, entity_id, summary, created_at
            FROM audit_events
            WHERE company_id = ?1
            ORDER BY created_at DESC
            LIMIT ?2
            "#,
        )
        .bind(company_id.to_string())
        .bind(limit.clamp(1, 500))
        .fetch_all(pool)
        .await
        .map_err(map_err)?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            list.push(AuditEventRow {
                id: row.try_get("id").map_err(map_err)?,
                event_type: row.try_get("event_type").map_err(map_err)?,
                entity_type: row.try_get("entity_type").map_err(map_err)?,
                entity_id: row.try_get("entity_id").map_err(map_err)?,
                summary: row.try_get("summary").map_err(map_err)?,
                created_at: row.try_get("created_at").map_err(map_err)?,
            });
        }
        Ok(list)
    }

    pub async fn search_transactions(
        pool: &SqlitePool,
        company_id: Uuid,
        query: &str,
    ) -> Result<Vec<TransactionSearchHit>, VeltrixError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let pattern = format!("%{q}%");
        let comp_s = company_id.to_string();

        let rows = sqlx::query(
            r#"
            SELECT 'journal_entry' AS kind, id, entry_number AS ref_num, entry_date AS dt, status, memo AS summary
            FROM journal_entries
            WHERE company_id = ?1 AND (entry_number LIKE ?2 OR memo LIKE ?2 OR entry_date LIKE ?2)
            UNION ALL
            SELECT 'sales_invoice' AS kind, id, invoice_number AS ref_num, issue_date AS dt, status, COALESCE(notes, invoice_number) AS summary
            FROM sales_invoices
            WHERE company_id = ?1 AND (invoice_number LIKE ?2 OR COALESCE(notes, '') LIKE ?2 OR issue_date LIKE ?2)
            UNION ALL
            SELECT 'purchase_bill' AS kind, id, bill_number AS ref_num, bill_date AS dt, status, COALESCE(vendor_reference, bill_number) AS summary
            FROM purchase_bills
            WHERE company_id = ?1 AND (bill_number LIKE ?2 OR COALESCE(vendor_reference, '') LIKE ?2 OR COALESCE(notes, '') LIKE ?2 OR bill_date LIKE ?2)
            ORDER BY dt DESC
            LIMIT 50
            "#,
        )
        .bind(&comp_s)
        .bind(&pattern)
        .fetch_all(pool)
        .await
        .map_err(map_err)?;

        let mut hits = Vec::with_capacity(rows.len());
        for row in rows {
            hits.push(TransactionSearchHit {
                kind: row.try_get("kind").map_err(map_err)?,
                id: row.try_get("id").map_err(map_err)?,
                reference_number: row.try_get("ref_num").map_err(map_err)?,
                date: row.try_get("dt").map_err(map_err)?,
                status: row.try_get("status").map_err(map_err)?,
                summary: row.try_get("summary").map_err(map_err)?,
            });
        }
        Ok(hits)
    }
}
