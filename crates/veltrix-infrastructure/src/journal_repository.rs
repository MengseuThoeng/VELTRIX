use chrono::{DateTime, Datelike, NaiveDate, Utc};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{Account, AccountType, EntryStatus, JournalEntry, JournalLine, NormalBalance};
use veltrix_shared::{Currency, Money, VeltrixError};

use crate::repositories::{AccountRepository, PeriodRepository};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountBalanceRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub normal_balance: NormalBalance,
    pub debit_total: Money,
    pub credit_total: Money,
    pub net_balance: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralLedgerRow {
    pub entry_id: Uuid,
    pub entry_number: String,
    pub entry_date: NaiveDate,
    pub status: EntryStatus,
    pub memo: String,
    pub line_description: Option<String>,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub debit: Money,
    pub credit: Money,
    pub running_balance: Money,
}

fn map_sqlx_error(err: sqlx::Error) -> VeltrixError {
    if let sqlx::Error::Database(db_err) = &err {
        let msg = db_err.message();
        if msg.contains("UNIQUE constraint failed") {
            return VeltrixError::Conflict(format!("Duplicate record violates uniqueness: {msg}"));
        }
        if msg.contains("FOREIGN KEY constraint failed") {
            return VeltrixError::Validation(
                "Referenced company, entry, or account does not exist".to_string(),
            );
        }
        if msg.contains("cannot be deleted")
            || msg.contains("cannot be silently modified")
            || msg.contains("posted or reversed")
        {
            return VeltrixError::InvalidStateTransition(msg.to_string());
        }
    }
    VeltrixError::Database(err.to_string())
}

fn parse_uuid(value: &str) -> Result<Uuid, VeltrixError> {
    Uuid::parse_str(value).map_err(|e| VeltrixError::Database(format!("Invalid UUID in DB: {e}")))
}

fn parse_utc(value: &str) -> Result<DateTime<Utc>, VeltrixError> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| VeltrixError::Database(format!("Invalid timestamp in DB: {e}")))
}

fn parse_date(value: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|e| VeltrixError::Database(format!("Invalid date in DB: {e}")))
}

pub struct JournalRepository;

impl JournalRepository {
    /// Atomically allocates the next document sequence number inside a transaction.
    pub async fn next_document_number(
        tx: &mut Transaction<'_, Sqlite>,
        company_id: Uuid,
        doc_type: &str,
        prefix: &str,
        year: i32,
        yearly_prefix: bool,
    ) -> Result<String, VeltrixError> {
        let seq_year = if yearly_prefix { year } else { 0 };

        sqlx::query(
            r#"
            INSERT INTO document_sequences (company_id, doc_type, fiscal_year, next_number)
            VALUES (?1, ?2, ?3, 1)
            ON CONFLICT(company_id, doc_type, fiscal_year) DO NOTHING
            "#,
        )
        .bind(company_id.to_string())
        .bind(doc_type)
        .bind(i64::from(seq_year))
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        let current_seq: i64 = sqlx::query_scalar(
            r#"
            SELECT next_number
            FROM document_sequences
            WHERE company_id = ?1 AND doc_type = ?2 AND fiscal_year = ?3
            "#,
        )
        .bind(company_id.to_string())
        .bind(doc_type)
        .bind(i64::from(seq_year))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        sqlx::query(
            r#"
            UPDATE document_sequences
            SET next_number = next_number + 1
            WHERE company_id = ?1 AND doc_type = ?2 AND fiscal_year = ?3
            "#,
        )
        .bind(company_id.to_string())
        .bind(doc_type)
        .bind(i64::from(seq_year))
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        if yearly_prefix {
            Ok(format!("{prefix}-{year}-{current_seq:04}"))
        } else {
            Ok(format!("{prefix}-{current_seq:04}"))
        }
    }

