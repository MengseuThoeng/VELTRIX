use chrono::NaiveDate;
use sqlx::{Row, SqlitePool};
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{
    build_balance_sheet_report, build_profit_and_loss_report, build_trial_balance_report,
    AccountType, BalanceSheetReport, ProfitAndLossReport, TrialBalanceReport,
};
use veltrix_shared::{Currency, Money, VeltrixError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashAccountSummary {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub opening_balance: Money,
    pub total_inflows: Money,
    pub total_outflows: Money,
    pub closing_balance: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashActivityTransaction {
    pub entry_id: Uuid,
    pub entry_number: String,
    pub entry_date: NaiveDate,
    pub account_code: String,
    pub account_name: String,
    pub memo: String,
    pub inflow: Money,
    pub outflow: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashBankActivityReport {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub currency: Currency,
    pub accounts: Vec<CashAccountSummary>,
    pub transactions: Vec<CashActivityTransaction>,
    pub total_cash_closing: Money,
}

fn map_sqlx_error(err: sqlx::Error) -> VeltrixError {
    VeltrixError::Database(err.to_string())
}

fn parse_uuid(value: &str) -> Result<Uuid, VeltrixError> {
    Uuid::parse_str(value).map_err(|e| VeltrixError::Database(format!("Invalid UUID in DB: {e}")))
}

fn parse_date(value: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|e| VeltrixError::Database(format!("Invalid date in DB: {e}")))
}

type RawAccountTuple = (Uuid, String, String, AccountType, Money, Money);

async fn query_posted_account_totals(
    pool: &SqlitePool,
    company_id: Uuid,
    currency: Currency,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
) -> Result<Vec<RawAccountTuple>, VeltrixError> {
    let start_str = start_date.map(|d| d.to_string());
    let end_str = end_date.map(|d| d.to_string());

    let rows = sqlx::query(
        r#"
        SELECT
            a.id AS account_id,
            a.code,
            a.name,
            a.account_type,
            COALESCE(SUM(CASE
                WHEN e.status IN ('posted', 'reversed')
                 AND (?2 IS NULL OR e.entry_date >= ?2)
                 AND (?3 IS NULL OR e.entry_date <= ?3)
                THEN l.debit_minor ELSE 0 END), 0) AS debit_minor,
            COALESCE(SUM(CASE
                WHEN e.status IN ('posted', 'reversed')
                 AND (?2 IS NULL OR e.entry_date >= ?2)
                 AND (?3 IS NULL OR e.entry_date <= ?3)
                THEN l.credit_minor ELSE 0 END), 0) AS credit_minor
        FROM accounts a
        LEFT JOIN journal_lines l ON l.account_id = a.id
        LEFT JOIN journal_entries e ON e.id = l.journal_entry_id
        WHERE a.company_id = ?1
        GROUP BY a.id, a.code, a.name, a.account_type
        ORDER BY a.code ASC
        "#,
    )
    .bind(company_id.to_string())
    .bind(start_str)
    .bind(end_str)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx_error)?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let id_s: String = row.try_get("account_id").map_err(map_sqlx_error)?;
        let type_s: String = row.try_get("account_type").map_err(map_sqlx_error)?;
        let debit_m: i64 = row.try_get("debit_minor").map_err(map_sqlx_error)?;
        let credit_m: i64 = row.try_get("credit_minor").map_err(map_sqlx_error)?;

        result.push((
            parse_uuid(&id_s)?,
            row.try_get("code").map_err(map_sqlx_error)?,
            row.try_get("name").map_err(map_sqlx_error)?,
            AccountType::from_str(&type_s)?,
            Money::from_minor_units(debit_m, currency),
            Money::from_minor_units(credit_m, currency),
        ));
    }

    Ok(result)
}

pub struct ReportsRepository;

impl ReportsRepository {
    pub async fn get_trial_balance(
        pool: &SqlitePool,
        company_id: Uuid,
        currency: Currency,
        as_of_date: NaiveDate,
    ) -> Result<TrialBalanceReport, VeltrixError> {
        let raw =
            query_posted_account_totals(pool, company_id, currency, None, Some(as_of_date)).await?;
        build_trial_balance_report(as_of_date, currency, raw)
    }

