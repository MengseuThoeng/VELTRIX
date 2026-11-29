use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{Row, SqlitePool};
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{
    Account, AccountType, AccountingPeriod, Company, PeriodStatus, ReportingBasis, TaxMode,
};
use veltrix_shared::{Currency, VeltrixError};

fn map_sqlx_error(err: sqlx::Error) -> VeltrixError {
    if let sqlx::Error::Database(db_err) = &err {
        let msg = db_err.message();
        if msg.contains("UNIQUE constraint failed") {
            return VeltrixError::Conflict(format!("Duplicate record violates uniqueness: {msg}"));
        }
        if msg.contains("FOREIGN KEY constraint failed") {
            return VeltrixError::Validation(
                "Referenced company or parent record does not exist".to_string(),
            );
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

pub struct CompanyRepository;

impl CompanyRepository {
    pub async fn get_active(pool: &SqlitePool) -> Result<Option<Company>, VeltrixError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, legal_name, base_currency, fiscal_year_start_month,
                   reporting_basis, tax_mode, document_prefix_yearly, created_at, updated_at
            FROM companies
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx_error)?;

        let Some(row) = row else {
            return Ok(None);
        };

        let id_str: String = row.try_get("id").map_err(map_sqlx_error)?;
        let currency_str: String = row.try_get("base_currency").map_err(map_sqlx_error)?;
        let fiscal_month: i64 = row
            .try_get("fiscal_year_start_month")
            .map_err(map_sqlx_error)?;
        let basis_str: String = row.try_get("reporting_basis").map_err(map_sqlx_error)?;
        let tax_str: String = row.try_get("tax_mode").map_err(map_sqlx_error)?;
        let prefix_int: i64 = row
            .try_get("document_prefix_yearly")
            .map_err(map_sqlx_error)?;
        let created_str: String = row.try_get("created_at").map_err(map_sqlx_error)?;
        let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_error)?;

        Ok(Some(Company {
            id: parse_uuid(&id_str)?,
            name: row.try_get("name").map_err(map_sqlx_error)?,
            legal_name: row.try_get("legal_name").map_err(map_sqlx_error)?,
            base_currency: Currency::from_code(&currency_str)?,
            fiscal_year_start_month: fiscal_month as u32,
            reporting_basis: ReportingBasis::from_str(&basis_str)?,
            tax_mode: TaxMode::from_str(&tax_str)?,
            document_prefix_yearly: prefix_int == 1,
            created_at: parse_utc(&created_str)?,
            updated_at: parse_utc(&updated_str)?,
        }))
    }

    /// Atomically creates a company along with starter Chart of Accounts,
    /// initial 12 monthly fiscal periods, and an initialization audit event.
    pub async fn create_with_foundation(
        pool: &SqlitePool,
        company: &Company,
        starter_accounts: &[Account],
        periods: &[AccountingPeriod],
    ) -> Result<(), VeltrixError> {
        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        let existing_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM companies")
            .fetch_one(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        if existing_count > 0 {
            return Err(VeltrixError::Conflict(
                "A company workspace already exists in this database".to_string(),
            ));
        }

        let now_str = company.created_at.to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO companies (
                id, name, legal_name, base_currency, fiscal_year_start_month,
                reporting_basis, tax_mode, document_prefix_yearly, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
        )
        .bind(company.id.to_string())
        .bind(&company.name)
        .bind(&company.legal_name)
        .bind(company.base_currency.code())
        .bind(i64::from(company.fiscal_year_start_month))
        .bind(company.reporting_basis.as_str())
        .bind(company.tax_mode.as_str())
        .bind(if company.document_prefix_yearly {
            1_i64
        } else {
            0_i64
        })
        .bind(&now_str)
        .bind(company.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        for acct in starter_accounts {
            sqlx::query(
                r#"
                INSERT INTO accounts (
                    id, company_id, code, name, account_type, description, is_system, is_active, created_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
            )
            .bind(acct.id.to_string())
            .bind(acct.company_id.to_string())
            .bind(&acct.code)
            .bind(&acct.name)
            .bind(acct.account_type.as_str())
            .bind(&acct.description)
            .bind(if acct.is_system { 1_i64 } else { 0_i64 })
            .bind(if acct.is_active { 1_i64 } else { 0_i64 })
            .bind(&now_str)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        for period in periods {
            sqlx::query(
                r#"
                INSERT INTO accounting_periods (
                    id, company_id, fiscal_year, period_number, name, start_date, end_date, status
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
            )
            .bind(period.id.to_string())
            .bind(period.company_id.to_string())
            .bind(i64::from(period.fiscal_year))
            .bind(i64::from(period.period_number))
            .bind(&period.name)
            .bind(period.start_date.to_string())
            .bind(period.end_date.to_string())
            .bind(period.status.as_str())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company.id.to_string())
        .bind("company.initialized")
        .bind("company")
        .bind(company.id.to_string())
        .bind(format!(
            "Initialized company '{}' ({}) with {} starter accounts and {} periods",
            company.name,
            company.base_currency.code(),
            starter_accounts.len(),
            periods.len()
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(())
    }
}

pub struct AccountRepository;

impl AccountRepository {
    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<Account>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, code, name, account_type, description, is_system, is_active
            FROM accounts
            WHERE company_id = ?1
            ORDER BY code ASC
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut accounts = Vec::with_capacity(rows.len());
        for row in rows {
            let id_str: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_str: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let type_str: String = row.try_get("account_type").map_err(map_sqlx_error)?;
            let is_sys: i64 = row.try_get("is_system").map_err(map_sqlx_error)?;
            let is_act: i64 = row.try_get("is_active").map_err(map_sqlx_error)?;

            accounts.push(Account {
                id: parse_uuid(&id_str)?,
                company_id: parse_uuid(&comp_str)?,
                code: row.try_get("code").map_err(map_sqlx_error)?,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                account_type: AccountType::from_str(&type_str)?,
                description: row.try_get("description").map_err(map_sqlx_error)?,
                is_system: is_sys == 1,
                is_active: is_act == 1,
            });
        }

        Ok(accounts)
    }

    pub async fn create(pool: &SqlitePool, account: &Account) -> Result<(), VeltrixError> {
        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let now_str = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO accounts (
                id, company_id, code, name, account_type, description, is_system, is_active, created_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
        )
        .bind(account.id.to_string())
        .bind(account.company_id.to_string())
        .bind(&account.code)
        .bind(&account.name)
        .bind(account.account_type.as_str())
        .bind(&account.description)
        .bind(if account.is_system { 1_i64 } else { 0_i64 })
        .bind(if account.is_active { 1_i64 } else { 0_i64 })
        .bind(&now_str)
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
        .bind(account.company_id.to_string())
        .bind("account.created")
        .bind("account")
        .bind(account.id.to_string())
        .bind(format!("Created account {} - {}", account.code, account.name))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(())
    }

    pub async fn set_active(
        pool: &SqlitePool,
        company_id: Uuid,
        account_id: Uuid,
        is_active: bool,
    ) -> Result<Account, VeltrixError> {
        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        let result = sqlx::query(
            r#"
            UPDATE accounts
            SET is_active = ?1
            WHERE id = ?2 AND company_id = ?3
            "#,
        )
        .bind(if is_active { 1_i64 } else { 0_i64 })
        .bind(account_id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(VeltrixError::NotFound(format!(
                "Account {account_id} not found for company"
            )));
        }

        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(if is_active { "account.activated" } else { "account.deactivated" })
        .bind("account")
        .bind(account_id.to_string())
        .bind(format!(
            "Marked account {} as {}",
            account_id,
            if is_active { "active" } else { "inactive" }
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;

        let accounts = Self::list_by_company(pool, company_id).await?;
        accounts
            .into_iter()
            .find(|a| a.id == account_id)
            .ok_or_else(|| VeltrixError::NotFound(format!("Account {account_id} not found")))
    }
}

pub struct PeriodRepository;

impl PeriodRepository {
    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<AccountingPeriod>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, fiscal_year, period_number, name, start_date, end_date, status
            FROM accounting_periods
            WHERE company_id = ?1
            ORDER BY fiscal_year ASC, period_number ASC
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut periods = Vec::with_capacity(rows.len());
        for row in rows {
            let id_str: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_str: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let fiscal_year: i64 = row.try_get("fiscal_year").map_err(map_sqlx_error)?;
            let period_num: i64 = row.try_get("period_number").map_err(map_sqlx_error)?;
            let start_str: String = row.try_get("start_date").map_err(map_sqlx_error)?;
            let end_str: String = row.try_get("end_date").map_err(map_sqlx_error)?;
            let status_str: String = row.try_get("status").map_err(map_sqlx_error)?;

            periods.push(AccountingPeriod {
                id: parse_uuid(&id_str)?,
                company_id: parse_uuid(&comp_str)?,
                fiscal_year: fiscal_year as i32,
                period_number: period_num as u32,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                start_date: parse_date(&start_str)?,
                end_date: parse_date(&end_str)?,
                status: PeriodStatus::from_str(&status_str)?,
            });
        }

        Ok(periods)
    }

    pub async fn close_period(
        pool: &SqlitePool,
        company_id: Uuid,
        period_id: Uuid,
    ) -> Result<AccountingPeriod, VeltrixError> {
        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;

        let row = sqlx::query(
            r#"
            SELECT id, company_id, fiscal_year, period_number, name, start_date, end_date, status
            FROM accounting_periods
            WHERE id = ?1 AND company_id = ?2
            "#,
        )
        .bind(period_id.to_string())
        .bind(company_id.to_string())
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| {
            VeltrixError::NotFound(format!("Accounting period {period_id} not found"))
        })?;

        let status_str: String = row.try_get("status").map_err(map_sqlx_error)?;
        let fiscal_year: i64 = row.try_get("fiscal_year").map_err(map_sqlx_error)?;
        let period_num: i64 = row.try_get("period_number").map_err(map_sqlx_error)?;
        let name: String = row.try_get("name").map_err(map_sqlx_error)?;
        let start_str: String = row.try_get("start_date").map_err(map_sqlx_error)?;
        let end_str: String = row.try_get("end_date").map_err(map_sqlx_error)?;

        let mut period = AccountingPeriod {
            id: period_id,
            company_id,
            fiscal_year: fiscal_year as i32,
            period_number: period_num as u32,
            name,
            start_date: parse_date(&start_str)?,
            end_date: parse_date(&end_str)?,
            status: PeriodStatus::from_str(&status_str)?,
        };

        period.close()?;

        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE accounting_periods
            SET status = 'closed', closed_at = ?1
            WHERE id = ?2 AND company_id = ?3
            "#,
        )
        .bind(&now_str)
        .bind(period_id.to_string())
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
        .bind("period.closed")
        .bind("accounting_period")
        .bind(period_id.to_string())
        .bind(format!("Closed accounting period {}", period.name))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(period)
    }
}
