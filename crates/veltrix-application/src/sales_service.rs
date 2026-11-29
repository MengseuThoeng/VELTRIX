use crate::dtos::{
    CreateCustomerInput, CreateItemInput, CustomerDto, CustomerPaymentDto,
    CustomerReceivableAgingDto, ItemDto, RecordCustomerPaymentInput, SalesInvoiceDto,
    SaveInvoiceInput,
};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{Company, Customer, InvoiceLineDraftSpec, Item, ItemKind, SalesInvoice};
use veltrix_infrastructure::{
    CompanyRepository, CustomerRepository, ItemRepository, SalesRepository,
};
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

pub struct SalesService;

impl SalesService {
    pub async fn list_customers(pool: &SqlitePool) -> Result<Vec<CustomerDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let customers = CustomerRepository::list_by_company(pool, company.id).await?;
        Ok(customers.iter().map(CustomerDto::from).collect())
    }

    pub async fn create_customer(
        pool: &SqlitePool,
        input: CreateCustomerInput,
    ) -> Result<CustomerDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let customer = Customer::new(
            company.id,
            input.code,
            input.name,
            input.email,
            input.phone,
            input.address,
        )?;
        CustomerRepository::create(pool, &customer).await?;
        Ok(CustomerDto::from(&customer))
    }

    pub async fn list_items(pool: &SqlitePool) -> Result<Vec<ItemDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let items = ItemRepository::list_by_company(pool, company.id).await?;
        Ok(items.iter().map(ItemDto::from).collect())
    }

    pub async fn create_item(
        pool: &SqlitePool,
        input: CreateItemInput,
    ) -> Result<ItemDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let kind = ItemKind::from_str(&input.kind)?;
        let price = parse_decimal(&input.unit_price, "unit price")?;
        let income_account_id = parse_uuid(&input.income_account_id, "income account")?;

        let item = Item::new(
            company.id,
            input.code,
            input.name,
            kind,
            price,
            company.base_currency,
            income_account_id,
            input.description,
        )?;
        ItemRepository::create(pool, &item).await?;
        Ok(ItemDto::from(&item))
    }

    pub async fn list_invoices(pool: &SqlitePool) -> Result<Vec<SalesInvoiceDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let invoices = SalesRepository::list_invoices(pool, company.id).await?;
        Ok(invoices.iter().map(SalesInvoiceDto::from_domain).collect())
    }

    pub async fn save_invoice(
        pool: &SqlitePool,
        input: SaveInvoiceInput,
    ) -> Result<SalesInvoiceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let customer_id = parse_uuid(&input.customer_id, "customer")?;
        let issue_date = parse_date(&input.issue_date, "issue date")?;
        let due_date = parse_date(&input.due_date, "due date")?;

        let mut line_specs = Vec::with_capacity(input.lines.len());
        for (idx, l) in input.lines.into_iter().enumerate() {
            let item_id = l
                .item_id
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_uuid(&s, &format!("line {} item", idx + 1)))
                .transpose()?;
            let income_account_id =
                parse_uuid(&l.income_account_id, &format!("line {} account", idx + 1))?;
            let quantity = parse_decimal(&l.quantity, &format!("line {} quantity", idx + 1))?;
            let unit_price = parse_decimal(&l.unit_price, &format!("line {} unit price", idx + 1))?;
            let tax_rate_percent =
                parse_decimal(&l.tax_rate_percent, &format!("line {} tax rate", idx + 1))?;

            line_specs.push(InvoiceLineDraftSpec {
                item_id,
                description: l.description,
                income_account_id,
                quantity,
                unit_price,
                tax_rate_percent,
            });
        }

        let saved = if let Some(inv_id_s) = input.invoice_id {
            let inv_id = parse_uuid(&inv_id_s, "invoice ID")?;
            SalesRepository::update_draft_invoice(
                pool,
                company.id,
                inv_id,
                customer_id,
                issue_date,
                due_date,
                input.notes,
                line_specs,
            )
            .await?
        } else {
            let draft = SalesInvoice::new_draft(
                company.id,
                String::new(),
                customer_id,
                issue_date,
                due_date,
                company.base_currency,
                input.notes,
                line_specs,
            )?;
            SalesRepository::create_draft_invoice(pool, draft, company.document_prefix_yearly)
                .await?
        };

        if input.post_immediately {
            let posted = SalesRepository::post_invoice(
                pool,
                company.id,
                saved.id,
                company.document_prefix_yearly,
            )
            .await?;
            return Ok(SalesInvoiceDto::from_domain(&posted));
        }

        Ok(SalesInvoiceDto::from_domain(&saved))
    }

    pub async fn post_invoice(
        pool: &SqlitePool,
        invoice_id: &str,
    ) -> Result<SalesInvoiceDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = parse_uuid(invoice_id, "invoice ID")?;
        let posted =
            SalesRepository::post_invoice(pool, company.id, id, company.document_prefix_yearly)
                .await?;
        Ok(SalesInvoiceDto::from_domain(&posted))
    }

    pub async fn delete_draft_invoice(
        pool: &SqlitePool,
        invoice_id: &str,
    ) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        let id = parse_uuid(invoice_id, "invoice ID")?;
        SalesRepository::delete_draft_invoice(pool, company.id, id).await
    }

    pub async fn list_payments(pool: &SqlitePool) -> Result<Vec<CustomerPaymentDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let payments = SalesRepository::list_payments(pool, company.id).await?;
        Ok(payments.iter().map(CustomerPaymentDto::from).collect())
    }

    pub async fn record_payment(
        pool: &SqlitePool,
        input: RecordCustomerPaymentInput,
    ) -> Result<CustomerPaymentDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let customer_id = parse_uuid(&input.customer_id, "customer")?;
        let payment_date = parse_date(&input.payment_date, "payment date")?;
        let deposit_account_id = parse_uuid(&input.deposit_account_id, "deposit account")?;
        let amount = parse_decimal(&input.amount, "payment amount")?;

        let mut allocations = Vec::with_capacity(input.allocations.len());
        for (idx, a) in input.allocations.into_iter().enumerate() {
            let inv_id = parse_uuid(&a.invoice_id, &format!("allocation {} invoice", idx + 1))?;
            let alloc_amt = parse_decimal(&a.amount, &format!("allocation {} amount", idx + 1))?;
            allocations.push((inv_id, alloc_amt));
        }

        let payment = SalesRepository::record_customer_payment(
            pool,
            company.id,
            customer_id,
            payment_date,
            deposit_account_id,
            company.base_currency,
            amount,
            input.reference,
            allocations,
            company.document_prefix_yearly,
        )
        .await?;

        Ok(CustomerPaymentDto::from(&payment))
    }

    pub async fn get_receivables_aging(
        pool: &SqlitePool,
        as_of_date: Option<String>,
    ) -> Result<Vec<CustomerReceivableAgingDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let cutoff = match as_of_date.filter(|s| !s.trim().is_empty()) {
            Some(s) => parse_date(&s, "as-of date")?,
            None => Utc::now().date_naive(),
        };

        let rows =
            SalesRepository::get_receivables_aging(pool, company.id, company.base_currency, cutoff)
                .await?;

        Ok(rows.iter().map(CustomerReceivableAgingDto::from).collect())
    }
}
