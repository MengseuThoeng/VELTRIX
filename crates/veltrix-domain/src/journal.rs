use crate::accounts::Account;
use crate::periods::{ensure_posting_allowed, AccountingPeriod};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_shared::{Currency, Money, VeltrixError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryStatus {
    Draft,
    Posted,
    Reversed,
}

impl EntryStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Posted => "posted",
            Self::Reversed => "reversed",
        }
    }
}

impl FromStr for EntryStatus {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "posted" => Ok(Self::Posted),
            "reversed" => Ok(Self::Reversed),
            other => Err(VeltrixError::Validation(format!(
                "Invalid journal entry status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    pub id: Uuid,
    pub journal_entry_id: Uuid,
    pub line_number: u32,
    pub account_id: Uuid,
    pub debit: Money,
    pub credit: Money,
    pub description: Option<String>,
}

impl JournalLine {
    pub fn new(
        journal_entry_id: Uuid,
        line_number: u32,
        account_id: Uuid,
        debit_amount: Decimal,
        credit_amount: Decimal,
        currency: Currency,
        description: Option<String>,
    ) -> Result<Self, VeltrixError> {
        let debit = Money::new(debit_amount, currency);
        let credit = Money::new(credit_amount, currency);

        if debit.is_negative() || credit.is_negative() {
            return Err(VeltrixError::Validation(
                "Debit and credit amounts cannot be negative".to_string(),
            ));
        }
        if debit.is_zero() && credit.is_zero() {
            return Err(VeltrixError::Validation(
                "Each journal line must have either a positive debit or credit amount".to_string(),
            ));
        }
        if !debit.is_zero() && !credit.is_zero() {
            return Err(VeltrixError::Validation(
                "A single journal line cannot contain both debit and credit amounts".to_string(),
            ));
        }

        let clean_desc = description
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            id: Uuid::new_v4(),
            journal_entry_id,
            line_number,
            account_id,
            debit,
            credit,
            description: clean_desc,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: Uuid,
    pub company_id: Uuid,
    pub entry_number: String,
    pub entry_date: NaiveDate,
    pub status: EntryStatus,
    pub currency: Currency,
    pub memo: String,
    pub source_type: Option<String>,
    pub source_id: Option<Uuid>,
    pub reversal_of_id: Option<Uuid>,
    pub reversed_by_id: Option<Uuid>,
    pub posted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub lines: Vec<JournalLine>,
}

impl JournalEntry {
    pub fn new_draft(
        company_id: Uuid,
        entry_number: String,
        entry_date: NaiveDate,
        currency: Currency,
        memo: String,
        lines_input: Vec<(Uuid, Decimal, Decimal, Option<String>)>,
    ) -> Result<Self, VeltrixError> {
        let clean_memo = memo.trim();
        if clean_memo.is_empty() {
            return Err(VeltrixError::Validation(
                "Journal entry memo cannot be empty".to_string(),
            ));
        }

        let id = Uuid::new_v4();
        let now = Utc::now();
        let mut lines = Vec::with_capacity(lines_input.len());

        for (idx, (account_id, debit, credit, desc)) in lines_input.into_iter().enumerate() {
            lines.push(JournalLine::new(
                id,
                (idx + 1) as u32,
                account_id,
                debit,
                credit,
                currency,
                desc,
            )?);
        }

        let entry = Self {
            id,
            company_id,
            entry_number,
            entry_date,
            status: EntryStatus::Draft,
            currency,
            memo: clean_memo.to_string(),
            source_type: Some("manual".to_string()),
            source_id: None,
            reversal_of_id: None,
            reversed_by_id: None,
            posted_at: None,
            created_at: now,
            updated_at: now,
            lines,
        };

        if entry.lines.is_empty() {
            return Err(VeltrixError::Validation(
                "Journal entry must contain at least one line".to_string(),
            ));
        }

        Ok(entry)
    }

    pub fn total_debit(&self) -> Result<Money, VeltrixError> {
        let mut total = Money::zero(self.currency);
        for line in &self.lines {
            total = total.add(&line.debit)?;
        }
        Ok(total)
    }

    pub fn total_credit(&self) -> Result<Money, VeltrixError> {
        let mut total = Money::zero(self.currency);
        for line in &self.lines {
            total = total.add(&line.credit)?;
        }
        Ok(total)
    }

    /// Validates the fundamental double-entry invariant:
    /// 1. At least 2 lines.
    /// 2. Consistent currency across all lines.
    /// 3. Non-negative, single-sided non-zero lines.
    /// 4. Total debits == total credits.
    pub fn validate_double_entry(&self) -> Result<(), VeltrixError> {
        if self.lines.len() < 2 {
            return Err(VeltrixError::AccountingInvariant(
                "A posted journal entry must contain at least 2 lines".to_string(),
            ));
        }

        let mut total_debit = Money::zero(self.currency);
        let mut total_credit = Money::zero(self.currency);

        for line in &self.lines {
            if line.debit.currency != self.currency || line.credit.currency != self.currency {
                return Err(VeltrixError::CurrencyMismatch {
                    expected: self.currency.code(),
                    actual: if line.debit.currency != self.currency {
                        line.debit.currency.code()
                    } else {
                        line.credit.currency.code()
                    },
                });
            }
            if line.debit.is_negative() || line.credit.is_negative() {
                return Err(VeltrixError::Validation(
                    "Debit and credit amounts cannot be negative".to_string(),
                ));
            }
            if line.debit.is_zero() && line.credit.is_zero() {
                return Err(VeltrixError::Validation(
                    "Each line must have either a debit or a credit amount".to_string(),
                ));
            }
            if !line.debit.is_zero() && !line.credit.is_zero() {
                return Err(VeltrixError::Validation(
                    "A single line cannot have both debit and credit amounts".to_string(),
                ));
            }

            total_debit = total_debit.add(&line.debit)?;
            total_credit = total_credit.add(&line.credit)?;
        }

        if total_debit != total_credit {
            return Err(VeltrixError::AccountingInvariant(format!(
                "Unbalanced entry: total debits ({} {}) do not equal total credits ({} {})",
                total_debit.amount, self.currency, total_credit.amount, self.currency
            )));
        }

        Ok(())
    }

    /// Validates all preconditions required to post a Draft journal entry:
    /// - Entry must be in Draft status
    /// - Entry passes double-entry balancing
    /// - All referenced accounts belong to the company and are active
    /// - Entry date falls within an Open accounting period
    pub fn validate_for_posting(
        &self,
        company_accounts: &[Account],
        periods: &[AccountingPeriod],
    ) -> Result<(), VeltrixError> {
        if self.status != EntryStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(format!(
                "Only draft entries can be posted (current status: {})",
                self.status.as_str()
            )));
        }

        self.validate_double_entry()?;

        let active_ids: HashSet<Uuid> = company_accounts
            .iter()
            .filter(|a| a.company_id == self.company_id && a.is_active)
            .map(|a| a.id)
            .collect();

        for line in &self.lines {
            if !active_ids.contains(&line.account_id) {
                return Err(VeltrixError::Validation(format!(
                    "Account {} is either missing, belongs to another company, or is inactive",
                    line.account_id
                )));
            }
        }

        ensure_posting_allowed(self.entry_date, periods)?;
        Ok(())
    }

    /// Creates a posted reversal entry that mirrors and offsets a posted entry,
    /// preserving bidirectional traceability.
    pub fn build_reversal(
        &self,
        reversal_entry_number: String,
        reversal_date: NaiveDate,
        company_accounts: &[Account],
        periods: &[AccountingPeriod],
    ) -> Result<Self, VeltrixError> {
        if self.status != EntryStatus::Posted {
            return Err(VeltrixError::InvalidStateTransition(format!(
                "Only posted entries can be reversed (current status: {})",
                self.status.as_str()
            )));
        }
        if self.reversed_by_id.is_some() {
            return Err(VeltrixError::InvalidStateTransition(
                "This journal entry has already been reversed".to_string(),
            ));
        }

        let company_account_ids: HashSet<Uuid> = company_accounts
            .iter()
            .filter(|a| a.company_id == self.company_id)
            .map(|a| a.id)
            .collect();

        for line in &self.lines {
            if !company_account_ids.contains(&line.account_id) {
                return Err(VeltrixError::Validation(format!(
                    "Referenced account {} does not belong to company",
                    line.account_id
                )));
            }
        }

        ensure_posting_allowed(reversal_date, periods)?;

        let reversal_id = Uuid::new_v4();
        let now = Utc::now();

        let reversal_lines: Vec<JournalLine> = self
            .lines
            .iter()
            .enumerate()
            .map(|(idx, line)| JournalLine {
                id: Uuid::new_v4(),
                journal_entry_id: reversal_id,
                line_number: (idx + 1) as u32,
                account_id: line.account_id,
                debit: line.credit,
                credit: line.debit,
                description: line.description.clone(),
            })
            .collect();

        let reversal = Self {
            id: reversal_id,
            company_id: self.company_id,
            entry_number: reversal_entry_number,
            entry_date: reversal_date,
            status: EntryStatus::Posted,
            currency: self.currency,
            memo: format!("Reversal of {}: {}", self.entry_number, self.memo),
            source_type: Some("reversal".to_string()),
            source_id: Some(self.id),
            reversal_of_id: Some(self.id),
            reversed_by_id: None,
            posted_at: Some(now),
            created_at: now,
            updated_at: now,
            lines: reversal_lines,
        };

        reversal.validate_double_entry()?;
        Ok(reversal)
    }
}
