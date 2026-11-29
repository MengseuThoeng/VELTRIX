use crate::accounts::{AccountType, NormalBalance};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use veltrix_shared::{Currency, Money, VeltrixError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportAccountRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalanceRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub debit_balance: Money,
    pub credit_balance: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalanceReport {
    pub as_of_date: NaiveDate,
    pub currency: Currency,
    pub rows: Vec<TrialBalanceRow>,
    pub total_debits: Money,
    pub total_credits: Money,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfitAndLossReport {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub currency: Currency,
    pub revenue_rows: Vec<ReportAccountRow>,
    pub expense_rows: Vec<ReportAccountRow>,
    pub total_revenue: Money,
    pub total_expenses: Money,
    pub net_income: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceSheetReport {
    pub as_of_date: NaiveDate,
    pub currency: Currency,
    pub asset_rows: Vec<ReportAccountRow>,
    pub liability_rows: Vec<ReportAccountRow>,
    pub equity_rows: Vec<ReportAccountRow>,
    pub total_assets: Money,
    pub total_liabilities: Money,
    pub current_earnings: Money,
    pub total_equity: Money,
    pub total_liabilities_and_equity: Money,
    pub is_balanced: bool,
}

/// Escapes a CSV cell according to RFC 4180.
pub fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

/// Converts raw net debit/credit totals into a single Trial Balance debit or credit column.
pub fn build_trial_balance_report(
    as_of_date: NaiveDate,
    currency: Currency,
    raw_accounts: Vec<(Uuid, String, String, AccountType, Money, Money)>,
) -> Result<TrialBalanceReport, VeltrixError> {
    let mut rows = Vec::new();
    let mut total_debits = Money::zero(currency);
    let mut total_credits = Money::zero(currency);

    for (account_id, code, name, account_type, debits, credits) in raw_accounts {
        let net_minor = debits.to_minor_units()? - credits.to_minor_units()?;
        if net_minor == 0 {
            continue;
        }
        let (debit_balance, credit_balance) = if net_minor > 0 {
            (
                Money::from_minor_units(net_minor, currency),
                Money::zero(currency),
            )
        } else {
            (
                Money::zero(currency),
                Money::from_minor_units(-net_minor, currency),
            )
        };

        total_debits = total_debits.add(&debit_balance)?;
        total_credits = total_credits.add(&credit_balance)?;

        rows.push(TrialBalanceRow {
            account_id,
            code,
            name,
            account_type,
            debit_balance,
            credit_balance,
        });
    }

    Ok(TrialBalanceReport {
        as_of_date,
        currency,
        rows,
        total_debits,
        total_credits,
        is_balanced: total_debits == total_credits,
    })
}

pub fn build_profit_and_loss_report(
    start_date: NaiveDate,
    end_date: NaiveDate,
    currency: Currency,
    raw_accounts: Vec<(Uuid, String, String, AccountType, Money, Money)>,
) -> Result<ProfitAndLossReport, VeltrixError> {
    if end_date < start_date {
        return Err(VeltrixError::Validation(
            "Report end date cannot be earlier than start date".to_string(),
        ));
    }

    let mut revenue_rows = Vec::new();
    let mut expense_rows = Vec::new();
    let mut total_revenue = Money::zero(currency);
    let mut total_expenses = Money::zero(currency);

    for (account_id, code, name, account_type, debits, credits) in raw_accounts {
        let debit_m = debits.to_minor_units()?;
        let credit_m = credits.to_minor_units()?;
        match account_type {
            AccountType::Revenue => {
                let net_m = credit_m - debit_m;
                if net_m != 0 {
                    let amount = Money::from_minor_units(net_m, currency);
                    total_revenue = total_revenue.add(&amount)?;
                    revenue_rows.push(ReportAccountRow {
                        account_id,
                        code,
                        name,
                        account_type,
                        amount,
                    });
                }
            }
            AccountType::Expense => {
                let net_m = debit_m - credit_m;
                if net_m != 0 {
                    let amount = Money::from_minor_units(net_m, currency);
                    total_expenses = total_expenses.add(&amount)?;
                    expense_rows.push(ReportAccountRow {
                        account_id,
                        code,
                        name,
                        account_type,
                        amount,
                    });
                }
            }
            _ => {}
        }
    }

    let net_income = total_revenue.sub(&total_expenses)?;
    Ok(ProfitAndLossReport {
        start_date,
        end_date,
        currency,
        revenue_rows,
        expense_rows,
        total_revenue,
        total_expenses,
        net_income,
    })
}

pub fn build_balance_sheet_report(
    as_of_date: NaiveDate,
    currency: Currency,
    raw_accounts: Vec<(Uuid, String, String, AccountType, Money, Money)>,
) -> Result<BalanceSheetReport, VeltrixError> {
    let mut asset_rows = Vec::new();
    let mut liability_rows = Vec::new();
    let mut equity_rows = Vec::new();

    let mut total_assets = Money::zero(currency);
    let mut total_liabilities = Money::zero(currency);
    let mut total_equity_accounts = Money::zero(currency);
    let mut total_revenue = Money::zero(currency);
    let mut total_expenses = Money::zero(currency);

    for (account_id, code, name, account_type, debits, credits) in raw_accounts {
        let debit_m = debits.to_minor_units()?;
        let credit_m = credits.to_minor_units()?;
        let net_m = match account_type.normal_balance() {
            NormalBalance::Debit => debit_m - credit_m,
            NormalBalance::Credit => credit_m - debit_m,
        };
        let amount = Money::from_minor_units(net_m, currency);

        match account_type {
            AccountType::Asset => {
                if !amount.is_zero() {
                    total_assets = total_assets.add(&amount)?;
                    asset_rows.push(ReportAccountRow {
                        account_id,
                        code,
                        name,
                        account_type,
                        amount,
                    });
                }
            }
            AccountType::Liability => {
                if !amount.is_zero() {
                    total_liabilities = total_liabilities.add(&amount)?;
                    liability_rows.push(ReportAccountRow {
                        account_id,
                        code,
                        name,
                        account_type,
                        amount,
                    });
                }
            }
            AccountType::Equity => {
                if !amount.is_zero() {
                    total_equity_accounts = total_equity_accounts.add(&amount)?;
                    equity_rows.push(ReportAccountRow {
                        account_id,
                        code,
                        name,
                        account_type,
                        amount,
                    });
                }
            }
            AccountType::Revenue => {
                total_revenue = total_revenue.add(&amount)?;
            }
            AccountType::Expense => {
                total_expenses = total_expenses.add(&amount)?;
            }
        }
    }

    let current_earnings = total_revenue.sub(&total_expenses)?;
    let total_equity = total_equity_accounts.add(&current_earnings)?;
    let total_liabilities_and_equity = total_liabilities.add(&total_equity)?;

    Ok(BalanceSheetReport {
        as_of_date,
        currency,
        asset_rows,
        liability_rows,
        equity_rows,
        total_assets,
        total_liabilities,
        current_earnings,
        total_equity,
        total_liabilities_and_equity,
        is_balanced: total_assets == total_liabilities_and_equity,
    })
}

impl TrialBalanceReport {
    pub fn to_csv(&self) -> String {
        let mut out = format!(
            "Trial Balance as of {}\nCode,Account,Type,Debit ({}),Credit ({})\n",
            self.as_of_date, self.currency, self.currency
        );
        for row in &self.rows {
            out.push_str(&format!(
                "{},{},{},{},{}\n",
                csv_escape(&row.code),
                csv_escape(&row.name),
                csv_escape(row.account_type.as_str()),
                row.debit_balance.amount,
                row.credit_balance.amount,
            ));
        }
        out.push_str(&format!(
            "TOTAL,,,{},{}\n",
            self.total_debits.amount, self.total_credits.amount
        ));
        out
    }
}

impl ProfitAndLossReport {
    pub fn to_csv(&self) -> String {
        let mut out = format!(
            "Profit & Loss ({} to {})\nSection,Code,Account,Amount ({})\n",
            self.start_date, self.end_date, self.currency
        );
        for r in &self.revenue_rows {
            out.push_str(&format!(
                "Revenue,{},{},{}\n",
                csv_escape(&r.code),
                csv_escape(&r.name),
                r.amount.amount
            ));
        }
        out.push_str(&format!("Total Revenue,,,{}\n", self.total_revenue.amount));
        for e in &self.expense_rows {
            out.push_str(&format!(
                "Expense,{},{},{}\n",
                csv_escape(&e.code),
                csv_escape(&e.name),
                e.amount.amount
            ));
        }
        out.push_str(&format!(
            "Total Expenses,,,{}\n",
            self.total_expenses.amount
        ));
        out.push_str(&format!("Net Income,,,{}\n", self.net_income.amount));
        out
    }
}

impl BalanceSheetReport {
    pub fn to_csv(&self) -> String {
        let mut out = format!(
            "Balance Sheet as of {}\nSection,Code,Account,Amount ({})\n",
            self.as_of_date, self.currency
        );
        for a in &self.asset_rows {
            out.push_str(&format!(
                "Assets,{},{},{}\n",
                csv_escape(&a.code),
                csv_escape(&a.name),
                a.amount.amount
            ));
        }
        out.push_str(&format!("Total Assets,,,{}\n", self.total_assets.amount));
        for l in &self.liability_rows {
            out.push_str(&format!(
                "Liabilities,{},{},{}\n",
                csv_escape(&l.code),
                csv_escape(&l.name),
                l.amount.amount
            ));
        }
        out.push_str(&format!(
            "Total Liabilities,,,{}\n",
            self.total_liabilities.amount
        ));
        for e in &self.equity_rows {
            out.push_str(&format!(
                "Equity,{},{},{}\n",
                csv_escape(&e.code),
                csv_escape(&e.name),
                e.amount.amount
            ));
        }
        out.push_str(&format!(
            "Current Period Earnings,,,{}\n",
            self.current_earnings.amount
        ));
        out.push_str(&format!("Total Equity,,,{}\n", self.total_equity.amount));
        out.push_str(&format!(
            "Total Liabilities & Equity,,,{}\n",
            self.total_liabilities_and_equity.amount
        ));
        out
    }
}
