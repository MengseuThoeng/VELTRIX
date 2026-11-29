use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NormalBalance {
    Debit,
    Credit,
}

impl AccountType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Asset => "asset",
            Self::Liability => "liability",
            Self::Equity => "equity",
            Self::Revenue => "revenue",
            Self::Expense => "expense",
        }
    }

    pub const fn normal_balance(&self) -> NormalBalance {
        match self {
            Self::Asset | Self::Expense => NormalBalance::Debit,
            Self::Liability | Self::Equity | Self::Revenue => NormalBalance::Credit,
        }
    }
}

impl FromStr for AccountType {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "asset" => Ok(Self::Asset),
            "liability" => Ok(Self::Liability),
            "equity" => Ok(Self::Equity),
            "revenue" => Ok(Self::Revenue),
            "expense" => Ok(Self::Expense),
            other => Err(VeltrixError::Validation(format!(
                "Invalid account type: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub company_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub description: Option<String>,
    pub is_system: bool,
    pub is_active: bool,
}

impl Account {
    pub fn new(
        company_id: Uuid,
        code: String,
        name: String,
        account_type: AccountType,
        description: Option<String>,
        is_system: bool,
    ) -> Result<Self, VeltrixError> {
        let clean_code = code.trim();
        let clean_name = name.trim();

        if clean_code.is_empty() {
            return Err(VeltrixError::Validation(
                "Account code cannot be empty".to_string(),
            ));
        }
        if clean_code.len() > 24 {
            return Err(VeltrixError::Validation(
                "Account code must be 24 characters or fewer".to_string(),
            ));
        }
        if clean_name.is_empty() {
            return Err(VeltrixError::Validation(
                "Account name cannot be empty".to_string(),
            ));
        }
        if clean_name.len() > 120 {
            return Err(VeltrixError::Validation(
                "Account name must be 120 characters or fewer".to_string(),
            ));
        }

        let clean_desc = description
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            id: Uuid::new_v4(),
            company_id,
            code: clean_code.to_string(),
            name: clean_name.to_string(),
            account_type,
            description: clean_desc,
            is_system,
            is_active: true,
        })
    }

    pub const fn normal_balance(&self) -> NormalBalance {
        self.account_type.normal_balance()
    }
}

/// Generates a minimal, clean starter Chart of Accounts for a new company.
pub fn default_chart_of_accounts(company_id: Uuid) -> Vec<Account> {
    let entries = [
        (
            "1000",
            "Cash on Hand",
            AccountType::Asset,
            "Physical cash and petty cash",
        ),
        (
            "1010",
            "Operating Bank Account",
            AccountType::Asset,
            "Primary business checking account",
        ),
        (
            "1200",
            "Accounts Receivable",
            AccountType::Asset,
            "Customer invoice balances owed",
        ),
        (
            "2000",
            "Accounts Payable",
            AccountType::Liability,
            "Vendor bill balances owed",
        ),
        (
            "2100",
            "Sales Tax Payable",
            AccountType::Liability,
            "Collected taxes payable to tax authority",
        ),
        (
            "3000",
            "Owner's Equity",
            AccountType::Equity,
            "Owner capital contributions",
        ),
        (
            "3100",
            "Retained Earnings",
            AccountType::Equity,
            "Accumulated net earnings",
        ),
        (
            "4000",
            "Sales Revenue",
            AccountType::Revenue,
            "Primary product and service sales",
        ),
        (
            "5000",
            "Cost of Goods Sold",
            AccountType::Expense,
            "Direct costs of goods or services sold",
        ),
        (
            "6000",
            "Operating Expenses",
            AccountType::Expense,
            "General business operating costs",
        ),
        (
            "6100",
            "Rent & Utilities",
            AccountType::Expense,
            "Office rent, electricity, internet",
        ),
        (
            "6200",
            "Software & Subscriptions",
            AccountType::Expense,
            "Business software tools and hosting",
        ),
    ];

    entries
        .into_iter()
        .map(|(code, name, account_type, desc)| Account {
            id: Uuid::new_v4(),
            company_id,
            code: code.to_string(),
            name: name.to_string(),
            account_type,
            description: Some(desc.to_string()),
            is_system: true,
            is_active: true,
        })
        .collect()
}
