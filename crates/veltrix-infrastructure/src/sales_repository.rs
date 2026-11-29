use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{
    AccountType, Customer, CustomerPayment, InvoiceLineDraftSpec, InvoiceStatus, Item, ItemKind,
    PaymentAllocation, SalesInvoice, SalesInvoiceLine,
};
use veltrix_shared::{Currency, Money, VeltrixError};

use crate::journal_repository::JournalRepository;
use crate::repositories::{AccountRepository, PeriodRepository};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerReceivableAgingRow {
    pub customer_id: Uuid,
    pub customer_code: String,
    pub customer_name: String,
    pub currency: Currency,
    pub current: Money,
    pub days_1_to_30: Money,
    pub days_31_to_60: Money,
    pub days_61_to_90: Money,
    pub days_over_90: Money,
    pub total_outstanding: Money,
}

fn map_sqlx_error(err: sqlx::Error) -> VeltrixError {
    if let sqlx::Error::Database(db_err) = &err {
        let msg = db_err.message();
        if msg.contains("UNIQUE constraint failed") {
            return VeltrixError::Conflict(format!("Duplicate record violates uniqueness: {msg}"));
        }
        if msg.contains("FOREIGN KEY constraint failed") {
            return VeltrixError::Validation(
                "Referenced company, customer, item, or account does not exist".to_string(),
            );
        }
    }
    VeltrixError::Database(err.to_string())
}

fn parse_uuid(value: &str) -> Result<Uuid, VeltrixError> {
    Uuid::parse_str(value).map_err(|e| VeltrixError::Database(format!("Invalid UUID in DB: {e}")))
}

fn parse_utc(value: &str) -> Result<DateTime<Utc>, VeltrixError> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| VeltrixError::Database(format!("Invalid timestamp in DB: {e}")))
}

fn parse_date(value: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|e| VeltrixError::Database(format!("Invalid date in DB: {e}")))
}

fn parse_decimal(value: &str) -> Result<Decimal, VeltrixError> {
    Decimal::from_str(value)
        .map_err(|e| VeltrixError::Database(format!("Invalid decimal in DB: {e}")))
}

pub struct CustomerRepository;

impl CustomerRepository {
    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<Customer>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, code, name, email, phone, address, is_active, created_at, updated_at
            FROM customers
            WHERE company_id = ?1
            ORDER BY code ASC
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let act_i: i64 = row.try_get("is_active").map_err(map_sqlx_error)?;
            let created_s: String = row.try_get("created_at").map_err(map_sqlx_error)?;
            let updated_s: String = row.try_get("updated_at").map_err(map_sqlx_error)?;

