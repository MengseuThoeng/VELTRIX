use crate::dtos::{
    AccountBalanceDto, AccountDto, AccountingPeriodDto, CompanyDto, CreateAccountInput,
    CreateCompanyInput, GeneralLedgerRowDto, JournalEntryDto, JournalLineInput,
    SaveJournalEntryInput, WorkspaceOverviewDto,
};
use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Account, AccountType, BillStatus,
    Company, EntryStatus, InvoiceStatus, JournalEntry, PeriodStatus, ReportingBasis, TaxMode,
};
use veltrix_infrastructure::{
    AccountRepository, CompanyRepository, JournalRepository, PeriodRepository, PurchasesRepository,
    SalesRepository,
};
use veltrix_shared::{Currency, Money, VeltrixError};

async fn require_active_company(pool: &SqlitePool) -> Result<Company, VeltrixError> {
    CompanyRepository::get_active(pool)
        .await?
        .ok_or_else(|| VeltrixError::NotFound("No company workspace is configured yet".into()))
}

fn parse_decimal_input(raw: &str, field_name: &str) -> Result<Decimal, VeltrixError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Decimal::ZERO);
    }
    Decimal::from_str(trimmed).map_err(|_| {
        VeltrixError::Validation(format!("Invalid decimal amount for {field_name}: '{raw}'"))
    })
}

fn parse_date_input(raw: &str, field_name: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        VeltrixError::Validation(format!(
            "Invalid date for {field_name}: expected YYYY-MM-DD, got '{raw}'"
        ))
    })
}

type ParsedDraftLine = (Uuid, Decimal, Decimal, Option<String>);

fn parse_lines(lines: Vec<JournalLineInput>) -> Result<Vec<ParsedDraftLine>, VeltrixError> {
    if lines.is_empty() {
        return Err(VeltrixError::Validation(
            "Journal entry must contain at least one line".to_string(),
        ));
    }
    let mut parsed = Vec::with_capacity(lines.len());
    for (idx, line) in lines.into_iter().enumerate() {
        let account_id = Uuid::parse_str(line.account_id.trim()).map_err(|_| {
            VeltrixError::Validation(format!("Line {}: invalid account selection", idx + 1))
        })?;
        let debit = parse_decimal_input(&line.debit, &format!("line {} debit", idx + 1))?;
        let credit = parse_decimal_input(&line.credit, &format!("line {} credit", idx + 1))?;
        parsed.push((account_id, debit, credit, line.description));
    }
    Ok(parsed)
}

pub struct CompanyService;

impl CompanyService {
    pub async fn get_workspace_overview(
        pool: &SqlitePool,
    ) -> Result<Option<WorkspaceOverviewDto>, VeltrixError> {
        let Some(company) = CompanyRepository::get_active(pool).await? else {
            return Ok(None);
        };

        let accounts = AccountRepository::list_by_company(pool, company.id).await?;
        let periods = PeriodRepository::list_by_company(pool, company.id).await?;
        let entries = JournalRepository::list_by_company(pool, company.id).await?;
        let invoices = SalesRepository::list_invoices(pool, company.id).await?;
        let bills = PurchasesRepository::list_bills(pool, company.id).await?;
        let balances =
            JournalRepository::get_account_balances(pool, company.id, company.base_currency, None)
                .await?;

        let active_accounts_count = accounts.iter().filter(|a| a.is_active).count();
        let open_periods_count = periods
            .iter()
            .filter(|p| p.status == PeriodStatus::Open)
            .count();
        let posted_entries_count = entries
            .iter()
            .filter(|e| matches!(e.status, EntryStatus::Posted | EntryStatus::Reversed))
            .count();
        let draft_entries_count = entries
            .iter()
            .filter(|e| e.status == EntryStatus::Draft)
            .count();

        let mut cash_bank_total = Money::zero(company.base_currency);
        for bal in &balances {
            if bal.code == "1000" || bal.code == "1010" {
                cash_bank_total = cash_bank_total.add(&bal.net_balance)?;
            }
        }

        let mut ar_total = Money::zero(company.base_currency);
        let mut unpaid_invoices_count = 0usize;
        for inv in &invoices {
            if matches!(
                inv.status,
                InvoiceStatus::Posted | InvoiceStatus::PartiallyPaid
            ) {
                unpaid_invoices_count += 1;
                ar_total = ar_total.add(&inv.outstanding_amount()?)?;
            }
        }

        let mut ap_total = Money::zero(company.base_currency);
        let mut unpaid_bills_count = 0usize;
        for bill in &bills {
            if matches!(bill.status, BillStatus::Posted | BillStatus::PartiallyPaid) {
                unpaid_bills_count += 1;
                ap_total = ap_total.add(&bill.outstanding_amount()?)?;
            }
        }

        Ok(Some(WorkspaceOverviewDto {
            company: CompanyDto::from(&company),
            active_accounts_count,
            total_accounts_count: accounts.len(),
            open_periods_count,
            total_periods_count: periods.len(),
            posted_entries_count,
            draft_entries_count,
            cash_and_bank_balance: cash_bank_total.amount.to_string(),
            accounts_receivable_total: ar_total.amount.to_string(),
            unpaid_invoices_count,
            accounts_payable_total: ap_total.amount.to_string(),
            unpaid_bills_count,
        }))
    }

