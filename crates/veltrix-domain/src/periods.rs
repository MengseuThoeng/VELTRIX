use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeriodStatus {
    Open,
    Closed,
}

impl PeriodStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }
}

impl FromStr for PeriodStatus {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "open" => Ok(Self::Open),
            "closed" => Ok(Self::Closed),
            other => Err(VeltrixError::Validation(format!(
                "Invalid period status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountingPeriod {
    pub id: Uuid,
    pub company_id: Uuid,
    pub fiscal_year: i32,
    pub period_number: u32,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub status: PeriodStatus,
}

impl AccountingPeriod {
    pub fn contains_date(&self, date: NaiveDate) -> bool {
        date >= self.start_date && date <= self.end_date
    }

    pub fn close(&mut self) -> Result<(), VeltrixError> {
        if self.status == PeriodStatus::Closed {
            return Err(VeltrixError::InvalidStateTransition(format!(
                "Accounting period {} is already closed",
                self.name
            )));
        }
        self.status = PeriodStatus::Closed;
        Ok(())
    }
}

/// Generates 12 consecutive monthly accounting periods starting on `start_year`-`start_month`-01.
pub fn generate_fiscal_year_periods(
    company_id: Uuid,
    fiscal_year: i32,
    start_month: u32,
) -> Result<Vec<AccountingPeriod>, VeltrixError> {
    if !(1..=12).contains(&start_month) {
        return Err(VeltrixError::Validation(
            "Fiscal start month must be between 1 and 12".to_string(),
        ));
    }

    let mut periods = Vec::with_capacity(12);
    for idx in 0..12_u32 {
        let zero_based_month = (start_month - 1) + idx;
        let calendar_year = fiscal_year + (zero_based_month / 12) as i32;
        let calendar_month = (zero_based_month % 12) + 1;

        let start_date = NaiveDate::from_ymd_opt(calendar_year, calendar_month, 1)
            .ok_or_else(|| VeltrixError::Validation("Invalid period start date".to_string()))?;

        let next_month_start = if calendar_month == 12 {
            NaiveDate::from_ymd_opt(calendar_year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(calendar_year, calendar_month + 1, 1)
        }
        .ok_or_else(|| VeltrixError::Validation("Invalid period end date".to_string()))?;

        let end_date = next_month_start - Duration::days(1);

        periods.push(AccountingPeriod {
            id: Uuid::new_v4(),
            company_id,
            fiscal_year,
            period_number: idx + 1,
            name: format!("{:04}-{:02}", start_date.year(), start_date.month()),
            start_date,
            end_date,
            status: PeriodStatus::Open,
        });
    }

    Ok(periods)
}

/// Enforces hard-lock period policy: posting is permitted only if a matching Open period covers `date`.
pub fn ensure_posting_allowed(
    date: NaiveDate,
    periods: &[AccountingPeriod],
) -> Result<&AccountingPeriod, VeltrixError> {
    let matching = periods
        .iter()
        .find(|p| p.contains_date(date))
        .ok_or_else(|| {
            VeltrixError::LockedPeriod(format!("No accounting period exists covering date {date}"))
        })?;

    if matching.status == PeriodStatus::Closed {
        return Err(VeltrixError::LockedPeriod(format!(
            "Accounting period {} ({} to {}) is closed; corrections must be posted to an open period",
            matching.name, matching.start_date, matching.end_date
        )));
    }

    Ok(matching)
}