            list.push(Customer {
                id: parse_uuid(&id_s)?,
                company_id: parse_uuid(&comp_s)?,
                code: row.try_get("code").map_err(map_sqlx_error)?,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                email: row.try_get("email").map_err(map_sqlx_error)?,
                phone: row.try_get("phone").map_err(map_sqlx_error)?,
                address: row.try_get("address").map_err(map_sqlx_error)?,
                is_active: act_i == 1,
                created_at: parse_utc(&created_s)?,
                updated_at: parse_utc(&updated_s)?,
            });
        }
        Ok(list)
    }

    pub async fn create(pool: &SqlitePool, customer: &Customer) -> Result<(), VeltrixError> {
        sqlx::query(
            r#"
            INSERT INTO customers (
                id, company_id, code, name, email, phone, address, is_active, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
        )
        .bind(customer.id.to_string())
        .bind(customer.company_id.to_string())
        .bind(&customer.code)
        .bind(&customer.name)
        .bind(&customer.email)
        .bind(&customer.phone)
        .bind(&customer.address)
        .bind(if customer.is_active { 1_i64 } else { 0_i64 })
        .bind(customer.created_at.to_rfc3339())
        .bind(customer.updated_at.to_rfc3339())
        .execute(pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }
}

pub struct ItemRepository;

impl ItemRepository {
    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<Item>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, code, name, kind, unit_price_minor, currency,
                   income_account_id, description, is_active, created_at, updated_at
            FROM items
            WHERE company_id = ?1
            ORDER BY code ASC
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let kind_s: String = row.try_get("kind").map_err(map_sqlx_error)?;
            let price_m: i64 = row.try_get("unit_price_minor").map_err(map_sqlx_error)?;
            let curr_s: String = row.try_get("currency").map_err(map_sqlx_error)?;
            let acct_s: String = row.try_get("income_account_id").map_err(map_sqlx_error)?;
            let act_i: i64 = row.try_get("is_active").map_err(map_sqlx_error)?;
            let created_s: String = row.try_get("created_at").map_err(map_sqlx_error)?;
            let updated_s: String = row.try_get("updated_at").map_err(map_sqlx_error)?;

            let currency = Currency::from_code(&curr_s)?;
            list.push(Item {
                id: parse_uuid(&id_s)?,
                company_id: parse_uuid(&comp_s)?,
                code: row.try_get("code").map_err(map_sqlx_error)?,
                name: row.try_get("name").map_err(map_sqlx_error)?,
                kind: ItemKind::from_str(&kind_s)?,
                unit_price: Money::from_minor_units(price_m, currency),
                income_account_id: parse_uuid(&acct_s)?,
                description: row.try_get("description").map_err(map_sqlx_error)?,
                is_active: act_i == 1,
                created_at: parse_utc(&created_s)?,
                updated_at: parse_utc(&updated_s)?,
            });
        }
        Ok(list)
    }

    pub async fn create(pool: &SqlitePool, item: &Item) -> Result<(), VeltrixError> {
        let accounts = AccountRepository::list_by_company(pool, item.company_id).await?;
        let acct = accounts
            .iter()
            .find(|a| a.id == item.income_account_id && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Selected income account does not exist or is inactive".to_string(),
                )
            })?;
        if acct.account_type != AccountType::Revenue {
            return Err(VeltrixError::Validation(
                "Item income account must be a Revenue account".to_string(),
            ));
        }

        sqlx::query(
            r#"
            INSERT INTO items (
                id, company_id, code, name, kind, unit_price_minor, currency,
                income_account_id, description, is_active, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            "#,
        )
        .bind(item.id.to_string())
        .bind(item.company_id.to_string())
        .bind(&item.code)
        .bind(&item.name)
        .bind(item.kind.as_str())
        .bind(item.unit_price.to_minor_units()?)
        .bind(item.unit_price.currency.code())
        .bind(item.income_account_id.to_string())
        .bind(&item.description)
        .bind(if item.is_active { 1_i64 } else { 0_i64 })
        .bind(item.created_at.to_rfc3339())
        .bind(item.updated_at.to_rfc3339())
        .execute(pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }
}

pub struct SalesRepository;

