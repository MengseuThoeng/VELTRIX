use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;
use veltrix_shared::{Currency, VeltrixError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportingBasis {
    Accrual,
    Cash,
}

impl ReportingBasis {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Accrual => "accrual",
            Self::Cash => "cash",
        }
    }
}

impl FromStr for ReportingBasis {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "accrual" => Ok(Self::Accrual),
            "cash" => Ok(Self::Cash),
            other => Err(VeltrixError::Validation(format!(
                "Invalid reporting basis: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxMode {
    Exclusive,
    Inclusive,
}

impl TaxMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Exclusive => "exclusive",
            Self::Inclusive => "inclusive",
        }
    }
}

impl FromStr for TaxMode {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "exclusive" => Ok(Self::Exclusive),
            "inclusive" => Ok(Self::Inclusive),
            other => Err(VeltrixError::Validation(format!(
                "Invalid tax mode: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    pub id: Uuid,
    pub name: String,
    pub legal_name: Option<String>,
    pub base_currency: Currency,
    pub fiscal_year_start_month: u32,
    pub reporting_basis: ReportingBasis,
    pub tax_mode: TaxMode,
    pub document_prefix_yearly: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Company {
    pub fn new(
        name: String,
        legal_name: Option<String>,
        base_currency: Currency,
        fiscal_year_start_month: u32,
        reporting_basis: ReportingBasis,
        tax_mode: TaxMode,
        document_prefix_yearly: bool,
    ) -> Result<Self, VeltrixError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(VeltrixError::Validation(
                "Company name cannot be empty".to_string(),
            ));
        }
        if trimmed_name.len() > 160 {
            return Err(VeltrixError::Validation(
                "Company name must be 160 characters or fewer".to_string(),
            ));
        }
        if !(1..=12).contains(&fiscal_year_start_month) {
            return Err(VeltrixError::Validation(
                "Fiscal year start month must be between 1 and 12".to_string(),
            ));
        }

        let clean_legal = legal_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let now = Utc::now();
        Ok(Self {
            id: Uuid::new_v4(),
            name: trimmed_name.to_string(),
            legal_name: clean_legal,
            base_currency,
            fiscal_year_start_month,
            reporting_basis,
            tax_mode,
            document_prefix_yearly,
            created_at: now,
            updated_at: now,
        })
    }
}