    pub async fn get_profit_and_loss(
        pool: &SqlitePool,
        company_id: Uuid,
        currency: Currency,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<ProfitAndLossReport, VeltrixError> {
        let raw = query_posted_account_totals(
            pool,
            company_id,
            currency,
            Some(start_date),
            Some(end_date),
        )
        .await?;
        build_profit_and_loss_report(start_date, end_date, currency, raw)
    }

    pub async fn get_balance_sheet(
        pool: &SqlitePool,
        company_id: Uuid,
        currency: Currency,
        as_of_date: NaiveDate,
    ) -> Result<BalanceSheetReport, VeltrixError> {
        let raw =
            query_posted_account_totals(pool, company_id, currency, None, Some(as_of_date)).await?;
        build_balance_sheet_report(as_of_date, currency, raw)
    }

    /// Queries posted Cash & Bank account activity (accounts coded 1000..1099).
    pub async fn get_cash_bank_activity(
        pool: &SqlitePool,
        company_id: Uuid,
        currency: Currency,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<CashBankActivityReport, VeltrixError> {
        if end_date < start_date {
            return Err(VeltrixError::Validation(
                "Report end date cannot be earlier than start date".to_string(),
            ));
        }

        let start_s = start_date.to_string();
        let end_s = end_date.to_string();

        let acct_rows = sqlx::query(
            r#"
            SELECT
                a.id AS account_id,
                a.code,
                a.name,
                COALESCE(SUM(CASE
                    WHEN e.status IN ('posted', 'reversed') AND e.entry_date < ?2
                    THEN l.debit_minor - l.credit_minor ELSE 0 END), 0) AS opening_minor,
                COALESCE(SUM(CASE
                    WHEN e.status IN ('posted', 'reversed') AND e.entry_date >= ?2 AND e.entry_date <= ?3
                    THEN l.debit_minor ELSE 0 END), 0) AS inflows_minor,
                COALESCE(SUM(CASE
                    WHEN e.status IN ('posted', 'reversed') AND e.entry_date >= ?2 AND e.entry_date <= ?3
                    THEN l.credit_minor ELSE 0 END), 0) AS outflows_minor
            FROM accounts a
            LEFT JOIN journal_lines l ON l.account_id = a.id
            LEFT JOIN journal_entries e ON e.id = l.journal_entry_id
            WHERE a.company_id = ?1
              AND a.account_type = 'asset'
              AND (a.code LIKE '10%')
            GROUP BY a.id, a.code, a.name
            ORDER BY a.code ASC
            "#,
        )
        .bind(company_id.to_string())
        .bind(&start_s)
        .bind(&end_s)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut accounts = Vec::with_capacity(acct_rows.len());
        let mut total_cash_closing = Money::zero(currency);

        for row in acct_rows {
            let id_s: String = row.try_get("account_id").map_err(map_sqlx_error)?;
            let open_m: i64 = row.try_get("opening_minor").map_err(map_sqlx_error)?;
            let in_m: i64 = row.try_get("inflows_minor").map_err(map_sqlx_error)?;
            let out_m: i64 = row.try_get("outflows_minor").map_err(map_sqlx_error)?;
            let close_m = open_m + in_m - out_m;

            let closing = Money::from_minor_units(close_m, currency);
            total_cash_closing = total_cash_closing.add(&closing)?;

            accounts.push(CashAccountSummary {
                account_id: parse_uuid(&id_s)?,
                code: row.try_get("code").map_err(map_sqlx_error)?,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                opening_balance: Money::from_minor_units(open_m, currency),
                total_inflows: Money::from_minor_units(in_m, currency),
                total_outflows: Money::from_minor_units(out_m, currency),
                closing_balance: closing,
            });
        }

        let tx_rows = sqlx::query(
            r#"
            SELECT
                e.id AS entry_id,
                e.entry_number,
                e.entry_date,
                a.code AS account_code,
                a.name AS account_name,
                e.memo,
                l.debit_minor,
                l.credit_minor
            FROM journal_lines l
            INNER JOIN journal_entries e ON e.id = l.journal_entry_id
            INNER JOIN accounts a ON a.id = l.account_id
            WHERE e.company_id = ?1
              AND a.account_type = 'asset'
              AND (a.code LIKE '10%')
              AND e.status IN ('posted', 'reversed')
              AND e.entry_date >= ?2
              AND e.entry_date <= ?3
            ORDER BY e.entry_date DESC, e.created_at DESC, l.line_number ASC
            "#,
        )
        .bind(company_id.to_string())
        .bind(&start_s)
        .bind(&end_s)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut transactions = Vec::with_capacity(tx_rows.len());
        for row in tx_rows {
            let entry_id_s: String = row.try_get("entry_id").map_err(map_sqlx_error)?;
            let date_s: String = row.try_get("entry_date").map_err(map_sqlx_error)?;
            let debit_m: i64 = row.try_get("debit_minor").map_err(map_sqlx_error)?;
            let credit_m: i64 = row.try_get("credit_minor").map_err(map_sqlx_error)?;

            transactions.push(CashActivityTransaction {
                entry_id: parse_uuid(&entry_id_s)?,
                entry_number: row.try_get("entry_number").map_err(map_sqlx_error)?,
                entry_date: parse_date(&date_s)?,
                account_code: row.try_get("account_code").map_err(map_sqlx_error)?,
                account_name: row.try_get("account_name").map_err(map_sqlx_error)?,
                memo: row.try_get("memo").map_err(map_sqlx_error)?,
                inflow: Money::from_minor_units(debit_m, currency),
                outflow: Money::from_minor_units(credit_m, currency),
            });
        }

        Ok(CashBankActivityReport {
            start_date,
            end_date,
            currency,
            accounts,
            transactions,
            total_cash_closing,
        })
    }
}
