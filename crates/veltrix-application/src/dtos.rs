use serde::{Deserialize, Serialize};
use veltrix_domain::{
    Account, AccountingPeriod, Company, Customer, CustomerPayment, Item, JournalEntry,
    PurchaseBill, SalesInvoice, Vendor, VendorPayment,
};
use veltrix_infrastructure::{
    AccountBalanceRow, CustomerReceivableAgingRow, GeneralLedgerRow, VendorPayableAgingRow,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCompanyInput {
    pub name: String,
    pub legal_name: Option<String>,
    pub base_currency: String,
    pub fiscal_year_start_month: u32,
    pub fiscal_year: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccountInput {
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineInput {
    pub account_id: String,
    /// Exact decimal string (never IEEE-754 float)
    pub debit: String,
    /// Exact decimal string (never IEEE-754 float)
    pub credit: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveJournalEntryInput {
    pub entry_id: Option<String>,
    pub entry_date: String,
    pub memo: String,
    pub post_immediately: bool,
    pub lines: Vec<JournalLineInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCustomerInput {
    pub code: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateItemInput {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub unit_price: String,
    pub income_account_id: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceLineInput {
    pub item_id: Option<String>,
    pub description: String,
    pub income_account_id: String,
    pub quantity: String,
    pub unit_price: String,
    pub tax_rate_percent: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveInvoiceInput {
    pub invoice_id: Option<String>,
    pub customer_id: String,
    pub issue_date: String,
    pub due_date: String,
    pub notes: Option<String>,
    pub post_immediately: bool,
    pub lines: Vec<InvoiceLineInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentAllocationInput {
    pub invoice_id: String,
    pub amount: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordCustomerPaymentInput {
    pub customer_id: String,
    pub payment_date: String,
    pub deposit_account_id: String,
    pub amount: String,
    pub reference: Option<String>,
    pub allocations: Vec<PaymentAllocationInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyDto {
    pub id: String,
    pub name: String,
    pub legal_name: Option<String>,
    pub base_currency: String,
    pub currency_symbol: String,
    pub currency_precision: u32,
    pub fiscal_year_start_month: u32,
    pub reporting_basis: String,
    pub tax_mode: String,
    pub document_prefix_yearly: bool,
}

impl From<&Company> for CompanyDto {
    fn from(c: &Company) -> Self {
        Self {
            id: c.id.to_string(),
            name: c.name.clone(),
            legal_name: c.legal_name.clone(),
            base_currency: c.base_currency.code().to_string(),
            currency_symbol: c.base_currency.symbol().to_string(),
            currency_precision: c.base_currency.default_precision(),
            fiscal_year_start_month: c.fiscal_year_start_month,
            reporting_basis: c.reporting_basis.as_str().to_string(),
            tax_mode: c.tax_mode.as_str().to_string(),
            document_prefix_yearly: c.document_prefix_yearly,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceOverviewDto {
    pub company: CompanyDto,
    pub active_accounts_count: usize,
    pub total_accounts_count: usize,
    pub open_periods_count: usize,
    pub total_periods_count: usize,
    pub posted_entries_count: usize,
    pub draft_entries_count: usize,
    pub cash_and_bank_balance: String,
    pub accounts_receivable_total: String,
    pub unpaid_invoices_count: usize,
    pub accounts_payable_total: String,
    pub unpaid_bills_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub is_active: bool,
}

impl From<&Account> for AccountDto {
    fn from(a: &Account) -> Self {
        Self {
            id: a.id.to_string(),
            code: a.code.clone(),
            name: a.name.clone(),
            account_type: a.account_type.as_str().to_string(),
            normal_balance: match a.normal_balance() {
                veltrix_domain::NormalBalance::Debit => "debit".to_string(),
                veltrix_domain::NormalBalance::Credit => "credit".to_string(),
            },
            description: a.description.clone(),
            is_system: a.is_system,
            is_active: a.is_active,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingPeriodDto {
    pub id: String,
    pub fiscal_year: i32,
    pub period_number: u32,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
}

impl From<&AccountingPeriod> for AccountingPeriodDto {
    fn from(p: &AccountingPeriod) -> Self {
        Self {
            id: p.id.to_string(),
            fiscal_year: p.fiscal_year,
            period_number: p.period_number,
            name: p.name.clone(),
            start_date: p.start_date.to_string(),
            end_date: p.end_date.to_string(),
            status: p.status.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineDto {
    pub id: String,
    pub line_number: u32,
    pub account_id: String,
    pub debit: String,
    pub credit: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntryDto {
    pub id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub status: String,
    pub currency: String,
    pub memo: String,
    pub total_debit: String,
    pub total_credit: String,
    pub reversal_of_id: Option<String>,
    pub reversed_by_id: Option<String>,
    pub posted_at: Option<String>,
    pub lines: Vec<JournalLineDto>,
}

impl JournalEntryDto {
    pub fn from_domain(entry: &JournalEntry) -> Self {
        let total_debit = entry
            .total_debit()
            .map(|m| m.amount.to_string())
            .unwrap_or_else(|_| "0".to_string());
        let total_credit = entry
            .total_credit()
            .map(|m| m.amount.to_string())
            .unwrap_or_else(|_| "0".to_string());

        Self {
            id: entry.id.to_string(),
            entry_number: entry.entry_number.clone(),
            entry_date: entry.entry_date.to_string(),
            status: entry.status.as_str().to_string(),
            currency: entry.currency.code().to_string(),
            memo: entry.memo.clone(),
            total_debit,
            total_credit,
            reversal_of_id: entry.reversal_of_id.map(|id| id.to_string()),
            reversed_by_id: entry.reversed_by_id.map(|id| id.to_string()),
            posted_at: entry.posted_at.map(|dt| dt.to_rfc3339()),
            lines: entry
                .lines
                .iter()
                .map(|l| JournalLineDto {
                    id: l.id.to_string(),
                    line_number: l.line_number,
                    account_id: l.account_id.to_string(),
                    debit: l.debit.amount.to_string(),
                    credit: l.credit.amount.to_string(),
                    description: l.description.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBalanceDto {
    pub account_id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    pub debit_total: String,
    pub credit_total: String,
    pub net_balance: String,
    pub currency: String,
}

impl From<&AccountBalanceRow> for AccountBalanceDto {
    fn from(r: &AccountBalanceRow) -> Self {
        Self {
            account_id: r.account_id.to_string(),
            code: r.code.clone(),
            name: r.name.clone(),
            account_type: r.account_type.as_str().to_string(),
            normal_balance: match r.normal_balance {
                veltrix_domain::NormalBalance::Debit => "debit".to_string(),
                veltrix_domain::NormalBalance::Credit => "credit".to_string(),
            },
            debit_total: r.debit_total.amount.to_string(),
            credit_total: r.credit_total.amount.to_string(),
            net_balance: r.net_balance.amount.to_string(),
            currency: r.net_balance.currency.code().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralLedgerRowDto {
    pub entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub status: String,
    pub memo: String,
    pub line_description: Option<String>,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub debit: String,
    pub credit: String,
    pub running_balance: String,
    pub currency: String,
}

impl From<&GeneralLedgerRow> for GeneralLedgerRowDto {
    fn from(r: &GeneralLedgerRow) -> Self {
        Self {
            entry_id: r.entry_id.to_string(),
            entry_number: r.entry_number.clone(),
            entry_date: r.entry_date.to_string(),
            status: r.status.as_str().to_string(),
            memo: r.memo.clone(),
            line_description: r.line_description.clone(),
            account_id: r.account_id.to_string(),
            account_code: r.account_code.clone(),
            account_name: r.account_name.clone(),
            debit: r.debit.amount.to_string(),
            credit: r.credit.amount.to_string(),
            running_balance: r.running_balance.amount.to_string(),
            currency: r.running_balance.currency.code().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
}

impl From<&Customer> for CustomerDto {
    fn from(c: &Customer) -> Self {
        Self {
            id: c.id.to_string(),
            code: c.code.clone(),
            name: c.name.clone(),
            email: c.email.clone(),
            phone: c.phone.clone(),
            address: c.address.clone(),
            is_active: c.is_active,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub unit_price: String,
    pub currency: String,
    pub income_account_id: String,
    pub description: Option<String>,
    pub is_active: bool,
}

impl From<&Item> for ItemDto {
    fn from(i: &Item) -> Self {
        Self {
            id: i.id.to_string(),
            code: i.code.clone(),
            name: i.name.clone(),
            kind: i.kind.as_str().to_string(),
            unit_price: i.unit_price.amount.to_string(),
            currency: i.unit_price.currency.code().to_string(),
            income_account_id: i.income_account_id.to_string(),
            description: i.description.clone(),
            is_active: i.is_active,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesInvoiceLineDto {
    pub id: String,
    pub line_number: u32,
    pub item_id: Option<String>,
    pub description: String,
    pub income_account_id: String,
    pub quantity: String,
    pub unit_price: String,
    pub tax_rate_percent: String,
    pub line_subtotal: String,
    pub line_tax: String,
    pub line_total: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesInvoiceDto {
    pub id: String,
    pub invoice_number: String,
    pub customer_id: String,
    pub issue_date: String,
    pub due_date: String,
    pub status: String,
    pub currency: String,
    pub subtotal: String,
    pub tax_total: String,
    pub total: String,
    pub amount_paid: String,
    pub outstanding: String,
    pub notes: Option<String>,
    pub journal_entry_id: Option<String>,
    pub lines: Vec<SalesInvoiceLineDto>,
}

impl SalesInvoiceDto {
    pub fn from_domain(inv: &SalesInvoice) -> Self {
        let outstanding = inv
            .outstanding_amount()
            .map(|m| m.amount.to_string())
            .unwrap_or_else(|_| "0".to_string());

        Self {
            id: inv.id.to_string(),
            invoice_number: inv.invoice_number.clone(),
            customer_id: inv.customer_id.to_string(),
            issue_date: inv.issue_date.to_string(),
            due_date: inv.due_date.to_string(),
            status: inv.status.as_str().to_string(),
            currency: inv.currency.code().to_string(),
            subtotal: inv.subtotal.amount.to_string(),
            tax_total: inv.tax_total.amount.to_string(),
            total: inv.total.amount.to_string(),
            amount_paid: inv.amount_paid.amount.to_string(),
            outstanding,
            notes: inv.notes.clone(),
            journal_entry_id: inv.journal_entry_id.map(|id| id.to_string()),
            lines: inv
                .lines
                .iter()
                .map(|l| SalesInvoiceLineDto {
                    id: l.id.to_string(),
                    line_number: l.line_number,
                    item_id: l.item_id.map(|id| id.to_string()),
                    description: l.description.clone(),
                    income_account_id: l.income_account_id.to_string(),
                    quantity: l.quantity.to_string(),
                    unit_price: l.unit_price.amount.to_string(),
                    tax_rate_percent: l.tax_rate_percent.to_string(),
                    line_subtotal: l.line_subtotal.amount.to_string(),
                    line_tax: l.line_tax.amount.to_string(),
                    line_total: l.line_total.amount.to_string(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPaymentDto {
    pub id: String,
    pub payment_number: String,
    pub customer_id: String,
    pub payment_date: String,
    pub deposit_account_id: String,
    pub currency: String,
    pub amount: String,
    pub reference: Option<String>,
    pub journal_entry_id: Option<String>,
}

impl From<&CustomerPayment> for CustomerPaymentDto {
    fn from(p: &CustomerPayment) -> Self {
        Self {
            id: p.id.to_string(),
            payment_number: p.payment_number.clone(),
            customer_id: p.customer_id.to_string(),
            payment_date: p.payment_date.to_string(),
            deposit_account_id: p.deposit_account_id.to_string(),
            currency: p.currency.code().to_string(),
            amount: p.amount.amount.to_string(),
            reference: p.reference.clone(),
            journal_entry_id: p.journal_entry_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerReceivableAgingDto {
    pub customer_id: String,
    pub customer_code: String,
    pub customer_name: String,
    pub currency: String,
    pub current: String,
    pub days_1_to_30: String,
    pub days_31_to_60: String,
    pub days_61_to_90: String,
    pub days_over_90: String,
    pub total_outstanding: String,
}

impl From<&CustomerReceivableAgingRow> for CustomerReceivableAgingDto {
    fn from(r: &CustomerReceivableAgingRow) -> Self {
        Self {
            customer_id: r.customer_id.to_string(),
            customer_code: r.customer_code.clone(),
            customer_name: r.customer_name.clone(),
            currency: r.currency.code().to_string(),
            current: r.current.amount.to_string(),
            days_1_to_30: r.days_1_to_30.amount.to_string(),
            days_31_to_60: r.days_31_to_60.amount.to_string(),
            days_61_to_90: r.days_61_to_90.amount.to_string(),
            days_over_90: r.days_over_90.amount.to_string(),
            total_outstanding: r.total_outstanding.amount.to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVendorInput {
    pub code: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillLineInput {
    pub description: String,
    pub expense_account_id: String,
    pub quantity: String,
    pub unit_price: String,
    pub tax_rate_percent: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBillInput {
    pub bill_id: Option<String>,
    pub vendor_id: String,
    pub vendor_reference: Option<String>,
    pub bill_date: String,
    pub due_date: String,
    pub notes: Option<String>,
    pub post_immediately: bool,
    pub lines: Vec<BillLineInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillPaymentAllocationInput {
    pub bill_id: String,
    pub amount: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordVendorPaymentInput {
    pub vendor_id: String,
    pub payment_date: String,
    pub payment_account_id: String,
    pub amount: String,
    pub reference: Option<String>,
    pub allocations: Vec<BillPaymentAllocationInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
}

impl From<&Vendor> for VendorDto {
    fn from(v: &Vendor) -> Self {
        Self {
            id: v.id.to_string(),
            code: v.code.clone(),
            name: v.name.clone(),
            email: v.email.clone(),
            phone: v.phone.clone(),
            address: v.address.clone(),
            is_active: v.is_active,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseBillLineDto {
    pub id: String,
    pub line_number: u32,
    pub description: String,
    pub expense_account_id: String,
    pub quantity: String,
    pub unit_price: String,
    pub tax_rate_percent: String,
    pub line_subtotal: String,
    pub line_tax: String,
    pub line_total: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseBillDto {
    pub id: String,
    pub bill_number: String,
    pub vendor_reference: Option<String>,
    pub vendor_id: String,
    pub bill_date: String,
    pub due_date: String,
    pub status: String,
    pub currency: String,
    pub subtotal: String,
    pub tax_total: String,
    pub total: String,
    pub amount_paid: String,
    pub outstanding: String,
    pub notes: Option<String>,
    pub journal_entry_id: Option<String>,
    pub lines: Vec<PurchaseBillLineDto>,
}

impl PurchaseBillDto {
    pub fn from_domain(b: &PurchaseBill) -> Self {
        let outstanding = b
            .outstanding_amount()
            .map(|m| m.amount.to_string())
            .unwrap_or_else(|_| "0".to_string());

        Self {
            id: b.id.to_string(),
            bill_number: b.bill_number.clone(),
            vendor_reference: b.vendor_reference.clone(),
            vendor_id: b.vendor_id.to_string(),
            bill_date: b.bill_date.to_string(),
            due_date: b.due_date.to_string(),
            status: b.status.as_str().to_string(),
            currency: b.currency.code().to_string(),
            subtotal: b.subtotal.amount.to_string(),
            tax_total: b.tax_total.amount.to_string(),
            total: b.total.amount.to_string(),
            amount_paid: b.amount_paid.amount.to_string(),
            outstanding,
            notes: b.notes.clone(),
            journal_entry_id: b.journal_entry_id.map(|id| id.to_string()),
            lines: b
                .lines
                .iter()
                .map(|l| PurchaseBillLineDto {
                    id: l.id.to_string(),
                    line_number: l.line_number,
                    description: l.description.clone(),
                    expense_account_id: l.expense_account_id.to_string(),
                    quantity: l.quantity.to_string(),
                    unit_price: l.unit_price.amount.to_string(),
                    tax_rate_percent: l.tax_rate_percent.to_string(),
                    line_subtotal: l.line_subtotal.amount.to_string(),
                    line_tax: l.line_tax.amount.to_string(),
                    line_total: l.line_total.amount.to_string(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorPaymentDto {
    pub id: String,
    pub payment_number: String,
    pub vendor_id: String,
    pub payment_date: String,
    pub payment_account_id: String,
    pub currency: String,
    pub amount: String,
    pub reference: Option<String>,
    pub journal_entry_id: Option<String>,
}

impl From<&VendorPayment> for VendorPaymentDto {
    fn from(p: &VendorPayment) -> Self {
        Self {
            id: p.id.to_string(),
            payment_number: p.payment_number.clone(),
            vendor_id: p.vendor_id.to_string(),
            payment_date: p.payment_date.to_string(),
            payment_account_id: p.payment_account_id.to_string(),
            currency: p.currency.code().to_string(),
            amount: p.amount.amount.to_string(),
            reference: p.reference.clone(),
            journal_entry_id: p.journal_entry_id.map(|id| id.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VendorPayableAgingDto {
    pub vendor_id: String,
    pub vendor_code: String,
    pub vendor_name: String,
    pub currency: String,
    pub current: String,
    pub days_1_to_30: String,
    pub days_31_to_60: String,
    pub days_61_to_90: String,
    pub days_over_90: String,
    pub total_outstanding: String,
}

impl From<&VendorPayableAgingRow> for VendorPayableAgingDto {
    fn from(r: &VendorPayableAgingRow) -> Self {
        Self {
            vendor_id: r.vendor_id.to_string(),
            vendor_code: r.vendor_code.clone(),
            vendor_name: r.vendor_name.clone(),
            currency: r.currency.code().to_string(),
            current: r.current.amount.to_string(),
            days_1_to_30: r.days_1_to_30.amount.to_string(),
            days_31_to_60: r.days_31_to_60.amount.to_string(),
            days_61_to_90: r.days_61_to_90.amount.to_string(),
            days_over_90: r.days_over_90.amount.to_string(),
            total_outstanding: r.total_outstanding.amount.to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Recurring invoices & bills (v1.1.0)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRecurringTemplateInput {
    /// `invoice` or `bill`.
    pub kind: String,
    pub name: String,
    /// Customer ID for invoices, vendor ID for bills.
    pub party_id: String,
    pub frequency: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub due_days: i64,
    pub vendor_reference: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub invoice_lines: Vec<InvoiceLineInput>,
    #[serde(default)]
    pub bill_lines: Vec<BillLineInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecurringTemplateDto {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub party_id: String,
    pub frequency: String,
    pub next_run_date: String,
    pub end_date: Option<String>,
    pub due_days: i64,
    pub is_active: bool,
    pub last_generated_on: Option<String>,
    pub line_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedDocumentDto {
    pub template_name: String,
    pub kind: String,
    pub document_number: String,
    pub document_date: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRecurringResultDto {
    pub created: Vec<GeneratedDocumentDto>,
    pub errors: Vec<String>,
}

// ---------------------------------------------------------------------------
// Bank reconciliation (v1.1.0)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReconciliationInput {
    pub account_id: String,
    pub statement_date: String,
    /// Bank statement ending balance as a decimal string (negative if overdrawn).
    pub ending_balance: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationDto {
    pub id: String,
    pub account_id: String,
    pub statement_date: String,
    pub ending_balance: String,
    pub status: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationLineDto {
    pub journal_line_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub memo: String,
    /// Signed: deposits (debits to the account) positive, withdrawals negative.
    pub amount: String,
    pub cleared: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationWorkspaceDto {
    pub reconciliation: ReconciliationDto,
    pub opening_balance: String,
    pub cleared_total: String,
    /// Statement ending balance − (opening balance + cleared total).
    pub difference: String,
    pub can_complete: bool,
    pub lines: Vec<ReconciliationLineDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnmatchedBankRowDto {
    pub source_line: usize,
    pub date: String,
    pub description: String,
    pub amount: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvMatchResultDto {
    pub matched: usize,
    pub unmatched: Vec<UnmatchedBankRowDto>,
    pub workspace: ReconciliationWorkspaceDto,
}