    pub async fn setup_company(
        pool: &SqlitePool,
        input: CreateCompanyInput,
    ) -> Result<WorkspaceOverviewDto, VeltrixError> {
        let currency = Currency::from_code(&input.base_currency)?;
        let company = Company::new(
            input.name,
            input.legal_name,
            currency,
            input.fiscal_year_start_month,
            ReportingBasis::Accrual,
            TaxMode::Exclusive,
            true,
        )?;

        let fiscal_year = input.fiscal_year.unwrap_or_else(|| Utc::now().year());
        let starter_accounts = default_chart_of_accounts(company.id);
        let periods =
            generate_fiscal_year_periods(company.id, fiscal_year, company.fiscal_year_start_month)?;

        CompanyRepository::create_with_foundation(pool, &company, &starter_accounts, &periods)
            .await?;

        Ok(WorkspaceOverviewDto {
            company: CompanyDto::from(&company),
            active_accounts_count: starter_accounts.len(),
            total_accounts_count: starter_accounts.len(),
            open_periods_count: periods.len(),
            total_periods_count: periods.len(),
            posted_entries_count: 0,
            draft_entries_count: 0,
            cash_and_bank_balance: Money::zero(currency).amount.to_string(),
            accounts_receivable_total: Money::zero(currency).amount.to_string(),
            unpaid_invoices_count: 0,
            accounts_payable_total: Money::zero(currency).amount.to_string(),
            unpaid_bills_count: 0,
        })
    }
}

pub struct AccountService;

impl AccountService {
    pub async fn list_accounts(pool: &SqlitePool) -> Result<Vec<AccountDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let accounts = AccountRepository::list_by_company(pool, company.id).await?;
        Ok(accounts.iter().map(AccountDto::from).collect())
    }

    pub async fn create_account(
        pool: &SqlitePool,
        input: CreateAccountInput,
    ) -> Result<AccountDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let account_type = AccountType::from_str(&input.account_type)?;
        let account = Account::new(
            company.id,
            input.code,
            input.name,
            account_type,
            input.description,
            false,
        )?;

        AccountRepository::create(pool, &account).await?;
        Ok(AccountDto::from(&account))
    }

    pub async fn toggle_account_active(
        pool: &SqlitePool,
        account_id: &str,
        is_active: bool,
    ) -> Result<AccountDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = Uuid::parse_str(account_id)
            .map_err(|e| VeltrixError::Validation(format!("Invalid account ID: {e}")))?;

        let updated = AccountRepository::set_active(pool, company.id, id, is_active).await?;
        Ok(AccountDto::from(&updated))
    }
}

pub struct PeriodService;

impl PeriodService {
    pub async fn list_periods(pool: &SqlitePool) -> Result<Vec<AccountingPeriodDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let periods = PeriodRepository::list_by_company(pool, company.id).await?;
        Ok(periods.iter().map(AccountingPeriodDto::from).collect())
    }

    pub async fn close_period(
        pool: &SqlitePool,
        period_id: &str,
    ) -> Result<AccountingPeriodDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = Uuid::parse_str(period_id)
            .map_err(|e| VeltrixError::Validation(format!("Invalid period ID: {e}")))?;

        let closed = PeriodRepository::close_period(pool, company.id, id).await?;
        Ok(AccountingPeriodDto::from(&closed))
    }
}

