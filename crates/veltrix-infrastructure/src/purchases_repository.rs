use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;
use veltrix_domain::{
    AccountType, BillLineDraftSpec, BillStatus, PurchaseBill, PurchaseBillLine, Vendor,
    VendorPayment, VendorPaymentAllocation,
};
use veltrix_shared::{Currency, Money, VeltrixError};

use crate::journal_repository::JournalRepository;
use crate::repositories::{AccountRepository, PeriodRepository};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VendorPayableAgingRow {
    pub vendor_id: Uuid,
    pub vendor_code: String,
    pub vendor_name: String,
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
                "Referenced company, vendor, or account does not exist".to_string(),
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

pub struct VendorRepository;

impl VendorRepository {
    pub async fn list_by_company(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<Vendor>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, code, name, email, phone, address, is_active, created_at, updated_at
            FROM vendors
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

            list.push(Vendor {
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

    pub async fn create(pool: &SqlitePool, vendor: &Vendor) -> Result<(), VeltrixError> {
        sqlx::query(
            r#"
            INSERT INTO vendors (
                id, company_id, code, name, email, phone, address, is_active, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
        )
        .bind(vendor.id.to_string())
        .bind(vendor.company_id.to_string())
        .bind(&vendor.code)
        .bind(&vendor.name)
        .bind(&vendor.email)
        .bind(&vendor.phone)
        .bind(&vendor.address)
        .bind(if vendor.is_active { 1_i64 } else { 0_i64 })
        .bind(vendor.created_at.to_rfc3339())
        .bind(vendor.updated_at.to_rfc3339())
        .execute(pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }
}

pub struct PurchasesRepository;

impl PurchasesRepository {
    async fn load_bills_internal(
        pool: &SqlitePool,
        company_id: Uuid,
        bill_id: Option<Uuid>,
    ) -> Result<Vec<PurchaseBill>, VeltrixError> {
        let rows = if let Some(id) = bill_id {
            sqlx::query(
                r#"
                SELECT id, company_id, bill_number, vendor_reference, vendor_id, bill_date, due_date,
                       status, currency, subtotal_minor, tax_total_minor, total_minor,
                       amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
                FROM purchase_bills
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
                SELECT id, company_id, bill_number, vendor_reference, vendor_id, bill_date, due_date,
                       status, currency, subtotal_minor, tax_total_minor, total_minor,
                       amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
                FROM purchase_bills
                WHERE company_id = ?1
                ORDER BY bill_date DESC, created_at DESC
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

        let line_rows = if let Some(id) = bill_id {
            sqlx::query(
                r#"
                SELECT l.id, l.bill_id, l.line_number, l.description, l.expense_account_id,
                       l.quantity, l.unit_price_minor, l.tax_rate_percent,
                       l.line_subtotal_minor, l.line_tax_minor, l.line_total_minor, b.currency
                FROM purchase_bill_lines l
                INNER JOIN purchase_bills b ON b.id = l.bill_id
                WHERE b.company_id = ?1 AND b.id = ?2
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
                SELECT l.id, l.bill_id, l.line_number, l.description, l.expense_account_id,
                       l.quantity, l.unit_price_minor, l.tax_rate_percent,
                       l.line_subtotal_minor, l.line_tax_minor, l.line_total_minor, b.currency
                FROM purchase_bill_lines l
                INNER JOIN purchase_bills b ON b.id = l.bill_id
                WHERE b.company_id = ?1
                ORDER BY l.bill_id ASC, l.line_number ASC
                "#,
            )
            .bind(company_id.to_string())
            .fetch_all(pool)
            .await
            .map_err(map_sqlx_error)?
        };

        let mut lines_by_bill: HashMap<Uuid, Vec<PurchaseBillLine>> = HashMap::new();
        for lrow in line_rows {
            let id_s: String = lrow.try_get("id").map_err(map_sqlx_error)?;
            let bill_s: String = lrow.try_get("bill_id").map_err(map_sqlx_error)?;
            let line_num: i64 = lrow.try_get("line_number").map_err(map_sqlx_error)?;
            let acct_s: String = lrow.try_get("expense_account_id").map_err(map_sqlx_error)?;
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
            let b_id = parse_uuid(&bill_s)?;

            lines_by_bill
                .entry(b_id)
                .or_default()
                .push(PurchaseBillLine {
                    id: parse_uuid(&id_s)?,
                    bill_id: b_id,
                    line_number: line_num as u32,
                    description: lrow.try_get("description").map_err(map_sqlx_error)?,
                    expense_account_id: parse_uuid(&acct_s)?,
                    quantity: parse_decimal(&qty_s)?,
                    unit_price: Money::from_minor_units(price_m, currency),
                    tax_rate_percent: parse_decimal(&tax_s)?,
                    line_subtotal: Money::from_minor_units(sub_m, currency),
                    line_tax: Money::from_minor_units(tax_m, currency),
                    line_total: Money::from_minor_units(tot_m, currency),
                });
        }

        let mut bills = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let vend_s: String = row.try_get("vendor_id").map_err(map_sqlx_error)?;
            let bill_d: String = row.try_get("bill_date").map_err(map_sqlx_error)?;
            let due_d: String = row.try_get("due_date").map_err(map_sqlx_error)?;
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

            bills.push(PurchaseBill {
                id,
                company_id: parse_uuid(&comp_s)?,
                bill_number: row.try_get("bill_number").map_err(map_sqlx_error)?,
                vendor_reference: row.try_get("vendor_reference").map_err(map_sqlx_error)?,
                vendor_id: parse_uuid(&vend_s)?,
                bill_date: parse_date(&bill_d)?,
                due_date: parse_date(&due_d)?,
                status: BillStatus::from_str(&status_s)?,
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
                lines: lines_by_bill.remove(&id).unwrap_or_default(),
            });
        }

        Ok(bills)
    }

    pub async fn list_bills(
        pool: &SqlitePool,
        company_id: Uuid,
    ) -> Result<Vec<PurchaseBill>, VeltrixError> {
        Self::load_bills_internal(pool, company_id, None).await
    }

    pub async fn get_bill(
        pool: &SqlitePool,
        company_id: Uuid,
        bill_id: Uuid,
    ) -> Result<PurchaseBill, VeltrixError> {
        Self::load_bills_internal(pool, company_id, Some(bill_id))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| VeltrixError::NotFound(format!("Bill {bill_id} not found")))
    }

    pub async fn create_draft_bill(
        pool: &SqlitePool,
        mut bill: PurchaseBill,
        yearly_prefix: bool,
    ) -> Result<PurchaseBill, VeltrixError> {
        let vendors = VendorRepository::list_by_company(pool, bill.company_id).await?;
        if !vendors
            .iter()
            .any(|v| v.id == bill.vendor_id && v.is_active)
        {
            return Err(VeltrixError::Validation(
                "Selected vendor does not exist or is inactive".to_string(),
            ));
        }

        let accounts = AccountRepository::list_by_company(pool, bill.company_id).await?;
        for line in &bill.lines {
            let valid = accounts.iter().any(|a| {
                a.id == line.expense_account_id
                    && a.is_active
                    && matches!(a.account_type, AccountType::Expense | AccountType::Asset)
            });
            if !valid {
                return Err(VeltrixError::Validation(format!(
                    "Line {}: expense account must be an active Expense or Asset account",
                    line.line_number
                )));
            }
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        bill.bill_number = JournalRepository::next_document_number(
            &mut tx,
            bill.company_id,
            "purchase_bill",
            "BILL",
            bill.bill_date.year(),
            yearly_prefix,
        )
        .await?;

        sqlx::query(
            r#"
            INSERT INTO purchase_bills (
                id, company_id, bill_number, vendor_reference, vendor_id, bill_date, due_date,
                status, currency, subtotal_minor, tax_total_minor, total_minor,
                amount_paid_minor, notes, journal_entry_id, posted_at, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'draft', ?8, ?9, ?10, ?11, 0, ?12, NULL, NULL, ?13, ?14)
            "#,
        )
        .bind(bill.id.to_string())
        .bind(bill.company_id.to_string())
        .bind(&bill.bill_number)
        .bind(&bill.vendor_reference)
        .bind(bill.vendor_id.to_string())
        .bind(bill.bill_date.to_string())
        .bind(bill.due_date.to_string())
        .bind(bill.currency.code())
        .bind(bill.subtotal.to_minor_units()?)
        .bind(bill.tax_total.to_minor_units()?)
        .bind(bill.total.to_minor_units()?)
        .bind(&bill.notes)
        .bind(bill.created_at.to_rfc3339())
        .bind(bill.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        for line in &bill.lines {
            sqlx::query(
                r#"
                INSERT INTO purchase_bill_lines (
                    id, bill_id, line_number, description, expense_account_id,
                    quantity, unit_price_minor, tax_rate_percent, line_subtotal_minor,
                    line_tax_minor, line_total_minor
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                "#,
            )
            .bind(line.id.to_string())
            .bind(bill.id.to_string())
            .bind(i64::from(line.line_number))
            .bind(&line.description)
            .bind(line.expense_account_id.to_string())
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
        Ok(bill)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_draft_bill(
        pool: &SqlitePool,
        company_id: Uuid,
        bill_id: Uuid,
        vendor_id: Uuid,
        vendor_reference: Option<String>,
        bill_date: NaiveDate,
        due_date: NaiveDate,
        notes: Option<String>,
        line_specs: Vec<BillLineDraftSpec>,
    ) -> Result<PurchaseBill, VeltrixError> {
        let existing = Self::get_bill(pool, company_id, bill_id).await?;
        if existing.status != BillStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Only draft bills can be edited".to_string(),
            ));
        }

        let vendors = VendorRepository::list_by_company(pool, company_id).await?;
        if !vendors.iter().any(|v| v.id == vendor_id && v.is_active) {
            return Err(VeltrixError::Validation(
                "Selected vendor does not exist or is inactive".to_string(),
            ));
        }

        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let rebuilt = PurchaseBill::new_draft(
            company_id,
            existing.bill_number.clone(),
            vendor_reference,
            vendor_id,
            bill_date,
            due_date,
            existing.currency,
            notes,
            line_specs,
        )?;

        for line in &rebuilt.lines {
            let valid = accounts.iter().any(|a| {
                a.id == line.expense_account_id
                    && a.is_active
                    && matches!(a.account_type, AccountType::Expense | AccountType::Asset)
            });
            if !valid {
                return Err(VeltrixError::Validation(format!(
                    "Line {}: expense account must be an active Expense or Asset account",
                    line.line_number
                )));
            }
        }

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let now_str = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            UPDATE purchase_bills
            SET vendor_id = ?1, vendor_reference = ?2, bill_date = ?3, due_date = ?4,
                subtotal_minor = ?5, tax_total_minor = ?6, total_minor = ?7,
                notes = ?8, updated_at = ?9
            WHERE id = ?10 AND company_id = ?11 AND status = 'draft'
            "#,
        )
        .bind(vendor_id.to_string())
        .bind(&rebuilt.vendor_reference)
        .bind(bill_date.to_string())
        .bind(due_date.to_string())
        .bind(rebuilt.subtotal.to_minor_units()?)
        .bind(rebuilt.tax_total.to_minor_units()?)
        .bind(rebuilt.total.to_minor_units()?)
        .bind(&rebuilt.notes)
        .bind(&now_str)
        .bind(bill_id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        sqlx::query("DELETE FROM purchase_bill_lines WHERE bill_id = ?1")
            .bind(bill_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

        for line in &rebuilt.lines {
            sqlx::query(
                r#"
                INSERT INTO purchase_bill_lines (
                    id, bill_id, line_number, description, expense_account_id,
                    quantity, unit_price_minor, tax_rate_percent, line_subtotal_minor,
                    line_tax_minor, line_total_minor
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                "#,
            )
            .bind(line.id.to_string())
            .bind(bill_id.to_string())
            .bind(i64::from(line.line_number))
            .bind(&line.description)
            .bind(line.expense_account_id.to_string())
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
        Self::get_bill(pool, company_id, bill_id).await
    }

    pub async fn delete_draft_bill(
        pool: &SqlitePool,
        company_id: Uuid,
        bill_id: Uuid,
    ) -> Result<(), VeltrixError> {
        let existing = Self::get_bill(pool, company_id, bill_id).await?;
        if existing.status != BillStatus::Draft {
            return Err(VeltrixError::InvalidStateTransition(
                "Only draft bills can be deleted".to_string(),
            ));
        }

        sqlx::query(
            "DELETE FROM purchase_bills WHERE id = ?1 AND company_id = ?2 AND status = 'draft'",
        )
        .bind(bill_id.to_string())
        .bind(company_id.to_string())
        .execute(pool)
        .await
        .map_err(map_sqlx_error)?;
        Ok(())
    }

    pub async fn post_bill(
        pool: &SqlitePool,
        company_id: Uuid,
        bill_id: Uuid,
        yearly_prefix: bool,
    ) -> Result<PurchaseBill, VeltrixError> {
        let mut bill = Self::get_bill(pool, company_id, bill_id).await?;
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        let ap_acct = accounts
            .iter()
            .find(|a| a.code == "2000" && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Active Accounts Payable account (2000) is required to post bills".to_string(),
                )
            })?;

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let je_number = JournalRepository::next_document_number(
            &mut tx,
            company_id,
            "journal_entry",
            "JE",
            bill.bill_date.year(),
            yearly_prefix,
        )
        .await?;

        let journal = bill.build_posting_journal(je_number, ap_acct.id, &accounts, &periods)?;
        JournalRepository::insert_entry_tx(&mut tx, &journal).await?;

        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let res = sqlx::query(
            r#"
            UPDATE purchase_bills
            SET status = 'posted', journal_entry_id = ?1, posted_at = ?2, updated_at = ?2
            WHERE id = ?3 AND company_id = ?4 AND status = 'draft'
            "#,
        )
        .bind(journal.id.to_string())
        .bind(&now_str)
        .bind(bill.id.to_string())
        .bind(company_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        if res.rows_affected() == 0 {
            return Err(VeltrixError::InvalidStateTransition(
                "Bill is not in draft status".to_string(),
            ));
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, 'purchase_bill.posted', 'purchase_bill', ?3, ?4, ?5)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(bill.id.to_string())
        .bind(format!(
            "Posted bill {} ({} {}) via {}",
            bill.bill_number, bill.total.amount, bill.currency, journal.entry_number
        ))
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_error)?;

        tx.commit().await.map_err(map_sqlx_error)?;

        bill.status = BillStatus::Posted;
        bill.journal_entry_id = Some(journal.id);
        bill.posted_at = Some(now);
        Ok(bill)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record_vendor_payment(
        pool: &SqlitePool,
        company_id: Uuid,
        vendor_id: Uuid,
        payment_date: NaiveDate,
        payment_account_id: Uuid,
        currency: Currency,
        amount: Decimal,
        reference: Option<String>,
        allocations: Vec<(Uuid, Decimal)>,
        yearly_prefix: bool,
    ) -> Result<VendorPayment, VeltrixError> {
        let accounts = AccountRepository::list_by_company(pool, company_id).await?;
        let periods = PeriodRepository::list_by_company(pool, company_id).await?;

        let pay_acct = accounts
            .iter()
            .find(|a| a.id == payment_account_id && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Payment account does not exist or is inactive".to_string(),
                )
            })?;
        if pay_acct.account_type != AccountType::Asset {
            return Err(VeltrixError::Validation(
                "Payment account must be an Asset (Cash/Bank) account".to_string(),
            ));
        }

        let ap_acct = accounts
            .iter()
            .find(|a| a.code == "2000" && a.is_active)
            .ok_or_else(|| {
                VeltrixError::Validation(
                    "Active Accounts Payable account (2000) is required".to_string(),
                )
            })?;

        let mut tx = pool.begin().await.map_err(map_sqlx_error)?;
        let pay_number = JournalRepository::next_document_number(
            &mut tx,
            company_id,
            "vendor_payment",
            "VPAY",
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

        let (payment, journal) = VendorPayment::create_with_journal(
            company_id,
            pay_number,
            je_number,
            vendor_id,
            payment_date,
            payment_account_id,
            ap_acct.id,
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
            INSERT INTO vendor_payments (
                id, company_id, payment_number, vendor_id, payment_date,
                payment_account_id, currency, amount_minor, reference, journal_entry_id, created_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            "#,
        )
        .bind(payment.id.to_string())
        .bind(company_id.to_string())
        .bind(&payment.payment_number)
        .bind(payment.vendor_id.to_string())
        .bind(payment.payment_date.to_string())
        .bind(payment.payment_account_id.to_string())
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
            let mut bill = Self::get_bill(pool, company_id, alloc.bill_id).await?;
            if bill.vendor_id != vendor_id {
                return Err(VeltrixError::Validation(format!(
                    "Bill {} belongs to a different vendor",
                    bill.bill_number
                )));
            }

            bill.apply_payment(alloc.amount)?;

            sqlx::query(
                r#"
                INSERT INTO vendor_payment_allocations (id, payment_id, bill_id, amount_minor)
                VALUES (?1, ?2, ?3, ?4)
                "#,
            )
            .bind(alloc.id.to_string())
            .bind(payment.id.to_string())
            .bind(alloc.bill_id.to_string())
            .bind(alloc.amount.to_minor_units()?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;

            sqlx::query(
                r#"
                UPDATE purchase_bills
                SET amount_paid_minor = ?1, status = ?2, updated_at = ?3
                WHERE id = ?4 AND company_id = ?5
                "#,
            )
            .bind(bill.amount_paid.to_minor_units()?)
            .bind(bill.status.as_str())
            .bind(&now_str)
            .bind(bill.id.to_string())
            .bind(company_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        }

        sqlx::query(
            r#"
            INSERT INTO audit_events (id, company_id, event_type, entity_type, entity_id, summary, created_at)
            VALUES (?1, ?2, 'vendor_payment.recorded', 'vendor_payment', ?3, ?4, ?5)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(company_id.to_string())
        .bind(payment.id.to_string())
        .bind(format!(
            "Recorded vendor payment {} ({} {}) via {}",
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
    ) -> Result<Vec<VendorPayment>, VeltrixError> {
        let rows = sqlx::query(
            r#"
            SELECT id, company_id, payment_number, vendor_id, payment_date,
                   payment_account_id, currency, amount_minor, reference, journal_entry_id, created_at
            FROM vendor_payments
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
            SELECT a.id, a.payment_id, a.bill_id, a.amount_minor, p.currency
            FROM vendor_payment_allocations a
            INNER JOIN vendor_payments p ON p.id = a.payment_id
            WHERE p.company_id = ?1
            "#,
        )
        .bind(company_id.to_string())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut allocs_by_pay: HashMap<Uuid, Vec<VendorPaymentAllocation>> = HashMap::new();
        for arow in alloc_rows {
            let id_s: String = arow.try_get("id").map_err(map_sqlx_error)?;
            let pay_s: String = arow.try_get("payment_id").map_err(map_sqlx_error)?;
            let bill_s: String = arow.try_get("bill_id").map_err(map_sqlx_error)?;
            let amt_m: i64 = arow.try_get("amount_minor").map_err(map_sqlx_error)?;
            let curr_s: String = arow.try_get("currency").map_err(map_sqlx_error)?;

            let pay_id = parse_uuid(&pay_s)?;
            let currency = Currency::from_code(&curr_s)?;
            allocs_by_pay
                .entry(pay_id)
                .or_default()
                .push(VendorPaymentAllocation {
                    id: parse_uuid(&id_s)?,
                    payment_id: pay_id,
                    bill_id: parse_uuid(&bill_s)?,
                    amount: Money::from_minor_units(amt_m, currency),
                });
        }

        let mut payments = Vec::with_capacity(rows.len());
        for row in rows {
            let id_s: String = row.try_get("id").map_err(map_sqlx_error)?;
            let comp_s: String = row.try_get("company_id").map_err(map_sqlx_error)?;
            let vend_s: String = row.try_get("vendor_id").map_err(map_sqlx_error)?;
            let date_s: String = row.try_get("payment_date").map_err(map_sqlx_error)?;
            let acct_s: String = row.try_get("payment_account_id").map_err(map_sqlx_error)?;
            let curr_s: String = row.try_get("currency").map_err(map_sqlx_error)?;
            let amt_m: i64 = row.try_get("amount_minor").map_err(map_sqlx_error)?;
            let je_opt: Option<String> = row.try_get("journal_entry_id").map_err(map_sqlx_error)?;
            let created_s: String = row.try_get("created_at").map_err(map_sqlx_error)?;

            let id = parse_uuid(&id_s)?;
            let currency = Currency::from_code(&curr_s)?;
            payments.push(VendorPayment {
                id,
                company_id: parse_uuid(&comp_s)?,
                payment_number: row.try_get("payment_number").map_err(map_sqlx_error)?,
                vendor_id: parse_uuid(&vend_s)?,
                payment_date: parse_date(&date_s)?,
                payment_account_id: parse_uuid(&acct_s)?,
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

    pub async fn get_payables_aging(
        pool: &SqlitePool,
        company_id: Uuid,
        base_currency: Currency,
        as_of_date: NaiveDate,
    ) -> Result<Vec<VendorPayableAgingRow>, VeltrixError> {
        let vendors = VendorRepository::list_by_company(pool, company_id).await?;
        let bills = Self::list_bills(pool, company_id).await?;

        let mut vendor_map: HashMap<Uuid, VendorPayableAgingRow> = HashMap::new();

        for bill in bills {
            if !matches!(bill.status, BillStatus::Posted | BillStatus::PartiallyPaid) {
                continue;
            }
            if bill.bill_date > as_of_date {
                continue;
            }

            let outstanding = bill.outstanding_amount()?;
            if outstanding.is_zero() {
                continue;
            }

            let entry = vendor_map.entry(bill.vendor_id).or_insert_with(|| {
                let vend = vendors.iter().find(|v| v.id == bill.vendor_id);
                VendorPayableAgingRow {
                    vendor_id: bill.vendor_id,
                    vendor_code: vend.map(|v| v.code.clone()).unwrap_or_default(),
                    vendor_name: vend
                        .map(|v| v.name.clone())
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

            let days_past_due = (as_of_date - bill.due_date).num_days();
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

        let mut list: Vec<VendorPayableAgingRow> = vendor_map.into_values().collect();
        list.sort_by(|a, b| a.vendor_code.cmp(&b.vendor_code));
        Ok(list)
    }
}
