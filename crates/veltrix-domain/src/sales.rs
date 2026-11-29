use crate::accounts::Account;
use crate::journal::{EntryStatus, JournalEntry, JournalLine};
use crate::periods::{ensure_posting_allowed, AccountingPeriod};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_shared::{Currency, Money, VeltrixError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Customer {
    pub id: Uuid,
    pub company_id: Uuid,
    pub code: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Customer {
    pub fn new(
        company_id: Uuid,
        code: String,
        name: String,
        email: Option<String>,
        phone: Option<String>,
        address: Option<String>,
    ) -> Result<Self, VeltrixError> {
        let clean_code = code.trim();
        let clean_name = name.trim();
        if clean_code.is_empty() {
            return Err(VeltrixError::Validation(
                "Customer code cannot be empty".to_string(),
            ));
        }
        if clean_name.is_empty() {
            return Err(VeltrixError::Validation(
                "Customer name cannot be empty".to_string(),
            ));
        }
        let now = Utc::now();
        Ok(Self {
            id: Uuid::new_v4(),
            company_id,
            code: clean_code.to_string(),
            name: clean_name.to_string(),
            email: email
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            phone: phone
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            address: address
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            is_active: true,
            created_at: now,
            updated_at: now,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Product,
    Service,
}

impl ItemKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::Service => "service",
        }
    }
}

impl FromStr for ItemKind {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "product" => Ok(Self::Product),
            "service" => Ok(Self::Service),
            other => Err(VeltrixError::Validation(format!(
                "Invalid item kind: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: Uuid,
    pub company_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: ItemKind,
    pub unit_price: Money,
    pub income_account_id: Uuid,
    pub description: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Item {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        company_id: Uuid,
        code: String,
        name: String,
        kind: ItemKind,
        unit_price_amount: Decimal,
        currency: Currency,
        income_account_id: Uuid,
        description: Option<String>,
    ) -> Result<Self, VeltrixError> {
        let clean_code = code.trim();
        let clean_name = name.trim();
        if clean_code.is_empty() {
            return Err(VeltrixError::Validation(
                "Item code cannot be empty".to_string(),
            ));
        }
        if clean_name.is_empty() {
            return Err(VeltrixError::Validation(
                "Item name cannot be empty".to_string(),
            ));
        }

        let unit_price = Money::new(unit_price_amount, currency);
        if unit_price.is_negative() {
            return Err(VeltrixError::Validation(
                "Unit price cannot be negative".to_string(),
            ));
        }

        let now = Utc::now();
        Ok(Self {
            id: Uuid::new_v4(),
            company_id,
            code: clean_code.to_string(),
            name: clean_name.to_string(),
            kind,
            unit_price,
            income_account_id,
            description: description
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            is_active: true,
            created_at: now,
            updated_at: now,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvoiceStatus {
    Draft,
    Posted,
    PartiallyPaid,
    Paid,
    Void,
}

impl InvoiceStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Posted => "posted",
            Self::PartiallyPaid => "partially_paid",
            Self::Paid => "paid",
            Self::Void => "void",
        }
    }

    pub fn can_receive_payment(&self) -> bool {
        matches!(self, Self::Posted | Self::PartiallyPaid)
    }
}

impl FromStr for InvoiceStatus {
    type Err = VeltrixError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "posted" => Ok(Self::Posted),
            "partially_paid" => Ok(Self::PartiallyPaid),
            "paid" => Ok(Self::Paid),
            "void" => Ok(Self::Void),
            other => Err(VeltrixError::Validation(format!(
                "Invalid invoice status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalesInvoiceLine {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub line_number: u32,
    pub item_id: Option<Uuid>,
    pub description: String,
    pub income_account_id: Uuid,
    pub quantity: Decimal,
    pub unit_price: Money,
    /// Tax rate percentage (e.g., 10 = 10%).
    pub tax_rate_percent: Decimal,
    pub line_subtotal: Money,
    pub line_tax: Money,
    pub line_total: Money,
}

impl SalesInvoiceLine {
    /// Calculates tax-exclusive line totals deterministically in the domain layer.
    #[allow(clippy::too_many_arguments)]
    pub fn calculate(
        invoice_id: Uuid,
        line_number: u32,
        item_id: Option<Uuid>,
        description: String,
        income_account_id: Uuid,
        quantity: Decimal,
        unit_price_raw: Decimal,
        tax_rate_percent: Decimal,
        currency: Currency,
    ) -> Result<Self, VeltrixError> {
        let clean_desc = description.trim();
        if clean_desc.is_empty() {
            return Err(VeltrixError::Validation(format!(
                "Line {line_number}: description cannot be empty"
            )));
        }
        if quantity <= Decimal::ZERO {
            return Err(VeltrixError::Validation(format!(
                "Line {line_number}: quantity must be greater than zero"
            )));
        }
        if unit_price_raw < Decimal::ZERO {
            return Err(VeltrixError::Validation(format!(
                "Line {line_number}: unit price cannot be negative"
            )));
        }
        if tax_rate_percent < Decimal::ZERO || tax_rate_percent > Decimal::from(100) {
            return Err(VeltrixError::Validation(format!(
                "Line {line_number}: tax rate must be between 0 and 100%"
            )));
        }

        let unit_price = Money::new(unit_price_raw, currency);
        let raw_subtotal = quantity
            .checked_mul(unit_price.amount)
            .ok_or_else(|| VeltrixError::Validation("Line subtotal overflow".to_string()))?;
        let line_subtotal = Money::new(raw_subtotal, currency);

        let raw_tax = line_subtotal
            .amount
            .checked_mul(tax_rate_percent)
            .and_then(|v| v.checked_div(Decimal::from(100)))
            .ok_or_else(|| VeltrixError::Validation("Line tax overflow".to_string()))?;
        let line_tax = Money::new(raw_tax, currency);
        let line_total = line_subtotal.add(&line_tax)?;

        Ok(Self {
            id: Uuid::new_v4(),
            invoice_id,
            line_number,
            item_id,
            description: clean_desc.to_string(),
            income_account_id,
            quantity,
            unit_price,
            tax_rate_percent,
            line_subtotal,
            line_tax,
            line_total,
        })
    }
}

pub struct InvoiceLineDraftSpec {
    pub item_id: Option<Uuid>,
    pub description: String,
    pub income_account_id: Uuid,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate_percent: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalesInvoice {
    pub id: Uuid,
    pub company_id: Uuid,
    pub invoice_number: String,
    pub customer_id: Uuid,
    pub issue_date: NaiveDate,
    pub due_date: NaiveDate,
    pub status: InvoiceStatus,
    pub currency: Currency,
    pub subtotal: Money,
    pub tax_total: Money,
    pub total: Money,
    pub amount_paid: Money,
    pub notes: Option<String>,
    pub journal_entry_id: Option<Uuid>,
    pub posted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub lines: Vec<SalesInvoiceLine>,
}

impl SalesInvoice {
    #[allow(clippy::too_many_arguments)]
    pub fn new_draft(
        company_id: Uuid,
        invoice_number: String,
        customer_id: Uuid,
        issue_date: NaiveDate,
        due_date: NaiveDate,
        currency: Currency,
        notes: Option<String>,
        line_specs: Vec<InvoiceLineDraftSpec>,
    ) -> Result<Self, VeltrixError> {
        if due_date < issue_date {
            return Err(VeltrixError::Validation(
                "Invoice due date cannot be earlier than issue date".to_string(),
            ));
        }
        if line_specs.is_empty() {
            return Err(VeltrixError::Validation(
                "Sales invoice must contain at least one line item".to_string(),
            ));
        }

        let id = Uuid::new_v4();
        let now = Utc::now();
        let mut lines = Vec::with_capacity(line_specs.len());
        let mut subtotal = Money::zero(currency);
        let mut tax_total = Money::zero(currency);

        for (idx, spec) in line_specs.into_iter().enumerate() {
            let line = SalesInvoiceLine::calculate(
                id,
                (idx + 1) as u32,
                spec.item_id,
                spec.description,
                spec.income_account_id,
                spec.quantity,
                spec.unit_price,
                spec.tax_rate_percent,
                currency,
            )?;
            subtotal = subtotal.add(&line.line_subtotal)?;
            tax_total = tax_total.add(&line.line_tax)?;
            lines.push(line);
        }

        let total = subtotal.add(&tax_total)?;
        if total.is_zero() {
            return Err(VeltrixError::Validation(
                "Invoice total must be greater than zero".to_string(),
            ));
        }

        Ok(Self {
            id,
            company_id,
            invoice_number,
            customer_id,
            issue_date,
            due_date,
            status: InvoiceStatus::Draft,
            currency,
            subtotal,
            tax_total,
            total,
            amount_paid: Money::zero(currency),
            notes: notes
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            journal_entry_id: None,
            posted_at: None,
            created_at: now,
            updated_at: now,
            lines,
        })
    }

    pub fn outstanding_amount(&self) -> Result<Money, VeltrixError> {
        self.total.sub(&self.amount_paid)
    }

    /// Validates draft precondition, period lock, and constructs the balanced
    /// double-entry journal impact (`DR Accounts Receivable`, `CR Income`, `CR Sales Tax Payable`).
    pub fn build_posting_journal(
        &self,
        journal_entry_number: String,
        ar_account_id: Uuid,
        tax_payable_account_id: Option<Uuid>,
        company_accounts: &[Account],
        periods: &[AccountingPeriod],
    ) -> Result<JournalEntry, VeltrixError> {
        if self.status != InvoiceStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(format!(
                "Only draft invoices can be posted (current status: {})",
                self.status.as_str()
            )));
        }

        ensure_posting_allowed(self.issue_date, periods)?;

        let mut revenue_by_account: HashMap<Uuid, Money> = HashMap::new();
        for line in &self.lines {
            let current = revenue_by_account
                .get(&line.income_account_id)
                .copied()
                .unwrap_or_else(|| Money::zero(self.currency));
            revenue_by_account.insert(line.income_account_id, current.add(&line.line_subtotal)?);
        }

        let journal_id = Uuid::new_v4();
        let now = Utc::now();
        let mut journal_lines = Vec::new();
        let mut line_num: u32 = 1;

        // Debit Accounts Receivable for the full invoice total
        journal_lines.push(JournalLine::new(
            journal_id,
            line_num,
            ar_account_id,
            self.total.amount,
            Decimal::ZERO,
            self.currency,
            Some(format!("Receivable for Invoice {}", self.invoice_number)),
        )?);
        line_num += 1;

        // Credit Income accounts (deterministic order by line appearance)
        let mut seen_accounts = Vec::new();
        for line in &self.lines {
            if !seen_accounts.contains(&line.income_account_id) {
                seen_accounts.push(line.income_account_id);
            }
        }
        for acct_id in seen_accounts {
            if let Some(amt) = revenue_by_account.get(&acct_id) {
                if !amt.is_zero() {
                    journal_lines.push(JournalLine::new(
                        journal_id,
                        line_num,
                        acct_id,
                        Decimal::ZERO,
                        amt.amount,
                        self.currency,
                        Some(format!("Revenue from Invoice {}", self.invoice_number)),
                    )?);
                    line_num += 1;
                }
            }
        }

        // Credit Sales Tax Payable when tax > 0
        if !self.tax_total.is_zero() {
            let tax_acct = tax_payable_account_id.ok_or_else(|| {
                VeltrixError::Validation(
                    "Sales Tax Payable account (2100) is required when invoice includes tax"
                        .to_string(),
                )
            })?;
            journal_lines.push(JournalLine::new(
                journal_id,
                line_num,
                tax_acct,
                Decimal::ZERO,
                self.tax_total.amount,
                self.currency,
                Some(format!("Sales tax for Invoice {}", self.invoice_number)),
            )?);
        }

        let entry = JournalEntry {
            id: journal_id,
            company_id: self.company_id,
            entry_number: journal_entry_number,
            entry_date: self.issue_date,
            status: EntryStatus::Draft,
            currency: self.currency,
            memo: format!("Sales Invoice {}", self.invoice_number),
            source_type: Some("sales_invoice".to_string()),
            source_id: Some(self.id),
            reversal_of_id: None,
            reversed_by_id: None,
            posted_at: Some(now),
            created_at: now,
            updated_at: now,
            lines: journal_lines,
        };

        entry.validate_for_posting(company_accounts, periods)?;

        Ok(JournalEntry {
            status: EntryStatus::Posted,
            ..entry
        })
    }

    /// Applies a payment allocation to this invoice, updating `amount_paid` and status.
    pub fn apply_payment(&mut self, allocation: Money) -> Result<(), VeltrixError> {
        if !self.status.can_receive_payment() {
            return Err(VeltrixError::InvalidStateTransition(format!(
                "Invoice {} in status '{}' cannot receive payment",
                self.invoice_number,
                self.status.as_str()
            )));
        }
        if allocation.is_zero() || allocation.is_negative() {
            return Err(VeltrixError::Validation(
                "Payment allocation must be greater than zero".to_string(),
            ));
        }

        let outstanding = self.outstanding_amount()?;
        if allocation.currency != self.currency {
            return Err(VeltrixError::CurrencyMismatch {
                expected: self.currency.code(),
                actual: allocation.currency.code(),
            });
        }
        if allocation.amount > outstanding.amount {
            return Err(VeltrixError::Validation(format!(
                "Allocation ({} {}) exceeds invoice {} remaining balance ({} {})",
                allocation.amount,
                self.currency,
                self.invoice_number,
                outstanding.amount,
                self.currency
            )));
        }

        self.amount_paid = self.amount_paid.add(&allocation)?;
        self.status = if self.amount_paid == self.total {
            InvoiceStatus::Paid
        } else {
            InvoiceStatus::PartiallyPaid
        };
        self.updated_at = Utc::now();
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentAllocation {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub invoice_id: Uuid,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerPayment {
    pub id: Uuid,
    pub company_id: Uuid,
    pub payment_number: String,
    pub customer_id: Uuid,
    pub payment_date: NaiveDate,
    pub deposit_account_id: Uuid,
    pub currency: Currency,
    pub amount: Money,
    pub reference: Option<String>,
    pub journal_entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub allocations: Vec<PaymentAllocation>,
}

impl CustomerPayment {
    /// Creates a validated customer payment and matching double-entry journal (`DR Bank/Cash`, `CR AR`).
    #[allow(clippy::too_many_arguments)]
    pub fn create_with_journal(
        company_id: Uuid,
        payment_number: String,
        journal_entry_number: String,
        customer_id: Uuid,
        payment_date: NaiveDate,
        deposit_account_id: Uuid,
        ar_account_id: Uuid,
        currency: Currency,
        amount_raw: Decimal,
        reference: Option<String>,
        allocation_specs: Vec<(Uuid, Decimal)>,
        company_accounts: &[Account],
        periods: &[AccountingPeriod],
    ) -> Result<(Self, JournalEntry), VeltrixError> {
        let amount = Money::new(amount_raw, currency);
        if amount.is_zero() || amount.is_negative() {
            return Err(VeltrixError::Validation(
                "Payment amount must be greater than zero".to_string(),
            ));
        }
        if allocation_specs.is_empty() {
            return Err(VeltrixError::Validation(
                "Payment must be allocated to at least one posted invoice".to_string(),
            ));
        }

        ensure_posting_allowed(payment_date, periods)?;

        let payment_id = Uuid::new_v4();
        let mut total_allocated = Money::zero(currency);
        let mut allocations = Vec::with_capacity(allocation_specs.len());

        for (invoice_id, alloc_raw) in allocation_specs {
            let alloc = Money::new(alloc_raw, currency);
            if alloc.is_zero() || alloc.is_negative() {
                return Err(VeltrixError::Validation(
                    "Each invoice allocation must be greater than zero".to_string(),
                ));
            }
            total_allocated = total_allocated.add(&alloc)?;
            allocations.push(PaymentAllocation {
                id: Uuid::new_v4(),
                payment_id,
                invoice_id,
                amount: alloc,
            });
        }

        if total_allocated != amount {
            return Err(VeltrixError::Validation(format!(
                "Sum of invoice allocations ({} {}) must equal total payment amount ({} {})",
                total_allocated.amount, currency, amount.amount, currency
            )));
        }

        let journal_id = Uuid::new_v4();
        let now = Utc::now();

        let journal_lines = vec![
            JournalLine::new(
                journal_id,
                1,
                deposit_account_id,
                amount.amount,
                Decimal::ZERO,
                currency,
                Some(format!("Customer payment {payment_number}")),
            )?,
            JournalLine::new(
                journal_id,
                2,
                ar_account_id,
                Decimal::ZERO,
                amount.amount,
                currency,
                Some(format!("AR settlement for {payment_number}")),
            )?,
        ];

        let draft_journal = JournalEntry {
            id: journal_id,
            company_id,
            entry_number: journal_entry_number,
            entry_date: payment_date,
            status: EntryStatus::Draft,
            currency,
            memo: format!("Customer Payment {payment_number}"),
            source_type: Some("customer_payment".to_string()),
            source_id: Some(payment_id),
            reversal_of_id: None,
            reversed_by_id: None,
            posted_at: Some(now),
            created_at: now,
            updated_at: now,
            lines: journal_lines,
        };

        draft_journal.validate_for_posting(company_accounts, periods)?;

        let posted_journal = JournalEntry {
            status: EntryStatus::Posted,
            ..draft_journal
        };

        let payment = Self {
            id: payment_id,
            company_id,
            payment_number,
            customer_id,
            payment_date,
            deposit_account_id,
            currency,
            amount,
            reference: reference
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            journal_entry_id: Some(posted_journal.id),
            created_at: now,
            allocations,
        };

        Ok((payment, posted_journal))
    }
}
