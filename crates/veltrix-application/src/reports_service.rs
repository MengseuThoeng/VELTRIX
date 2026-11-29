use crate::dtos::{JournalEntryDto, SalesInvoiceDto};
use chrono::{Datelike, NaiveDate, Utc};
use serde::Serialize;
use sqlx::SqlitePool;
use veltrix_domain::{
    BalanceSheetReport, Company, EntryStatus, InvoiceStatus, ProfitAndLossReport, ReportAccountRow,
    TrialBalanceReport, TrialBalanceRow,
};
use veltrix_infrastructure::{
    CashBankActivityReport, CompanyRepository, CustomerRepository, JournalRepository,
    ReportsRepository, SalesRepository,
};
use veltrix_shared::VeltrixError;

async fn require_active_company(pool: &SqlitePool) -> Result<Company, VeltrixError> {
    CompanyRepository::get_active(pool)
        .await?
        .ok_or_else(|| VeltrixError::NotFound("No company workspace is configured yet".into()))
}

fn parse_date(raw: &str, field: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        VeltrixError::Validation(format!(
            "Invalid date for {field}: expected YYYY-MM-DD, got '{raw}'"
        ))
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalanceRowDto {
    pub account_id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub debit_balance: String,
    pub credit_balance: String,
}

impl From<&TrialBalanceRow> for TrialBalanceRowDto {
    fn from(r: &TrialBalanceRow) -> Self {
        Self {
            account_id: r.account_id.to_string(),
            code: r.code.clone(),
            name: r.name.clone(),
            account_type: r.account_type.as_str().to_string(),
            debit_balance: r.debit_balance.amount.to_string(),
            credit_balance: r.credit_balance.amount.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialBalanceDto {
    pub as_of_date: String,
    pub currency: String,
    pub rows: Vec<TrialBalanceRowDto>,
    pub total_debits: String,
    pub total_credits: String,
    pub is_balanced: bool,
}

impl From<&TrialBalanceReport> for TrialBalanceDto {
    fn from(r: &TrialBalanceReport) -> Self {
        Self {
            as_of_date: r.as_of_date.to_string(),
            currency: r.currency.code().to_string(),
            rows: r.rows.iter().map(TrialBalanceRowDto::from).collect(),
            total_debits: r.total_debits.amount.to_string(),
            total_credits: r.total_credits.amount.to_string(),
            is_balanced: r.is_balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportAccountRowDto {
    pub account_id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub amount: String,
}

impl From<&ReportAccountRow> for ReportAccountRowDto {
    fn from(r: &ReportAccountRow) -> Self {
        Self {
            account_id: r.account_id.to_string(),
            code: r.code.clone(),
            name: r.name.clone(),
            account_type: r.account_type.as_str().to_string(),
            amount: r.amount.amount.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitAndLossDto {
    pub start_date: String,
    pub end_date: String,
    pub currency: String,
    pub revenue_rows: Vec<ReportAccountRowDto>,
    pub expense_rows: Vec<ReportAccountRowDto>,
    pub total_revenue: String,
    pub total_expenses: String,
    pub net_income: String,
}

impl From<&ProfitAndLossReport> for ProfitAndLossDto {
    fn from(r: &ProfitAndLossReport) -> Self {
        Self {
            start_date: r.start_date.to_string(),
            end_date: r.end_date.to_string(),
            currency: r.currency.code().to_string(),
            revenue_rows: r
                .revenue_rows
                .iter()
                .map(ReportAccountRowDto::from)
                .collect(),
            expense_rows: r
                .expense_rows
                .iter()
                .map(ReportAccountRowDto::from)
                .collect(),
            total_revenue: r.total_revenue.amount.to_string(),
            total_expenses: r.total_expenses.amount.to_string(),
            net_income: r.net_income.amount.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheetDto {
    pub as_of_date: String,
    pub currency: String,
    pub asset_rows: Vec<ReportAccountRowDto>,
    pub liability_rows: Vec<ReportAccountRowDto>,
    pub equity_rows: Vec<ReportAccountRowDto>,
    pub total_assets: String,
    pub total_liabilities: String,
    pub current_earnings: String,
    pub total_equity: String,
    pub total_liabilities_and_equity: String,
    pub is_balanced: bool,
}

impl From<&BalanceSheetReport> for BalanceSheetDto {
    fn from(r: &BalanceSheetReport) -> Self {
        Self {
            as_of_date: r.as_of_date.to_string(),
            currency: r.currency.code().to_string(),
            asset_rows: r.asset_rows.iter().map(ReportAccountRowDto::from).collect(),
            liability_rows: r
                .liability_rows
                .iter()
                .map(ReportAccountRowDto::from)
                .collect(),
            equity_rows: r
                .equity_rows
                .iter()
                .map(ReportAccountRowDto::from)
                .collect(),
            total_assets: r.total_assets.amount.to_string(),
            total_liabilities: r.total_liabilities.amount.to_string(),
            current_earnings: r.current_earnings.amount.to_string(),
            total_equity: r.total_equity.amount.to_string(),
            total_liabilities_and_equity: r.total_liabilities_and_equity.amount.to_string(),
            is_balanced: r.is_balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashAccountSummaryDto {
    pub account_id: String,
    pub code: String,
    pub name: String,
    pub opening_balance: String,
    pub total_inflows: String,
    pub total_outflows: String,
    pub closing_balance: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashActivityTransactionDto {
    pub entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub account_code: String,
    pub account_name: String,
    pub memo: String,
    pub inflow: String,
    pub outflow: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashBankActivityDto {
    pub start_date: String,
    pub end_date: String,
    pub currency: String,
    pub accounts: Vec<CashAccountSummaryDto>,
    pub transactions: Vec<CashActivityTransactionDto>,
    pub total_cash_closing: String,
}

impl From<&CashBankActivityReport> for CashBankActivityDto {
    fn from(r: &CashBankActivityReport) -> Self {
        Self {
            start_date: r.start_date.to_string(),
            end_date: r.end_date.to_string(),
            currency: r.currency.code().to_string(),
            accounts: r
                .accounts
                .iter()
                .map(|a| CashAccountSummaryDto {
                    account_id: a.account_id.to_string(),
                    code: a.code.clone(),
                    name: a.name.clone(),
                    opening_balance: a.opening_balance.amount.to_string(),
                    total_inflows: a.total_inflows.amount.to_string(),
                    total_outflows: a.total_outflows.amount.to_string(),
                    closing_balance: a.closing_balance.amount.to_string(),
                })
                .collect(),
            transactions: r
                .transactions
                .iter()
                .map(|t| CashActivityTransactionDto {
                    entry_id: t.entry_id.to_string(),
                    entry_number: t.entry_number.clone(),
                    entry_date: t.entry_date.to_string(),
                    account_code: t.account_code.clone(),
                    account_name: t.account_name.clone(),
                    memo: t.memo.clone(),
                    inflow: t.inflow.amount.to_string(),
                    outflow: t.outflow.amount.to_string(),
                })
                .collect(),
            total_cash_closing: r.total_cash_closing.amount.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutstandingInvoiceSummaryDto {
    pub invoice: SalesInvoiceDto,
    pub customer_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummaryDto {
    pub as_of_date: String,
    pub period_start: String,
    pub period_end: String,
    pub currency: String,
    pub period_income: String,
    pub period_expenses: String,
    pub period_net_income: String,
    pub recent_transactions: Vec<JournalEntryDto>,
    pub outstanding_invoices: Vec<OutstandingInvoiceSummaryDto>,
}

pub struct ReportsService;

impl ReportsService {
    pub async fn get_trial_balance(
        pool: &SqlitePool,
        as_of_date: Option<String>,
    ) -> Result<TrialBalanceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let date = match as_of_date.filter(|s| !s.trim().is_empty()) {
            Some(s) => parse_date(&s, "as-of date")?,
            None => Utc::now().date_naive(),
        };
        let report =
            ReportsRepository::get_trial_balance(pool, company.id, company.base_currency, date)
                .await?;
        Ok(TrialBalanceDto::from(&report))
    }

    pub async fn get_profit_and_loss(
        pool: &SqlitePool,
        start_date: String,
        end_date: String,
    ) -> Result<ProfitAndLossDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let start = parse_date(&start_date, "start date")?;
        let end = parse_date(&end_date, "end date")?;
        let report = ReportsRepository::get_profit_and_loss(
            pool,
            company.id,
            company.base_currency,
            start,
            end,
        )
        .await?;
        Ok(ProfitAndLossDto::from(&report))
    }

    pub async fn get_balance_sheet(
        pool: &SqlitePool,
        as_of_date: Option<String>,
    ) -> Result<BalanceSheetDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let date = match as_of_date.filter(|s| !s.trim().is_empty()) {
            Some(s) => parse_date(&s, "as-of date")?,
            None => Utc::now().date_naive(),
        };
        let report =
            ReportsRepository::get_balance_sheet(pool, company.id, company.base_currency, date)
                .await?;
        Ok(BalanceSheetDto::from(&report))
    }

    pub async fn get_cash_bank_activity(
        pool: &SqlitePool,
        start_date: String,
        end_date: String,
    ) -> Result<CashBankActivityDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let start = parse_date(&start_date, "start date")?;
        let end = parse_date(&end_date, "end date")?;
        let report = ReportsRepository::get_cash_bank_activity(
            pool,
            company.id,
            company.base_currency,
            start,
            end,
        )
        .await?;
        Ok(CashBankActivityDto::from(&report))
    }

    pub async fn export_report_csv(
        pool: &SqlitePool,
        report_type: &str,
        start_date: Option<String>,
        end_date: Option<String>,
        as_of_date: Option<String>,
    ) -> Result<String, VeltrixError> {
        let company = require_active_company(pool).await?;
        let today = Utc::now().date_naive();

        match report_type.trim().to_lowercase().as_str() {
            "trial_balance" => {
                let date = as_of_date
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| parse_date(&s, "as-of date"))
                    .transpose()?
                    .unwrap_or(today);
                let report = ReportsRepository::get_trial_balance(
                    pool,
                    company.id,
                    company.base_currency,
                    date,
                )
                .await?;
                Ok(report.to_csv())
            }
            "profit_and_loss" => {
                let start = start_date
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| parse_date(&s, "start date"))
                    .transpose()?
                    .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap());
                let end = end_date
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| parse_date(&s, "end date"))
                    .transpose()?
                    .unwrap_or(today);
                let report = ReportsRepository::get_profit_and_loss(
                    pool,
                    company.id,
                    company.base_currency,
                    start,
                    end,
                )
                .await?;
                Ok(report.to_csv())
            }
            "balance_sheet" => {
                let date = as_of_date
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| parse_date(&s, "as-of date"))
                    .transpose()?
                    .unwrap_or(today);
                let report = ReportsRepository::get_balance_sheet(
                    pool,
                    company.id,
                    company.base_currency,
                    date,
                )
                .await?;
                Ok(report.to_csv())
            }
            other => Err(VeltrixError::Validation(format!(
                "Unsupported report export type: {other}"
            ))),
        }
    }

    pub async fn get_dashboard_summary(
        pool: &SqlitePool,
    ) -> Result<DashboardSummaryDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let today = Utc::now().date_naive();
        let period_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today);

        let pnl = ReportsRepository::get_profit_and_loss(
            pool,
            company.id,
            company.base_currency,
            period_start,
            today,
        )
        .await?;

        let entries = JournalRepository::list_by_company(pool, company.id).await?;
        let recent_transactions: Vec<JournalEntryDto> = entries
            .iter()
            .filter(|e| matches!(e.status, EntryStatus::Posted | EntryStatus::Reversed))
            .take(5)
            .map(JournalEntryDto::from_domain)
            .collect();

        let customers = CustomerRepository::list_by_company(pool, company.id).await?;
        let invoices = SalesRepository::list_invoices(pool, company.id).await?;
        let outstanding_invoices: Vec<OutstandingInvoiceSummaryDto> = invoices
            .iter()
            .filter(|i| {
                matches!(
                    i.status,
                    InvoiceStatus::Posted | InvoiceStatus::PartiallyPaid
                )
            })
            .take(5)
            .map(|inv| {
                let cname = customers
                    .iter()
                    .find(|c| c.id == inv.customer_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Customer".to_string());
                OutstandingInvoiceSummaryDto {
                    invoice: SalesInvoiceDto::from_domain(inv),
                    customer_name: cname,
                }
            })
            .collect();

        Ok(DashboardSummaryDto {
            as_of_date: today.to_string(),
            period_start: period_start.to_string(),
            period_end: today.to_string(),
            currency: company.base_currency.code().to_string(),
            period_income: pnl.total_revenue.amount.to_string(),
            period_expenses: pnl.total_expenses.amount.to_string(),
            period_net_income: pnl.net_income.amount.to_string(),
            recent_transactions,
            outstanding_invoices,
        })
    }
}
