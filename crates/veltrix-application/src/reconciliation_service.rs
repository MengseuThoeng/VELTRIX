use crate::dtos::{
    CsvMatchResultDto, ReconciliationDto, ReconciliationLineDto, ReconciliationWorkspaceDto,
    StartReconciliationInput, UnmatchedBankRowDto,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{match_rows, parse_bank_csv, AccountType, Company, LedgerCandidate};
use veltrix_infrastructure::{
    AccountRepository, CompanyRepository, ReconciliationRepository, ReconciliationRow,
};
use veltrix_shared::{Money, VeltrixError};

async fn require_active_company(pool: &SqlitePool) -> Result<Company, VeltrixError> {
    CompanyRepository::get_active(pool)
        .await?
        .ok_or_else(|| VeltrixError::NotFound("No company workspace is configured yet".into()))
}

fn money_str(minor: i64, company: &Company) -> String {
    Money::from_minor_units(minor, company.base_currency)
        .amount
        .to_string()
}

fn parse_date(raw: &str, field: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        VeltrixError::Validation(format!(
            "Invalid date for {field}: expected YYYY-MM-DD, got '{raw}'"
        ))
    })
}

fn to_dto(row: &ReconciliationRow, company: &Company) -> ReconciliationDto {
    ReconciliationDto {
        id: row.id.clone(),
        account_id: row.account_id.clone(),
        statement_date: row.statement_date.clone(),
        ending_balance: money_str(row.ending_balance_minor, company),
        status: row.status.clone(),
        completed_at: row.completed_at.clone(),
    }
}

async fn build_workspace(
    pool: &SqlitePool,
    company: &Company,
    rec: &ReconciliationRow,
) -> Result<ReconciliationWorkspaceDto, VeltrixError> {
    let lines = ReconciliationRepository::lines_for(pool, company.id, rec).await?;
    let opening = ReconciliationRepository::prior_cleared_total(pool, company.id, rec).await?;
    let cleared_total: i64 = lines
        .iter()
        .filter(|l| l.cleared)
        .map(|l| l.amount_minor)
        .sum();
    let difference = rec.ending_balance_minor - (opening + cleared_total);

    Ok(ReconciliationWorkspaceDto {
        reconciliation: to_dto(rec, company),
        opening_balance: money_str(opening, company),
        cleared_total: money_str(cleared_total, company),
        difference: money_str(difference, company),
        can_complete: rec.status == "draft" && difference == 0,
        lines: lines
            .into_iter()
            .map(|l| ReconciliationLineDto {
                journal_line_id: l.journal_line_id,
                entry_number: l.entry_number,
                entry_date: l.entry_date,
                memo: l.memo,
                amount: money_str(l.amount_minor, company),
                cleared: l.cleared,
            })
            .collect(),
    })
}

pub struct ReconciliationService;

