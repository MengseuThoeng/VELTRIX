use crate::dtos::{
    CreateVendorInput, PurchaseBillDto, RecordVendorPaymentInput, SaveBillInput, VendorDto,
    VendorPayableAgingDto, VendorPaymentDto,
};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{BillLineDraftSpec, Company, PurchaseBill, Vendor};
use veltrix_infrastructure::{CompanyRepository, PurchasesRepository, VendorRepository};
use veltrix_shared::VeltrixError;

async fn require_active_company(pool: &SqlitePool) -> Result<Company, VeltrixError> {
    CompanyRepository::get_active(pool)
        .await?
        .ok_or_else(|| VeltrixError::NotFound("No company workspace is configured yet".into()))
}

fn parse_decimal(raw: &str, field: &str) -> Result<Decimal, VeltrixError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Decimal::ZERO);
    }
    Decimal::from_str(trimmed)
        .map_err(|_| VeltrixError::Validation(format!("Invalid decimal for {field}: '{raw}'")))
}

fn parse_date(raw: &str, field: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        VeltrixError::Validation(format!(
            "Invalid date for {field}: expected YYYY-MM-DD, got '{raw}'"
        ))
    })
}

fn parse_uuid(raw: &str, field: &str) -> Result<Uuid, VeltrixError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| VeltrixError::Validation(format!("Invalid {field} selection")))
}

pub struct PurchasesService;

impl PurchasesService {
    pub async fn list_vendors(pool: &SqlitePool) -> Result<Vec<VendorDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let vendors = VendorRepository::list_by_company(pool, company.id).await?;
        Ok(vendors.iter().map(VendorDto::from).collect())
    }

    pub async fn create_vendor(
        pool: &SqlitePool,
        input: CreateVendorInput,
    ) -> Result<VendorDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let vendor = Vendor::new(
            company.id,
            input.code,
            input.name,
            input.email,
            input.phone,
            input.address,
        )?;
        VendorRepository::create(pool, &vendor).await?;
        Ok(VendorDto::from(&vendor))
    }

    pub async fn list_bills(pool: &SqlitePool) -> Result<Vec<PurchaseBillDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let bills = PurchasesRepository::list_bills(pool, company.id).await?;
        Ok(bills.iter().map(PurchaseBillDto::from_domain).collect())
    }

    pub async fn save_bill(
        pool: &SqlitePool,
        input: SaveBillInput,
    ) -> Result<PurchaseBillDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let vendor_id = parse_uuid(&input.vendor_id, "vendor")?;
        let bill_date = parse_date(&input.bill_date, "bill date")?;
        let due_date = parse_date(&input.due_date, "due date")?;

        let mut line_specs = Vec::with_capacity(input.lines.len());
        for (idx, l) in input.lines.into_iter().enumerate() {
            let expense_account_id =
                parse_uuid(&l.expense_account_id, &format!("line {} account", idx + 1))?;
            let quantity = parse_decimal(&l.quantity, &format!("line {} quantity", idx + 1))?;
            let unit_price = parse_decimal(&l.unit_price, &format!("line {} unit price", idx + 1))?;
            let tax_rate_percent =
                parse_decimal(&l.tax_rate_percent, &format!("line {} tax rate", idx + 1))?;

            line_specs.push(BillLineDraftSpec {
                description: l.description,
                expense_account_id,
                quantity,
                unit_price,
                tax_rate_percent,
            });
        }

        let saved = if let Some(bill_id_s) = input.bill_id {
            let bill_id = parse_uuid(&bill_id_s, "bill ID")?;
            PurchasesRepository::update_draft_bill(
                pool,
                company.id,
                bill_id,
                vendor_id,
                input.vendor_reference,
                bill_date,
                due_date,
                input.notes,
                line_specs,
            )
            .await?
        } else {
            let draft = PurchaseBill::new_draft(
                company.id,
                String::new(),
                input.vendor_reference,
                vendor_id,
                bill_date,
                due_date,
                company.base_currency,
                input.notes,
                line_specs,
            )?;
            PurchasesRepository::create_draft_bill(pool, draft, company.document_prefix_yearly)
                .await?
        };

        if input.post_immediately {
            let posted = PurchasesRepository::post_bill(
                pool,
                company.id,
                saved.id,
                company.document_prefix_yearly,
            )
            .await?;
            return Ok(PurchaseBillDto::from_domain(&posted));
        }

        Ok(PurchaseBillDto::from_domain(&saved))
    }

    pub async fn post_bill(
        pool: &SqlitePool,
        bill_id: &str,
    ) -> Result<PurchaseBillDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = parse_uuid(bill_id, "bill ID")?;
        let posted =
            PurchasesRepository::post_bill(pool, company.id, id, company.document_prefix_yearly)
                .await?;
        Ok(PurchaseBillDto::from_domain(&posted))
    }

    pub async fn delete_draft_bill(pool: &SqlitePool, bill_id: &str) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = parse_uuid(bill_id, "bill ID")?;
        PurchasesRepository::delete_draft_bill(pool, company.id, id).await
    }

    pub async fn list_payments(pool: &SqlitePool) -> Result<Vec<VendorPaymentDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let payments = PurchasesRepository::list_payments(pool, company.id).await?;
        Ok(payments.iter().map(VendorPaymentDto::from).collect())
    }

    pub async fn record_payment(
        pool: &SqlitePool,
        input: RecordVendorPaymentInput,
    ) -> Result<VendorPaymentDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let vendor_id = parse_uuid(&input.vendor_id, "vendor")?;
        let payment_date = parse_date(&input.payment_date, "payment date")?;
        let payment_account_id = parse_uuid(&input.payment_account_id, "payment account")?;
        let amount = parse_decimal(&input.amount, "payment amount")?;

        let mut allocations = Vec::with_capacity(input.allocations.len());
        for (idx, a) in input.allocations.into_iter().enumerate() {
            let bill_id = parse_uuid(&a.bill_id, &format!("allocation {} bill", idx + 1))?;
            let alloc_amt = parse_decimal(&a.amount, &format!("allocation {} amount", idx + 1))?;
            allocations.push((bill_id, alloc_amt));
        }

        let payment = PurchasesRepository::record_vendor_payment(
            pool,
            company.id,
            vendor_id,
            payment_date,
            payment_account_id,
            company.base_currency,
            amount,
            input.reference,
            allocations,
            company.document_prefix_yearly,
        )
        .await?;

        Ok(VendorPaymentDto::from(&payment))
    }

    pub async fn get_payables_aging(
        pool: &SqlitePool,
        as_of_date: Option<String>,
    ) -> Result<Vec<VendorPayableAgingDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let cutoff = match as_of_date.filter(|s| !s.trim().is_empty()) {
            Some(s) => parse_date(&s, "as-of date")?,
            None => Utc::now().date_naive(),
        };

        let rows = PurchasesRepository::get_payables_aging(
            pool,
            company.id,
            company.base_currency,
            cutoff,
        )
        .await?;

        Ok(rows.iter().map(VendorPayableAgingDto::from).collect())
    }
}