    pub(crate) async fn insert_entry_tx(
        tx: &mut Transaction<'_, Sqlite>,
        entry: &JournalEntry,
    ) -> Result<(), VeltrixError> {
        // Insert as 'draft' first inside the atomic transaction so line-immutability
        // triggers allow inserting lines, then transition to final status ('posted' etc.).
        sqlx::query(
            r#"
            INSERT INTO journal_entries (
                id, company_id, entry_number, entry_date, status, currency, memo,
                source_type, source_id, reversal_of_id, reversed_by_id, posted_at,
                created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, 'draft', ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11, ?12)
            "#,
        )
        .bind(entry.id.to_string())
        .bind(entry.company_id.to_string())
        .bind(&entry.entry_number)
        .bind(entry.entry_date.to_string())
        .bind(entry.currency.code())
        .bind(&entry.memo)
        .bind(&entry.source_type)
        .bind(entry.source_id.map(|id| id.to_string()))
        .bind(entry.reversal_of_id.map(|id| id.to_string()))
        .bind(entry.reversed_by_id.map(|id| id.to_string()))
        .bind(entry.created_at.to_rfc3339())
        .bind(entry.updated_at.to_rfc3339())
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        for line in &entry.lines {
            let debit_minor = line.debit.to_minor_units()?;
            let credit_minor = line.credit.to_minor_units()?;

            sqlx::query(
                r#"
                INSERT INTO journal_lines (
                    id, journal_entry_id, line_number, account_id, debit_minor, credit_minor, description
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                "#,
            )
            .bind(line.id.to_string())
            .bind(entry.id.to_string())
            .bind(i64::from(line.line_number))
            .bind(line.account_id.to_string())
            .bind(debit_minor)
            .bind(credit_minor)
            .bind(&line.description)
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        if entry.status != EntryStatus::Draft {
            sqlx::query(
                r#"
                UPDATE journal_entries
                SET status = ?1, posted_at = ?2
                WHERE id = ?3
                "#,
            )
            .bind(entry.status.as_str())
            .bind(entry.posted_at.map(|dt| dt.to_rfc3339()))
            .bind(entry.id.to_string())
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        Ok(())
    }

    async fn load_entries_internal(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Option<Uuid>,
    ) -> Result<Vec<JournalEntry>, VeltrixError> {
        let entry_rows = if let Some(id) = entry_id {
            sqlx::query(
                r#"
                SELECT id, company_id, entry_number, entry_date, status, currency, memo,
                       source_type, source_id, reversal_of_id, reversed_by_id, posted_at,
                       created_at, updated_at
                FROM journal_entries
                WHERE company_id = ?1 AND id = ?2
                "#,
            )
            .bind(company_id.to_string())
            .bind(id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        } else {
            sqlx::query(
                r#"
                SELECT id, company_id, entry_number, entry_date, status, currency, memo,
                       source_type, source_id, reversal_of_id, reversed_by_id, posted_at,
                       created_at, updated_at
                FROM journal_entries
                WHERE company_id = ?1
                ORDER BY entry_date DESC, created_at DESC
                "#,
            )
            .bind(company_id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        };

        if entry_rows.is_empty() {
            return Ok(Vec::new());
        }

        let line_rows = if let Some(id) = entry_id {
            sqlx::query(
                r#"
                SELECT l.id, l.journal_entry_id, l.line_number, l.account_id,
                       l.debit_minor, l.credit_minor, l.description, e.currency
                FROM journal_lines l
                INNER JOIN journal_entries e ON e.id = l.journal_entry_id
                WHERE e.company_id = ?1 AND e.id = ?2
                ORDER BY l.line_number ASC
                "#,
            )
            .bind(company_id.to_string())
            .bind(id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        } else {
            sqlx::query(
                r#"
                SELECT l.id, l.journal_entry_id, l.line_number, l.account_id,
                       l.debit_minor, l.credit_minor, l.description, e.currency
                FROM journal_lines l
                INNER JOIN journal_entries e ON e.id = l.journal_entry_id
                WHERE e.company_id = ?1
                ORDER BY l.journal_entry_id ASC, l.line_number ASC
                "#,
            )
            .bind(company_id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        };

        let mut lines_by_entry: HashMap<Uuid, Vec<JournalLine>> = HashMap::new();
        for lrow in line_rows {
            let line_id: String = lrow.try_get("id").map_err(map_sqlx_error)?;
            let je_id_str: String = lrow.try_get("journal_entry_id").map_err(map_sqlx_error)?;
            let line_num: i64 = lrow.try_get("line_number").map_err(map_sqlx_error)?;
            let acct_id: String = lrow.try_get("account_id").map_err(map_sqlx_error)?;
            let debit_minor: i64 = lrow.try_get("debit_minor").map_err(map_sqlx_error)?;
            let credit_minor: i64 = lrow.try_get("credit_minor").map_err(map_sqlx_error)?;
            let curr_str: String = lrow.try_get("currency").map_err(map_sqlx_error)?;

            let currency = Currency::from_code(&curr_str)?;
            let je_id = parse_uuid(&je_id_str)?;

            lines_by_entry.entry(je_id).or_default().push(JournalLine {
                id: parse_uuid(&line_id)?,
                journal_entry_id: je_id,
                line_number: line_num as u32,
                account_id: parse_uuid(&acct_id)?,
                debit: Money::from_minor_units(debit_minor, currency),
                credit: Money::from_minor_units(credit_minor, currency),
                description: lrow.try_get("description").map_err(map_sqlx_error)?,
            });
        }

        let mut entries = Vec::with_capacity(entry_rows.len());
        for erow in entry_rows {
            let id_str: String = erow.try_get("id").map_err(map_sqlx_error)?;
            let comp_str: String = erow.try_get("company_id").map_err(map_sqlx_error)?;
            let date_str: String = erow.try_get("entry_date").map_err(map_sqlx_error)?;
            let status_str: String = erow.try_get("status").map_err(map_sqlx_error)?;
            let curr_str: String = erow.try_get("currency").map_err(map_sqlx_error)?;
            let source_id_opt: Option<String> =
                erow.try_get("source_id").map_err(map_sqlx_error)?;
            let rev_of_opt: Option<String> =
                erow.try_get("reversal_of_id").map_err(map_sqlx_error)?;
            let rev_by_opt: Option<String> =
                erow.try_get("reversed_by_id").map_err(map_sqlx_error)?;
            let posted_at_opt: Option<String> =
                erow.try_get("posted_at").map_err(map_sqlx_error)?;
            let created_str: String = erow.try_get("created_at").map_err(map_sqlx_error)?;
            let updated_str: String = erow.try_get("updated_at").map_err(map_sqlx_error)?;

            let id = parse_uuid(&id_str)?;
            entries.push(JournalEntry {
                id,
                company_id: parse_uuid(&comp_str)?,
                entry_number: erow.try_get("entry_number").map_err(map_sqlx_error)?,
                entry_date: parse_date(&date_str)?,
                status: EntryStatus::from_str(&status_str)?,
                currency: Currency::from_code(&curr_str)?,
                memo: erow.try_get("memo").map_err(map_sqlx_error)?,
                source_type: erow.try_get("source_type").map_err(map_sqlx_error)?,
                source_id: source_id_opt.as_deref().map(parse_uuid).transpose()?,
                reversal_of_id: rev_of_opt.as_deref().map(parse_uuid).transpose()?,
                reversed_by_id: rev_by_opt.as_deref().map(parse_uuid).transpose()?,
                posted_at: posted_at_opt.as_deref().map(parse_utc).transpose()?,
                created_at: parse_utc(&created_str)?,
                updated_at: parse_utc(&updated_str)?,
                lines: lines_by_entry.remove(&id).unwrap_or_default(),
            });
        }

        Ok(entries)
    }

    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<JournalEntry>, VeltrixError> {
        Self::load_entries_internal(pool, company_id, None).await
    }

    pub async fn get_by_id(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Uuid,
    ) -> Result<JournalEntry, VeltrixError> {
        Self::load_entries_internal(pool, company_id, Some(entry_id))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| VeltrixError::NotFound(format!("Journal entry {entry_id} not found")))
    }

    /// Saves a new draft journal entry (allocating sequential entry number)
    /// and optionally posts it atomically in the same transaction.
    pub async fn create_entry(
        pool: &SqlitePool,
        mut entry: JournalEntry,
        post_immediately: bool,
        yearly_prefix: bool,
    ) -> Result<JournalEntry, VeltrixError> {
        let accounts = AccountRepository::list_by_company(pool, entry.company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, entry.company_id).await?;

        // Validate referenced accounts belong to company even on draft
        let company_account_ids: HashMap<Uuid, &Account> =
            accounts.iter().map(|a| (a.id, a)).collect();
        for line in &entry.lines {
            if !company_account_ids.contains_key(&line.account_id) {
                return Err(VeltrixError::Validation(format!(
                    "Account {} does not exist in this company",
                    line.account_id
                )));
            }
        }

        if post_immediately {
            entry.validate_for_posting(&accounts, &periods)?;
            entry.status = EntryStatus::Posted;
            entry.posted_at = Some(Utc::now());
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        let entry_number = Self::next_document_number(
            &mut tx,
            entry.company_id,
            "journal_entry",
            "JE",
            entry.entry_date.year(),
            yearly_prefix,
        )
        .await?;
        entry.entry_number = entry_number;

        Self::insert_entry_tx(&mut tx, &entry).await?;

        let event_type = if post_immediately {
            "journal_entry.posted"
        } else {
            "journal_entry.draft_created"
        };
        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(entry.company_id.to_string())
        .bind(event_type)
        .bind("journal_entry")
        .bind(entry.id.to_string())
        .bind(format!(
            "{} {} ({}) - {}",
            if post_immediately { "Posted" } else { "Saved draft" },
            entry.entry_number,
            entry.entry_date,
            entry.memo
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(entry)
    }

    /// Updates an existing Draft journal entry. Rejects non-draft entries.
    pub async fn update_draft(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Uuid,
        entry_date: NaiveDate,
        memo: String,
        lines_input: Vec<(
            Uuid,
            rust_decimal::Decimal,
            rust_decimal::Decimal,
            Option<String>,
        )>,
    ) -> Result<JournalEntry, VeltrixError> {
        let mut existing = Self::get_by_id(pool, company_id, entry_id).await?;
        if existing.status != EntryStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Posted or reversed journal entries cannot be edited; use reversal instead"
                    .to_string(),
            ));
        }

        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let updated_draft = JournalEntry::new_draft(
            company_id,
            existing.entry_number.clone(),
            entry_date,
            existing.currency,
            memo,
            lines_input,
        )?;

        let company_account_ids: HashMap<Uuid, &Account> =
            accounts.iter().map(|a| (a.id, a)).collect();
        for line in &updated_draft.lines {
            if !company_account_ids.contains_key(&line.account_id) {
                return Err(VeltrixError::Validation(format!(
                    "Account {} does not exist in this company",
                    line.account_id
                )));
            }
        }

        existing.entry_date = updated_draft.entry_date;
        existing.memo = updated_draft.memo;
        existing.updated_at = Utc::now();
        existing.lines = updated_draft
            .lines
            .into_iter()
            .map(|mut l| {
                l.journal_entry_id = existing.id;
                l
            })
            .collect();

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        sqlx::query(
            r#"
            UPDATE journal_entries
            SET entry_date = ?1, memo = ?2, updated_at = ?3
            WHERE id = ?4 AND company_id = ?5 AND status = 'draft'
            "#,
        )
        .bind(existing.entry_date.to_string())
        .bind(&existing.memo)
        .bind(existing.updated_at.to_rfc3339())
        .bind(existing.id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        sqlx::query("DELETE FROM journal_lines WHERE journal_entry_id = ?1")
            .bind(existing.id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        for line in &existing.lines {
            sqlx::query(
                r#"
                INSERT INTO journal_lines (
                    id, journal_entry_id, line_number, account_id, debit_minor, credit_minor, description
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                "#,
            )
            .bind(line.id.to_string())
            .bind(existing.id.to_string())
            .bind(i64::from(line.line_number))
            .bind(line.account_id.to_string())
            .bind(line.debit.to_minor_units()?)
            .bind(line.credit.to_minor_units()?)
            .bind(&line.description)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(existing)
    }

    /// Posts an existing Draft journal entry atomically after validating all invariants.
    pub async fn post_draft(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Uuid,
    ) -> Result<JournalEntry, VeltrixError> {
        let mut entry = Self::get_by_id(pool, company_id, entry_id).await?;
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        entry.validate_for_posting(&accounts, &periods)?;

        let now = Utc::now();
        entry.status = EntryStatus::Posted;
        entry.posted_at = Some(now);
        entry.updated_at = now;

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        let result = sqlx::query(
            r#"
            UPDATE journal_entries
            SET status = 'posted', posted_at = ?1, updated_at = ?1
            WHERE id = ?2 AND company_id = ?3 AND status = 'draft'
            "#,
        )
        .bind(now.to_rfc3339())
        .bind(entry_id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(VeltrixError::InvalidStateTransition(
                "Journal entry is not in draft status".to_string(),
            ));
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind("journal_entry.posted")
        .bind("journal_entry")
        .bind(entry_id.to_string())
        .bind(format!("Posted journal entry {}", entry.entry_number))
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(entry)
    }

    /// Deletes a Draft journal entry. Posted/reversed entries are protected by both check and SQLite trigger.
    pub async fn delete_draft(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Uuid,
    ) -> Result<(), VeltrixError> {
        let existing = Self::get_by_id(pool, company_id, entry_id).await?;
        if existing.status != EntryStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Posted or reversed journal entries cannot be deleted".to_string(),
            ));
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        sqlx::query(
            "DELETE FROM journal_entries WHERE id = ?1 AND company_id = ?2 AND status = 'draft'",
        )
        .bind(entry_id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(())
    }

    /// Reverses a Posted journal entry by creating a mirrored Posted entry and linking both records.
    pub async fn reverse_entry(
        pool: &SqlitePool,
        company_id: Uuid,
        entry_id: Uuid,
        reversal_date: NaiveDate,
        yearly_prefix: bool,
    ) -> Result<(JournalEntry, JournalEntry), VeltrixError> {
        let mut original = Self::get_by_id(pool, company_id, entry_id).await?;
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let rev_number = Self::next_document_number(
            &mut tx,
            company_id,
            "journal_entry",
            "JE",
            reversal_date.year(),
            yearly_prefix,
        )
        .await?;

        let reversal = original.build_reversal(rev_number, reversal_date, &accounts, &periods)?;

        Self::insert_entry_tx(&mut tx, &reversal).await?;

        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE journal_entries
            SET status = 'reversed', reversed_by_id = ?1, updated_at = ?2
            WHERE id = ?3 AND company_id = ?4 AND status = 'posted' AND reversed_by_id IS NULL
            "#,
        )
        .bind(reversal.id.to_string())
        .bind(&now_str)
        .bind(original.id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind("journal_entry.reversed")
        .bind("journal_entry")
        .bind(original.id.to_string())
        .bind(format!(
            "Reversed {} with {} on {}",
            original.entry_number, reversal.entry_number, reversal_date
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;

        original.status = EntryStatus::Reversed;
        original.reversed_by_id = Some(reversal.id);

        Ok((original, reversal))
    }

    /// Computes authoritative account balances strictly from posted/reversed entries up to `as_of_date`.
    pub async fn get_account_balances(
        pool: &SqlitePool,
        company_id: Uuid,
        base_currency: Currency,
        as_of_date: Option<NaiveDate>,
    ) -> Result<Vec<AccountBalanceRow>, VeltrixError> {
        let cutoff = as_of_date.map(|d| d.to_string());
        let rows = sqlx::query(
            r#"
            SELECT
                a.id AS account_id,
                a.code,
                a.name,
                a.account_type,
                COALESCE(SUM(CASE WHEN e.status IN ('posted', 'reversed') AND (?2 IS NULL OR e.entry_date <= ?2) THEN l.debit_minor ELSE 0 END), 0) AS debit_minor,
                COALESCE(SUM(CASE WHEN e.status IN ('posted', 'reversed') AND (?2 IS NULL OR e.entry_date <= ?2) THEN l.credit_minor ELSE 0 END), 0) AS credit_minor
            FROM accounts a
            LEFT JOIN journal_lines l ON l.account_id = a.id
            LEFT JOIN journal_entries e ON e.id = l.journal_entry_id
            WHERE a.company_id = ?1
            GROUP BY a.id, a.code, a.name, a.account_type
            ORDER BY a.code ASC
            "#,
        )
        .bind(company_id.to_string())
        .bind(cutoff)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut balances = Vec::with_capacity(rows.len());
        for row in rows {
            let id_str: String = row.try_get("account_id").map_err(map_sqlx_error)?;
            let type_str: String = row.try_get("account_type").map_err(map_sqlx_error)?;
            let debit_minor: i64 = row.try_get("debit_minor").map_err(map_sqlx_error)?;
            let credit_minor: i64 = row.try_get("credit_minor").map_err(map_sqlx_error)?;

            let account_type = AccountType::from_str(&type_str)?;
            let normal_balance = account_type.normal_balance();
            let net_minor = match normal_balance {
                NormalBalance::Debit => debit_minor - credit_minor,
                NormalBalance::Credit => credit_minor - debit_minor,
            };

            balances.push(AccountBalanceRow {
                account_id: parse_uuid(&id_str)?,
                code: row.try_get("code").map_err(map_sqlx_error)?,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                account_type,
                normal_balance,
                debit_total: Money::from_minor_units(debit_minor, base_currency),
                credit_total: Money::from_minor_units(credit_minor, base_currency),
                net_balance: Money::from_minor_units(net_minor, base_currency),
            });
        }

        Ok(balances)
    }

    /// Queries general ledger lines strictly from posted/reversed entries with running balance for a specific account.
    pub async fn get_general_ledger(
        pool: &SqlitePool,
        company_id: Uuid,
        account_id: Uuid,
        base_currency: Currency,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> Result<Vec<GeneralLedgerRow>, VeltrixError> {
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let account = accounts
            .into_iter()
            .find(|a| a.id == account_id)
            .ok_or_else(|| VeltrixError::NotFound(format!("Account {account_id} not found")))?;

        let start_str = start_date.map(|d| d.to_string());
        let end_str = end_date.map(|d| d.to_string());

        // Compute opening balance strictly before start_date if start_date is specified
        let mut running_minor: i64 = if let Some(ref s_date) = start_str {
            let opening: (i64, i64) = sqlx::query_as(
                r#"
                SELECT
                    COALESCE(SUM(l.debit_minor), 0),
                    COALESCE(SUM(l.credit_minor), 0)
                FROM journal_lines l
                INNER JOIN journal_entries e ON e.id = l.journal_entry_id
                WHERE e.company_id = ?1
                  AND l.account_id = ?2
                  AND e.status IN ('posted', 'reversed')
                  AND e.entry_date < ?3
                "#,
            )
            .bind(company_id.to_string())
            .bind(account_id.to_string())
            .bind(s_date)
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_error)?;

            match account.normal_balance() {
                NormalBalance::Debit => opening.0 - opening.1,
                NormalBalance::Credit => opening.1 - opening.0,
            }
        } else {
            0
        };

        let rows = sqlx::query(
            r#"
            SELECT
                e.id AS entry_id,
                e.entry_number,
                e.entry_date,
                e.status,
                e.memo,
                l.description AS line_description,
                l.debit_minor,
                l.credit_minor
            FROM journal_lines l
            INNER JOIN journal_entries e ON e.id = l.journal_entry_id
            WHERE e.company_id = ?1
              AND l.account_id = ?2
              AND e.status IN ('posted', 'reversed')
              AND (?3 IS NULL OR e.entry_date >= ?3)
              AND (?4 IS NULL OR e.entry_date <= ?4)
            ORDER BY e.entry_date ASC, e.created_at ASC, l.line_number ASC
            "#,
        )
        .bind(company_id.to_string())
        .bind(account_id.to_string())
        .bind(start_str)
        .bind(end_str)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut ledger_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let entry_id_str: String = row.try_get("entry_id").map_err(map_sqlx_error)?;
            let date_str: String = row.try_get("entry_date").map_err(map_sqlx_error)?;
            let status_str: String = row.try_get("status").map_err(map_sqlx_error)?;
            let debit_minor: i64 = row.try_get("debit_minor").map_err(map_sqlx_error)?;
            let credit_minor: i64 = row.try_get("credit_minor").map_err(map_sqlx_error)?;

            running_minor += match account.normal_balance() {
                NormalBalance::Debit => debit_minor - credit_minor,
                NormalBalance::Credit => credit_minor - debit_minor,
            };

            ledger_rows.push(GeneralLedgerRow {
                entry_id: parse_uuid(&entry_id_str)?,
                entry_number: row.try_get("entry_number").map_err(map_sqlx_error)?,
                entry_date: parse_date(&date_str)?,
                status: EntryStatus::from_str(&status_str)?,
                memo: row.try_get("memo").map_err(map_sqlx_error)?,
                line_description: row.try_get("line_description").map_err(map_sqlx_error)?,
                account_id: account.id,
                account_code: account.code.clone(),
                account_name: account.name.clone(),
                debit: Money::from_minor_units(debit_minor, base_currency),
                credit: Money::from_minor_units(credit_minor, base_currency),
                running_balance: Money::from_minor_units(running_minor, base_currency),
            });
        }

        Ok(ledger_rows)
    }
}