impl ReconciliationService {
    pub async fn list(pool: &SqlitePool) -> Result<Vec<ReconciliationDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rows = ReconciliationRepository::list(pool, company.id).await?;
        Ok(rows.iter().map(|r| to_dto(r, &company)).collect())
    }

    pub async fn start(
        pool: &SqlitePool,
        input: StartReconciliationInput,
    ) -> Result<ReconciliationWorkspaceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let account_id = Uuid::parse_str(input.account_id.trim())
            .map_err(|_| VeltrixError::Validation("Invalid account selection".into()))?;
        let date = parse_date(&input.statement_date, "statement date")?;

        let accounts = AccountRepository::list_by_company(pool, company.id).await?;
        let account = accounts
            .into_iter()
            .find(|a| a.id == account_id)
            .ok_or_else(|| VeltrixError::NotFound("Account not found".into()))?;
        if account.account_type != AccountType::Asset {
            return Err(VeltrixError::Validation(
                "Only asset accounts (cash and bank) can be reconciled".into(),
            ));
        }

        let raw = input.ending_balance.trim();
        let ending = Decimal::from_str(raw).map_err(|_| {
            VeltrixError::Validation(format!("Invalid ending balance '{}'", input.ending_balance))
        })?;
        let ending_minor = Money::new(ending, company.base_currency).to_minor_units()?;

        let rec = ReconciliationRepository::create(
            pool,
            company.id,
            account_id,
            &date.format("%Y-%m-%d").to_string(),
            ending_minor,
        )
        .await?;
        build_workspace(pool, &company, &rec).await
    }

    pub async fn workspace(
        pool: &SqlitePool,
        reconciliation_id: &str,
    ) -> Result<ReconciliationWorkspaceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rec = ReconciliationRepository::get(pool, company.id, reconciliation_id).await?;
        build_workspace(pool, &company, &rec).await
    }

    pub async fn set_line_cleared(
        pool: &SqlitePool,
        reconciliation_id: &str,
        journal_line_id: &str,
        cleared: bool,
    ) -> Result<ReconciliationWorkspaceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rec = ReconciliationRepository::get(pool, company.id, reconciliation_id).await?;
        ReconciliationRepository::set_cleared(pool, company.id, &rec, journal_line_id, cleared)
            .await?;
        build_workspace(pool, &company, &rec).await
    }

    /// Parses a bank CSV and ticks every ledger line it can match exactly
    /// (same amount, date within 3 days). Unmatched bank rows are returned so
    /// the user can investigate them; nothing is created in the ledger.
    pub async fn import_csv(
        pool: &SqlitePool,
        reconciliation_id: &str,
        csv_text: &str,
    ) -> Result<CsvMatchResultDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rec = ReconciliationRepository::get(pool, company.id, reconciliation_id).await?;
        if rec.status != "draft" {
            return Err(VeltrixError::InvalidStateTransition(
                "Completed reconciliations cannot be modified".into(),
            ));
        }
        let rows = parse_bank_csv(csv_text, company.base_currency)?;

        let lines = ReconciliationRepository::lines_for(pool, company.id, &rec).await?;
        let candidates: Vec<LedgerCandidate> = lines
            .iter()
            .filter(|l| !l.cleared)
            .filter_map(|l| {
                NaiveDate::parse_from_str(&l.entry_date, "%Y-%m-%d")
                    .ok()
                    .map(|date| LedgerCandidate {
                        id: l.journal_line_id.clone(),
                        date,
                        amount_minor: l.amount_minor,
                    })
            })
            .collect();

        let matches = match_rows(&rows, &candidates);
        let mut matched = 0usize;
        let mut unmatched = Vec::new();
        for (row, found) in rows.iter().zip(matches) {
            match found {
                Some(line_id) => {
                    ReconciliationRepository::set_cleared(pool, company.id, &rec, &line_id, true)
                        .await?;
                    matched += 1;
                }
                None => unmatched.push(UnmatchedBankRowDto {
                    source_line: row.source_line,
                    date: row.date.format("%Y-%m-%d").to_string(),
                    description: row.description.clone(),
                    amount: money_str(row.amount_minor, &company),
                }),
            }
        }

        Ok(CsvMatchResultDto {
            matched,
            unmatched,
            workspace: build_workspace(pool, &company, &rec).await?,
        })
    }

    pub async fn complete(
        pool: &SqlitePool,
        reconciliation_id: &str,
    ) -> Result<ReconciliationWorkspaceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rec = ReconciliationRepository::get(pool, company.id, reconciliation_id).await?;
        let ws = build_workspace(pool, &company, &rec).await?;
        if !ws.can_complete {
            return Err(VeltrixError::Validation(format!(
                "The difference must be 0 to complete the reconciliation (currently {})",
                ws.difference
            )));
        }
        let summary = format!(
            "Completed bank reconciliation to statement {} (ending balance {})",
            rec.statement_date, ws.reconciliation.ending_balance
        );
        ReconciliationRepository::complete(pool, company.id, &rec, &summary).await?;
        Self::workspace(pool, reconciliation_id).await
    }

    pub async fn discard(pool: &SqlitePool, reconciliation_id: &str) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        ReconciliationRepository::delete_draft(pool, company.id, reconciliation_id).await
    }
}