impl SalesRepository {
    async fn load_invoices_internal(
        pool: &SqlitePool,
        company_id: Uuid,
        invoice_id: Option<Uuid>,
    ) -> Result<Vec<SalesInvoice>, VeltrixError> {
        let rows = if let Some(id) = invoice_id {
            sqlx::query(
                r#"
                SELECT id, company_id, invoice_number, customer_id, issue_date, due_date,
                       status, currency, subtotal_minor, tax_total_minor, total_minor,
                       amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
                FROM sales_invoices
                WHERE company_id = ?1 AND id = ?2
                "#,
            )
            .bind(company_id.to_string())
            .bind(id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        } else {
            sqlx::query(
                r#"
                SELECT id, company_id, invoice_number, customer_id, issue_date, due_date,
                       status, currency, subtotal_minor, tax_total_minor, total_minor,
                       amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
                FROM sales_invoices
                WHERE company_id = ?1
                ORDER BY issue_date DESC, created_at DESC
                "#,
            )
            .bind(company_id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        };

        if rows.is_empty() {
            return Ok(Vec::new());
        }

        let line_rows = if let Some(id) = invoice_id {
            sqlx::query(
                r#"
                SELECT l.id, l.invoice_id, l.line_number, l.item_id, l.description,
                       l.income_account_id, l.quantity, l.unit_price_minor, l.tax_rate_percent,
                       l.line_subtotal_minor, l.line_tax_minor, l.line_total_minor, i.currency
                FROM sales_invoice_lines l
                INNER JOIN sales_invoices i ON i.id = l.invoice_id
                WHERE i.company_id = ?1 AND i.id = ?2
                ORDER BY l.line_number ASC
                "#,
            )
            .bind(company_id.to_string())
            .bind(id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        } else {
            sqlx::query(
                r#"
                SELECT l.id, l.invoice_id, l.line_number, l.item_id, l.description,
                       l.income_account_id, l.quantity, l.unit_price_minor, l.tax_rate_percent,
                       l.line_subtotal_minor, l.line_tax_minor, l.line_total_minor, i.currency
                FROM sales_invoice_lines l
                INNER JOIN sales_invoices i ON i.id = l.invoice_id
                WHERE i.company_id = ?1
                ORDER BY l.invoice_id ASC, l.line_number ASC
                "#,
            )
            .bind(company_id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        };

        let mut lines_by_invoice: HashMap<Uuid, Vec<SalesInvoiceLine>> = HashMap::new();
        for lrow in line_rows {
            let id_s: String = lrow.try_get("id").map_err(map_sqlx_error)?;
            let inv_s: String = lrow.try_get("invoice_id").map_err(map_sqlx_error)?;
            let line_num: i64 = lrow.try_get("line_number").map_err(map_sqlx_error)?;
            let item_opt: Option<String> = lrow.try_get("item_id").map_err(map_sqlx_error)?;
            let acct_s: String = lrow.try_get("income_account_id").map_err(map_sqlx_error)?;
            let qty_s: String = lrow.try_get("quantity").map_err(map_sqlx_error)?;
            let price_m: i64 = lrow.try_get("unit_price_minor").map_err(map_sqlx_error)?;
            let tax_s: String = lrow.try_get("tax_rate_percent").map_err(map_sqlx_error)?;
            let sub_m: i64 = lrow
                .try_get("line_subtotal_minor")
                .map_err(map_sqlx_error)?;
            let tax_m: i64 = lrow.try_get("line_tax_minor").map_err(map_sqlx_error)?;
            let tot_m: i64 = lrow.try_get("line_total_minor").map_err(map_sqlx_error)?;
            let curr_s: String = lrow.try_get("currency").map_err(map_sqlx_error)?;

            let currency = Currency::from_code(&curr_s)?;
            let inv_id = parse_uuid(&inv_s)?;

            lines_by_invoice
                .entry(inv_id)
                .or_default()
                .push(SalesInvoiceLine {
                    id: parse_uuid(&id_s)?,
                    invoice_id: inv_id,
                    line_number: line_num as u32,
                    item_id: item_opt.as_deref().map(parse_uuid).transpose()?,
                    description: lrow.try_get("description").map_err(map_sqlx_error)?,
                    income_account_id: parse_uuid(&acct_s)?,
                    quantity: parse_decimal(&qty_s)?,
                    unit_price: Money::from_minor_units(price_m, currency),
                    tax_rate_percent: parse_decimal(&tax_s)?,
                    line_subtotal: Money::from_minor_units(sub_m, currency),
                    line_tax: Money::from_minor_units(tax_m, currency),
                    line_total: Money::from_minor_units(tot_m, currency),
                });
        }

        let mut invoices = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let cust_s: String = row.try_get("customer_id").map_err(map_sqlx_error)?;
            let issue_s: String = row.try_get("issue_date").map_err(map_sqlx_error)?;
            let due_s: String = row.try_get("due_date").map_err(map_sqlx_error)?;
            let status_s: String = row.try_get("status").map_err(map_sqlx_error)?;
            let curr_s: String = row.try_get("currency").map_err(map_sqlx_error)?;
            let sub_m: i64 = row.try_get("subtotal_minor").map_err(map_sqlx_error)?;
            let tax_m: i64 = row.try_get("tax_total_minor").map_err(map_sqlx_error)?;
            let tot_m: i64 = row.try_get("total_minor").map_err(map_sqlx_error)?;
            let paid_m: i64 = row.try_get("amount_paid_minor").map_err(map_sqlx_error)?;
            let je_opt: Option<String> = row.try_get("journal_entry_id").map_err(map_sqlx_error)?;
            let posted_opt: Option<String> = row.try_get("posted_at").map_err(map_sqlx_error)?;
            let created_s: String = row.try_get("created_at").map_err(map_sqlx_error)?;
            let updated_s: String = row.try_get("updated_at").map_err(map_sqlx_error)?;

            let currency = Currency::from_code(&curr_s)?;
            let id = parse_uuid(&id_s)?;

            invoices.push(SalesInvoice {
                id,
                company_id: parse_uuid(&comp_s)?,
                invoice_number: row.try_get("invoice_number").map_err(map_sqlx_error)?,
                customer_id: parse_uuid(&cust_s)?,
                issue_date: parse_date(&issue_s)?,
                due_date: parse_date(&due_s)?,
                status: InvoiceStatus::from_str(&status_s)?,
                currency,
                subtotal: Money::from_minor_units(sub_m, currency),
                tax_total: Money::from_minor_units(tax_m, currency),
                total: Money::from_minor_units(tot_m, currency),
                amount_paid: Money::from_minor_units(paid_m, currency),
                notes: row.try_get("notes").map_err(map_sqlx_error)?,
                journal_entry_id: je_opt.as_deref().map(parse_uuid).transpose()?,
                posted_at: posted_opt.as_deref().map(parse_utc).transpose()?,
                created_at: parse_utc(&created_s)?,
                updated_at: parse_utc(&updated_s)?,
                lines: lines_by_invoice.remove(&id).unwrap_or_default(),
            });
        }

        Ok(invoices)
    }

    pub async fn list_invoices(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<SalesInvoice>, VeltrixError> {
        Self::load_invoices_internal(pool, company_id, None).await
    }

    pub async fn get_invoice(
        pool: &SqlitePool,
        company_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<SalesInvoice, VeltrixError> {
        Self::load_invoices_internal(pool, company_id, Some(invoice_id))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| VeltrixError::NotFound(format!("Invoice {invoice_id} not found")))
    }

    pub async fn create_draft_invoice(
        pool: &SqlitePool,
        mut invoice: SalesInvoice,
        yearly_prefix: bool,
    ) -> Result<SalesInvoice, VeltrixError> {
        let customers = CustomerRepository::list_by_company(pool, invoice.company_id).await?;
        if !customers
            .iter()
            .any(|c| c.id == invoice.customer_id && c.is_active)
        {
            return Err(VeltrixError::Validation(
                "Selected customer does not exist or is inactive".to_string(),
            ));
        }

        let accounts = AccountRepository::list_by_company(pool, invoice.company_id).await?;
        for line in &invoice.lines {
            if !accounts
                .iter()
                .any(|a| a.id == line.income_account_id && a.is_active)
            {
                return Err(VeltrixError::Validation(format!(
                    "Line {}: income account does not exist or is inactive",
                    line.line_number
                )));
            }
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        invoice.invoice_number = JournalRepository::next_document_number(
            &mut tx,
            invoice.company_id,
            "sales_invoice",
            "INV",
            invoice.issue_date.year(),
            yearly_prefix,
        )
        .await?;

        sqlx::query(
            r#"
            INSERT INTO sales_invoices (
                id, company_id, invoice_number, customer_id, issue_date, due_date,
                status, currency, subtotal_minor, tax_total_minor, total_minor,
                amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'draft', ?7, ?8, ?9, ?10, 0, ?11, NULL, NULL, ?12, ?13)
            "#,
        )
        .bind(invoice.id.to_string())
        .bind(invoice.company_id.to_string())
        .bind(&invoice.invoice_number)
        .bind(invoice.customer_id.to_string())
        .bind(invoice.issue_date.to_string())
        .bind(invoice.due_date.to_string())
        .bind(invoice.currency.code())
        .bind(invoice.subtotal.to_minor_units()?)
        .bind(invoice.tax_total.to_minor_units()?)
        .bind(invoice.total.to_minor_units()?)
        .bind(&invoice.notes)
        .bind(invoice.created_at.to_rfc3339())
        .bind(invoice.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        for line in &invoice.lines {
            sqlx::query(
                r#"
                INSERT INTO sales_invoice_lines (
                    id, invoice_id, line_number, item_id, description, income_account_id,
                    quantity, unit_price_minor, tax_rate_percent, line_subtotal_minor,
                    line_tax_minor, line_total_minor
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                "#,
            )
            .bind(line.id.to_string())
            .bind(invoice.id.to_string())
            .bind(i64::from(line.line_number))
            .bind(line.item_id.map(|id| id.to_string()))
            .bind(&line.description)
            .bind(line.income_account_id.to_string())
            .bind(line.quantity.to_string())
            .bind(line.unit_price.to_minor_units()?)
            .bind(line.tax_rate_percent.to_string())
            .bind(line.line_subtotal.to_minor_units()?)
            .bind(line.line_tax.to_minor_units()?)
            .bind(line.line_total.to_minor_units()?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(invoice)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_draft_invoice(
        pool: &SqlitePool,
        company_id: Uuid,
        invoice_id: Uuid,
        customer_id: Uuid,
        issue_date: NaiveDate,
        due_date: NaiveDate,
        notes: Option<String>,
        line_specs: Vec<InvoiceLineDraftSpec>,
    ) -> Result<SalesInvoice, VeltrixError> {
        let existing = Self::get_invoice(pool, company_id, invoice_id).await?;
        if existing.status != InvoiceStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Only draft invoices can be edited".to_string(),
            ));
        }

        let customers = CustomerRepository::list_by_company(pool, company_id).await?;
        if !customers.iter().any(|c| c.id == customer_id && c.is_active) {
            return Err(VeltrixError::Validation(
                "Selected customer does not exist or is inactive".to_string(),
            ));
        }

        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let rebuilt = SalesInvoice::new_draft(
            company_id,
            existing.invoice_number.clone(),
            customer_id,
            issue_date,
            due_date,
            existing.currency,
            notes,
            line_specs,
        )?;

        for line in &rebuilt.lines {
            if !accounts
                .iter()
                .any(|a| a.id == line.income_account_id && a.is_active)
            {
                return Err(VeltrixError::Validation(format!(
                    "Line {}: income account does not exist or is inactive",
                    line.line_number
                )));
            }
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let now_str = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            UPDATE sales_invoices
            SET customer_id = ?1, issue_date = ?2, due_date = ?3,
                subtotal_minor = ?4, tax_total_minor = ?5, total_minor = ?6,
                notes = ?7, updated_at = ?8
            WHERE id = ?9 AND company_id = ?10 AND status = 'draft'
            "#,
        )
        .bind(customer_id.to_string())
        .bind(issue_date.to_string())
        .bind(due_date.to_string())
        .bind(rebuilt.subtotal.to_minor_units()?)
        .bind(rebuilt.tax_total.to_minor_units()?)
        .bind(rebuilt.total.to_minor_units()?)
        .bind(&rebuilt.notes)
        .bind(&now_str)
        .bind(invoice_id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        sqlx::query("DELETE FROM sales_invoice_lines WHERE invoice_id = ?1")
            .bind(invoice_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        for line in &rebuilt.lines {
            sqlx::query(
                r#"
                INSERT INTO sales_invoice_lines (
                    id, invoice_id, line_number, item_id, description, income_account_id,
                    quantity, unit_price_minor, tax_rate_percent, line_subtotal_minor,
                    line_tax_minor, line_total_minor
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                "#,
            )
            .bind(line.id.to_string())
            .bind(invoice_id.to_string())
            .bind(i64::from(line.line_number))
            .bind(line.item_id.map(|id| id.to_string()))
            .bind(&line.description)
            .bind(line.income_account_id.to_string())
            .bind(line.quantity.to_string())
            .bind(line.unit_price.to_minor_units()?)
            .bind(line.tax_rate_percent.to_string())
            .bind(line.line_subtotal.to_minor_units()?)
            .bind(line.line_tax.to_minor_units()?)
            .bind(line.line_total.to_minor_units()?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        tx.commit().await.map_err(map_sqlx_error)?;
        Self::get_invoice(pool, company_id, invoice_id).await
    }

    pub async fn delete_draft_invoice(
        pool: &SqlitePool,
        company_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<(), VeltrixError> {
        let existing = Self::get_invoice(pool, company_id, invoice_id).await?;
        if existing.status != InvoiceStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Only draft invoices can be deleted".to_string(),
            ));
        }

        sqlx::query(
            "DELETE FROM sales_invoices WHERE id = ?1 AND company_id = ?2 AND status = 'draft'",
        )
        .bind(invoice_id.to_string())
        .bind(company_id.to_string())
        .execute(pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }

    /// Atomically posts a draft invoice and records its balanced AR/Revenue/Tax journal entry.
    pub async fn post_invoice(
        pool: &SqlitePool,
        company_id: Uuid,
        invoice_id: Uuid,
        yearly_prefix: bool,
    ) -> Result<SalesInvoice, VeltrixError> {
        let mut invoice = Self::get_invoice(pool, company_id, invoice_id).await?;
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        let ar_acct = accounts
            .iter()
            .find(|a| a.code == "1200" && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Active Accounts Receivable account (1200) is required to post invoices"
                        .to_string(),
                )
            })?;
        let tax_acct_id = accounts
            .iter()
            .find(|a| a.code == "2100" && a.is_active)
            .map(|a| a.id);

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let je_number = JournalRepository::next_document_number(
            &mut tx,
            company_id,
            "journal_entry",
            "JE",
            invoice.issue_date.year(),
            yearly_prefix,
        )
        .await?;

        let journal = invoice.build_posting_journal(
            je_number,
            ar_acct.id,
            tax_acct_id,
            &accounts,
            &periods,
        )?;

        JournalRepository::insert_entry_tx(&mut tx, &journal).await?;

        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let res = sqlx::query(
            r#"
            UPDATE sales_invoices
            SET status = 'posted', journal_entry_id = ?1, posted_at = ?2, updated_at = ?2
            WHERE id = ?3 AND company_id = ?4 AND status = 'draft'
            "#,
        )
        .bind(journal.id.to_string())
        .bind(&now_str)
        .bind(invoice.id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        if res.rows_affected() == 0 {
            return Err(VeltrixError::InvalidStateTransition(
                "Invoice is not in draft status".to_string(),
            ));
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, 'sales_invoice.posted', 'sales_invoice', ?3, ?4, ?5)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(invoice.id.to_string())
        .bind(format!(
            "Posted invoice {} ({} {}) via {}",
            invoice.invoice_number, invoice.total.amount, invoice.currency, journal.entry_number
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;

        invoice.status = InvoiceStatus::Posted;
        invoice.journal_entry_id = Some(journal.id);
        invoice.posted_at = Some(now);
        Ok(invoice)
    }

    /// Atomically records a customer payment, allocates it against posted invoices,
    /// updates invoice paid totals/statuses, and posts the Cash/AR journal entry.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_customer_payment(
        pool: &SqlitePool,
        company_id: Uuid,
        customer_id: Uuid,
        payment_date: NaiveDate,
        deposit_account_id: Uuid,
        currency: Currency,
        amount: Decimal,
        reference: Option<String>,
        allocations: Vec<(Uuid, Decimal)>,
        yearly_prefix: bool,
    ) -> Result<CustomerPayment, VeltrixError> {
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        let deposit_acct = accounts
            .iter()
            .find(|a| a.id == deposit_account_id && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Deposit account does not exist or is inactive".to_string(),
                )
            })?;
        if deposit_acct.account_type != AccountType::Asset {
            return Err(VeltrixError::Validation(
                "Payment deposit account must be an Asset (Cash/Bank) account".to_string(),
            ));
        }

        let ar_acct = accounts
            .iter()
            .find(|a| a.code == "1200" && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Active Accounts Receivable account (1200) is required".to_string(),
                )
            })?;

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let pay_number = JournalRepository::next_document_number(
            &mut tx,
            company_id,
            "customer_payment",
            "PAY",
            payment_date.year(),
            yearly_prefix,
        )
        .await?;
        let je_number = JournalRepository::next_document_number(
            &mut tx,
            company_id,
            "journal_entry",
            "JE",
            payment_date.year(),
            yearly_prefix,
        )
        .await?;

        let (payment, journal) = CustomerPayment::create_with_journal(
            company_id,
            pay_number,
            je_number,
            customer_id,
            payment_date,
            deposit_account_id,
            ar_acct.id,
            currency,
            amount,
            reference,
            allocations,
            &accounts,
            &periods,
        )?;

        JournalRepository::insert_entry_tx(&mut tx, &journal).await?;

        sqlx::query(
            r#"
            INSERT INTO customer_payments (
                id, company_id, payment_number, customer_id, payment_date,
                deposit_account_id, currency, amount_minor, reference, journal_entry_id, created_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            "#,
        )
        .bind(payment.id.to_string())
        .bind(company_id.to_string())
        .bind(&payment.payment_number)
        .bind(payment.customer_id.to_string())
        .bind(payment.payment_date.to_string())
        .bind(payment.deposit_account_id.to_string())
        .bind(payment.currency.code())
        .bind(payment.amount.to_minor_units()?)
        .bind(&payment.reference)
        .bind(journal.id.to_string())
        .bind(payment.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        let now_str = Utc::now().to_rfc3339();
        for alloc in &payment.allocations {
            let mut invoice = Self::get_invoice(pool, company_id, alloc.invoice_id).await?;
            if invoice.customer_id != customer_id {
                return Err(VeltrixError::Validation(format!(
                    "Invoice {} belongs to a different customer",
                    invoice.invoice_number
                )));
            }

            invoice.apply_payment(alloc.amount)?;

            sqlx::query(
                r#"
                INSERT INTO customer_payment_allocations (id, payment_id, invoice_id, amount_minor)
                VALUES (?1, ?2, ?3, ?4)
                "#,
            )
            .bind(alloc.id.to_string())
            .bind(payment.id.to_string())
            .bind(alloc.invoice_id.to_string())
            .bind(alloc.amount.to_minor_units()?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

            sqlx::query(
                r#"
                UPDATE sales_invoices
                SET amount_paid_minor = ?1, status = ?2, updated_at = ?3
                WHERE id = ?4 AND company_id = ?5
                "#,
            )
            .bind(invoice.amount_paid.to_minor_units()?)
            .bind(invoice.status.as_str())
            .bind(&now_str)
            .bind(invoice.id.to_string())
            .bind(company_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, 'customer_payment.recorded', 'customer_payment', ?3, ?4, ?5)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(payment.id.to_string())
        .bind(format!(
            "Recorded payment {} ({} {}) via {}",
            payment.payment_number, payment.amount.amount, payment.currency, journal.entry_number
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;
        Ok(payment)
    }

    pub async fn list_payments(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<CustomerPayment>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, payment_number, customer_id, payment_date,
                   deposit_account_id, currency, amount_minor, reference, journal_entry_id, created_at
            FROM customer_payments
            WHERE company_id = ?1
            ORDER BY payment_date DESC, created_at DESC
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let alloc_rows = sqlx::query(
            r#"
            SELECT a.id, a.payment_id, a.invoice_id, a.amount_minor, p.currency
            FROM customer_payment_allocations a
            INNER JOIN customer_payments p ON p.id = a.payment_id
            WHERE p.company_id = ?1
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut allocs_by_pay: HashMap<Uuid, Vec<PaymentAllocation>> = HashMap::new();
        for arow in alloc_rows {
            let id_s: String = arow.try_get("id").map_err(map_sqlx_error)?;
            let pay_s: String = arow.try_get("payment_id").map_err(map_sqlx_error)?;
            let inv_s: String = arow.try_get("invoice_id").map_err(map_sqlx_error)?;
            let amt_m: i64 = arow.try_get("amount_minor").map_err(map_sqlx_error)?;
            let curr_s: String = arow.try_get("currency").map_err(map_sqlx_error)?;

            let pay_id = parse_uuid(&pay_s)?;
            let currency = Currency::from_code(&curr_s)?;
            allocs_by_pay
                .entry(pay_id)
                .or_default()
                .push(PaymentAllocation {
                    id: parse_uuid(&id_s)?,
                    payment_id: pay_id,
                    invoice_id: parse_uuid(&inv_s)?,
                    amount: Money::from_minor_units(amt_m, currency),
                });
        }

        let mut payments = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let cust_s: String = row.try_get("customer_id").map_err(map_sqlx_error)?;
            let date_s: String = row.try_get("payment_date").map_err(map_sqlx_error)?;
            let dep_s: String = row.try_get("deposit_account_id").map_err(map_sqlx_error)?;
            let curr_s: String = row.try_get("currency").map_err(map_sqlx_error)?;
            let amt_m: i64 = row.try_get("amount_minor").map_err(map_sqlx_error)?;
            let je_opt: Option<String> = row.try_get("journal_entry_id").map_err(map_sqlx_error)?;
            let created_s: String = row.try_get("created_at").map_err(map_sqlx_error)?;

            let id = parse_uuid(&id_s)?;
            let currency = Currency::from_code(&curr_s)?;
            payments.push(CustomerPayment {
                id,
                company_id: parse_uuid(&comp_s)?,
                payment_number: row.try_get("payment_number").map_err(map_sqlx_error)?,
                customer_id: parse_uuid(&cust_s)?,
                payment_date: parse_date(&date_s)?,
                deposit_account_id: parse_uuid(&dep_s)?,
                currency,
                amount: Money::from_minor_units(amt_m, currency),
                reference: row.try_get("reference").map_err(map_sqlx_error)?,
                journal_entry_id: je_opt.as_deref().map(parse_uuid).transpose()?,
                created_at: parse_utc(&created_s)?,
                allocations: allocs_by_pay.remove(&id).unwrap_or_default(),
            });
        }

        Ok(payments)
    }

    /// Computes Accounts Receivable aging strictly from posted/partially_paid invoices.
    pub async fn get_receivables_aging(
        pool: &SqlitePool,
        company_id: Uuid,
        base_currency: Currency,
        as_of_date: NaiveDate,
    ) -> Result<Vec<CustomerReceivableAgingRow>, VeltrixError> {
        let customers = CustomerRepository::list_by_company(pool, company_id).await?;
        let invoices = Self::list_invoices(pool, company_id).await?;

        let mut customer_map: HashMap<Uuid, CustomerReceivableAgingRow> = HashMap::new();

        for inv in invoices {
            if !matches!(
                inv.status,
                InvoiceStatus::Posted | InvoiceStatus::PartiallyPaid
            ) {
                continue;
            }
            if inv.issue_date > as_of_date {
                continue;
            }

            let outstanding = inv.outstanding_amount()?;
            if outstanding.is_zero() {
                continue;
            }

            let entry = customer_map.entry(inv.customer_id).or_insert_with(|| {
                let cust = customers.iter().find(|c| c.id == inv.customer_id);
                CustomerReceivableAgingRow {
                    customer_id: inv.customer_id,
                    customer_code: cust.map(|c| c.code.clone()).unwrap_or_default(),
                    customer_name: cust
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Unknown".into()),
                    currency: base_currency,
                    current: Money::zero(base_currency),
                    days_1_to_30: Money::zero(base_currency),
                    days_31_to_60: Money::zero(base_currency),
                    days_61_to_90: Money::zero(base_currency),
                    days_over_90: Money::zero(base_currency),
                    total_outstanding: Money::zero(base_currency),
                }
            });

            let days_past_due = (as_of_date - inv.due_date).num_days();
            if days_past_due <= 0 {
                entry.current = entry.current.add(&outstanding)?;
            } else if days_past_due <= 30 {
                entry.days_1_to_30 = entry.days_1_to_30.add(&outstanding)?;
            } else if days_past_due <= 60 {
                entry.days_31_to_60 = entry.days_31_to_60.add(&outstanding)?;
            } else if days_past_due <= 90 {
                entry.days_61_to_90 = entry.days_61_to_90.add(&outstanding)?;
            } else {
                entry.days_over_90 = entry.days_over_90.add(&outstanding)?;
            }

            entry.total_outstanding = entry.total_outstanding.add(&outstanding)?;
        }

        let mut list: Vec<CustomerReceivableAgingRow> = customer_map.into_values().collect();
        list.sort_by(|a, b| a.customer_code.cmp(&b.customer_code));
        Ok(list)
    }
}