pub struct JournalService;

impl JournalService {
    pub async fn list_entries(pool: &SqlitePool) -> Result<Vec<JournalEntryDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let entries = JournalRepository::list_by_company(pool, company.id).await?;
        Ok(entries.iter().map(JournalEntryDto::from_domain).collect())
    }

    pub async fn save_entry(
        pool: &SqlitePool,
        input: SaveJournalEntryInput,
    ) -> Result<JournalEntryDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let entry_date = parse_date_input(&input.entry_date, "entry date")?;
        let lines = parse_lines(input.lines)?;

        if let Some(existing_id_str) = input.entry_id {
            let entry_id = Uuid::parse_str(existing_id_str.trim())
                .map_err(|e| VeltrixError::Validation(format!("Invalid entry ID: {e}")))?;
            let updated = JournalRepository::update_draft(
                pool, company.id, entry_id, entry_date, input.memo, lines,
            )
            .await?;

            if input.post_immediately {
                let posted = JournalRepository::post_draft(pool, company.id, updated.id).await?;
                return Ok(JournalEntryDto::from_domain(&posted));
            }
            return Ok(JournalEntryDto::from_domain(&updated));
        }

        let draft = JournalEntry::new_draft(
            company.id,
            String::new(),
            entry_date,
            company.base_currency,
            input.memo,
            lines,
        )?;

        let saved = JournalRepository::create_entry(
            pool,
            draft,
            input.post_immediately,
            company.document_prefix_yearly,
        )
        .await?;

        Ok(JournalEntryDto::from_domain(&saved))
    }

    pub async fn post_draft(
        pool: &SqlitePool,
        entry_id: &str,
    ) -> Result<JournalEntryDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = Uuid::parse_str(entry_id.trim())
            .map_err(|e| VeltrixError::Validation(format!("Invalid entry ID: {e}")))?;
        let posted = JournalRepository::post_draft(pool, company.id, id).await?;
        Ok(JournalEntryDto::from_domain(&posted))
    }

    pub async fn delete_draft(pool: &SqlitePool, entry_id: &str) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = Uuid::parse_str(entry_id.trim())
            .map_err(|e| VeltrixError::Validation(format!("Invalid entry ID: {e}")))?;
        JournalRepository::delete_draft(pool, company.id, id).await
    }

    pub async fn reverse_entry(
        pool: &SqlitePool,
        entry_id: &str,
        reversal_date: &str,
    ) -> Result<JournalEntryDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = Uuid::parse_str(entry_id.trim())
            .map_err(|e| VeltrixError::Validation(format!("Invalid entry ID: {e}")))?;
        let date = parse_date_input(reversal_date, "reversal date")?;

        let (_original, reversal) = JournalRepository::reverse_entry(
            pool,
            company.id,
            id,
            date,
            company.document_prefix_yearly,
        )
        .await?;

        Ok(JournalEntryDto::from_domain(&reversal))
    }

    pub async fn get_account_balances(
        pool: &SqlitePool,
        as_of_date: Option<String>,
    ) -> Result<Vec<AccountBalanceDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let cutoff = as_of_date
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_date_input(&s, "as-of date"))
            .transpose()?;

        let rows = JournalRepository::get_account_balances(
            pool,
            company.id,
            company.base_currency,
            cutoff,
        )
        .await?;

        Ok(rows.iter().map(AccountBalanceDto::from).collect())
    }

    pub async fn get_general_ledger(
        pool: &SqlitePool,
        account_id: &str,
        start_date: Option<String>,
        end_date: Option<String>,
    ) -> Result<Vec<GeneralLedgerRowDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let acct_id = Uuid::parse_str(account_id.trim())
            .map_err(|e| VeltrixError::Validation(format!("Invalid account ID: {e}")))?;

        let start = start_date
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_date_input(&s, "start date"))
            .transpose()?;
        let end = end_date
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_date_input(&s, "end date"))
            .transpose()?;

        let rows = JournalRepository::get_general_ledger(
            pool,
            company.id,
            acct_id,
            company.base_currency,
            start,
            end,
        )
        .await?;

        Ok(rows.iter().map(GeneralLedgerRowDto::from).collect())
    }
}
