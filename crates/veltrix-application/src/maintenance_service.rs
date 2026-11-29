use crate::{
    AccountService, BillLineInput, BillPaymentAllocationInput, CompanyService, CreateCompanyInput,
    CreateCustomerInput, CreateItemInput, CreateVendorInput, InvoiceLineInput, JournalLineInput,
    JournalService, PaymentAllocationInput, PurchasesService, RecordCustomerPaymentInput,
    RecordVendorPaymentInput, SalesService, SaveBillInput, SaveInvoiceInput, SaveJournalEntryInput,
    WorkspaceOverviewDto,
};
use chrono::{Datelike, NaiveDate, Utc};
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::sync::RwLock;
use veltrix_infrastructure::{
    default_backup_filename, AuditEventRow, AuditRepository, BackupFileInfo, BackupManager,
    CompanyRepository, DatabaseDiagnostics, TransactionSearchHit,
};
use veltrix_shared::VeltrixError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileDto {
    pub file_name: String,
    pub full_path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

impl From<&BackupFileInfo> for BackupFileDto {
    fn from(b: &BackupFileInfo) -> Self {
        Self {
            file_name: b.file_name.clone(),
            full_path: b.full_path.clone(),
            size_bytes: b.size_bytes,
            created_at: b.created_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseDiagnosticsDto {
    pub database_path: String,
    pub backups_dir: String,
    pub database_size_bytes: u64,
    pub applied_migrations_count: i64,
    pub integrity_status: String,
}

impl From<&DatabaseDiagnostics> for DatabaseDiagnosticsDto {
    fn from(d: &DatabaseDiagnostics) -> Self {
        Self {
            database_path: d.database_path.clone(),
            backups_dir: d.backups_dir.clone(),
            database_size_bytes: d.database_size_bytes,
            applied_migrations_count: d.applied_migrations_count,
            integrity_status: d.integrity_status.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventDto {
    pub id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub created_at: String,
}

impl From<&AuditEventRow> for AuditEventDto {
    fn from(a: &AuditEventRow) -> Self {
        Self {
            id: a.id.clone(),
            event_type: a.event_type.clone(),
            entity_type: a.entity_type.clone(),
            entity_id: a.entity_id.clone(),
            summary: a.summary.clone(),
            created_at: a.created_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionSearchHitDto {
    pub kind: String,
    pub id: String,
    pub reference_number: String,
    pub date: String,
    pub status: String,
    pub summary: String,
}

impl From<&TransactionSearchHit> for TransactionSearchHitDto {
    fn from(h: &TransactionSearchHit) -> Self {
        Self {
            kind: h.kind.clone(),
            id: h.id.clone(),
            reference_number: h.reference_number.clone(),
            date: h.date.clone(),
            status: h.status.clone(),
            summary: h.summary.clone(),
        }
    }
}

pub struct MaintenanceService;

impl MaintenanceService {
    pub async fn create_backup(
        pool: &SqlitePool,
        backups_dir: &Path,
        custom_path: Option<String>,
    ) -> Result<BackupFileDto, VeltrixError> {
        let target = match custom_path.filter(|s| !s.trim().is_empty()) {
            Some(p) => PathBuf::from(p.trim()),
            None => backups_dir.join(default_backup_filename()),
        };

        let info = BackupManager::create_backup(pool, &target).await?;
        Ok(BackupFileDto::from(&info))
    }

    pub fn list_backups(backups_dir: &Path) -> Result<Vec<BackupFileDto>, VeltrixError> {
        let list = BackupManager::list_backups(backups_dir)?;
        Ok(list.iter().map(BackupFileDto::from).collect())
    }

    pub async fn restore_backup(
        pool_lock: &RwLock<SqlitePool>,
        active_db_path: &Path,
        backup_path: &str,
    ) -> Result<(), VeltrixError> {
        let trimmed = backup_path.trim();
        if trimmed.is_empty() {
            return Err(VeltrixError::Validation(
                "Select or provide a backup file path to restore".to_string(),
            ));
        }
        BackupManager::restore_backup(pool_lock, active_db_path, Path::new(trimmed)).await
    }

    pub async fn get_diagnostics(
        pool: &SqlitePool,
        active_db_path: &Path,
        backups_dir: &Path,
    ) -> Result<DatabaseDiagnosticsDto, VeltrixError> {
        let diag = BackupManager::get_diagnostics(pool, active_db_path, backups_dir).await?;
        Ok(DatabaseDiagnosticsDto::from(&diag))
    }

    pub async fn list_audit_events(
        pool: &SqlitePool,
        limit: Option<i64>,
    ) -> Result<Vec<AuditEventDto>, VeltrixError> {
        let Some(company) = CompanyRepository::get_active(pool).await? else {
            return Ok(Vec::new());
        };
        let rows = AuditRepository::list_recent(pool, company.id, limit.unwrap_or(100)).await?;
        Ok(rows.iter().map(AuditEventDto::from).collect())
    }

    pub async fn search_transactions(
        pool: &SqlitePool,
        query: &str,
    ) -> Result<Vec<TransactionSearchHitDto>, VeltrixError> {
        let Some(company) = CompanyRepository::get_active(pool).await? else {
            return Ok(Vec::new());
        };
        let hits = AuditRepository::search_transactions(pool, company.id, query).await?;
        Ok(hits.iter().map(TransactionSearchHitDto::from).collect())
    }

    /// Seeds a clearly labeled fictional demo company using genuine domain/application ledger workflows.
    pub async fn seed_demo_company(
        pool: &SqlitePool,
    ) -> Result<WorkspaceOverviewDto, VeltrixError> {
        if CompanyRepository::get_active(pool).await?.is_some() {
            return Err(VeltrixError::Validation(
                "A company workspace already exists. Sample demo data can only be loaded into an empty database.".to_string(),
            ));
        }

        let year = Utc::now().year();
        let tx_date = NaiveDate::from_ymd_opt(year, 1, 15)
            .unwrap_or_else(|| Utc::now().date_naive())
            .format("%Y-%m-%d")
            .to_string();
        let due_date = NaiveDate::from_ymd_opt(year, 2, 14)
            .unwrap_or_else(|| Utc::now().date_naive())
            .format("%Y-%m-%d")
            .to_string();

        CompanyService::setup_company(
            pool,
            CreateCompanyInput {
                name: "VELTRIX Demo Studio [Demo Data]".to_string(),
                legal_name: Some("VELTRIX Sample Business LLC (Fictional Demo Data)".to_string()),
                base_currency: "USD".to_string(),
                fiscal_year_start_month: 1,
                fiscal_year: Some(year),
            },
        )
        .await?;

        let accounts = AccountService::list_accounts(pool).await?;
        let by_code: HashMap<String, String> =
            accounts.into_iter().map(|a| (a.code, a.id)).collect();
        let account_id = |code: &str| -> Result<String, VeltrixError> {
            by_code
                .get(code)
                .cloned()
                .ok_or_else(|| VeltrixError::NotFound(format!("Starter account {code} missing")))
        };

        let bank_id = account_id("1010")?;
        let equity_id = account_id("3000")?;
        let revenue_id = account_id("4000")?;
        let rent_id = account_id("6100")?;
        let software_id = account_id("6200")?;

        JournalService::save_entry(
            pool,
            SaveJournalEntryInput {
                entry_id: None,
                entry_date: tx_date.clone(),
                memo: "Owner opening capital contribution (Demo Data)".to_string(),
                post_immediately: true,
                lines: vec![
                    JournalLineInput {
                        account_id: bank_id.clone(),
                        debit: "25000.00".to_string(),
                        credit: "0".to_string(),
                        description: Some("Initial operating deposit".to_string()),
                    },
                    JournalLineInput {
                        account_id: equity_id,
                        debit: "0".to_string(),
                        credit: "25000.00".to_string(),
                        description: Some("Owner equity investment".to_string()),
                    },
                ],
            },
        )
        .await?;

        let cust_northwind = SalesService::create_customer(
            pool,
            CreateCustomerInput {
                code: "C-DEMO-01".to_string(),
                name: "Northwind Retail [Demo]".to_string(),
                email: Some("billing@northwind.example".to_string()),
                phone: Some("+1-555-0140".to_string()),
                address: Some("100 Market St, Sample City".to_string()),
            },
        )
        .await?;

        let cust_harbor = SalesService::create_customer(
            pool,
            CreateCustomerInput {
                code: "C-DEMO-02".to_string(),
                name: "Harbor Creative Co [Demo]".to_string(),
                email: Some("ap@harborcreative.example".to_string()),
                phone: None,
                address: None,
            },
        )
        .await?;

        let item = SalesService::create_item(
            pool,
            CreateItemInput {
                code: "SRV-DEMO-01".to_string(),
                name: "Monthly Accounting Advisory".to_string(),
                kind: "service".to_string(),
                unit_price: "1200.00".to_string(),
                income_account_id: revenue_id.clone(),
                description: Some("Sample recurring advisory service".to_string()),
            },
        )
        .await?;

        let posted_inv = SalesService::save_invoice(
            pool,
            SaveInvoiceInput {
                invoice_id: None,
                customer_id: cust_northwind.id.clone(),
                issue_date: tx_date.clone(),
                due_date: due_date.clone(),
                notes: Some("Sample posted retainer invoice (Demo Data)".to_string()),
                post_immediately: true,
                lines: vec![InvoiceLineInput {
                    item_id: Some(item.id.clone()),
                    description: item.name.clone(),
                    income_account_id: revenue_id.clone(),
                    quantity: "2".to_string(),
                    unit_price: "1200.00".to_string(),
                    tax_rate_percent: "10".to_string(),
                }],
            },
        )
        .await?;

        SalesService::record_payment(
            pool,
            RecordCustomerPaymentInput {
                customer_id: cust_northwind.id,
                payment_date: tx_date.clone(),
                deposit_account_id: bank_id.clone(),
                amount: "1500.00".to_string(),
                reference: Some("DEMO-ACH-001".to_string()),
                allocations: vec![PaymentAllocationInput {
                    invoice_id: posted_inv.id,
                    amount: "1500.00".to_string(),
                }],
            },
        )
        .await?;

        SalesService::save_invoice(
            pool,
            SaveInvoiceInput {
                invoice_id: None,
                customer_id: cust_harbor.id,
                issue_date: tx_date.clone(),
                due_date: due_date.clone(),
                notes: Some("Sample draft invoice awaiting review (Demo Data)".to_string()),
                post_immediately: false,
                lines: vec![InvoiceLineInput {
                    item_id: Some(item.id),
                    description: "Bookkeeping Setup Package".to_string(),
                    income_account_id: revenue_id,
                    quantity: "1".to_string(),
                    unit_price: "1200.00".to_string(),
                    tax_rate_percent: "0".to_string(),
                }],
            },
        )
        .await?;

        let vendor = PurchasesService::create_vendor(
            pool,
            CreateVendorInput {
                code: "V-DEMO-01".to_string(),
                name: "CloudHost Infrastructure [Demo]".to_string(),
                email: Some("invoices@cloudhost.example".to_string()),
                phone: Some("+1-555-0199".to_string()),
                address: None,
            },
        )
        .await?;

        let paid_bill = PurchasesService::save_bill(
            pool,
            SaveBillInput {
                bill_id: None,
                vendor_id: vendor.id.clone(),
                vendor_reference: Some("CH-2026-01".to_string()),
                bill_date: tx_date.clone(),
                due_date: due_date.clone(),
                notes: Some("Sample paid software hosting bill (Demo Data)".to_string()),
                post_immediately: true,
                lines: vec![BillLineInput {
                    description: "Cloud database & backups".to_string(),
                    expense_account_id: software_id,
                    quantity: "1".to_string(),
                    unit_price: "450.00".to_string(),
                    tax_rate_percent: "0".to_string(),
                }],
            },
        )
        .await?;

        PurchasesService::record_payment(
            pool,
            RecordVendorPaymentInput {
                vendor_id: vendor.id.clone(),
                payment_date: tx_date.clone(),
                payment_account_id: bank_id,
                amount: "450.00".to_string(),
                reference: Some("DEMO-WIRE-450".to_string()),
                allocations: vec![BillPaymentAllocationInput {
                    bill_id: paid_bill.id,
                    amount: "450.00".to_string(),
                }],
            },
        )
        .await?;

        PurchasesService::save_bill(
            pool,
            SaveBillInput {
                bill_id: None,
                vendor_id: vendor.id,
                vendor_reference: Some("CH-2026-02".to_string()),
                bill_date: tx_date,
                due_date,
                notes: Some("Sample open office utilities bill (Demo Data)".to_string()),
                post_immediately: true,
                lines: vec![BillLineInput {
                    description: "Office workspace utilities".to_string(),
                    expense_account_id: rent_id,
                    quantity: "1".to_string(),
                    unit_price: "1100.00".to_string(),
                    tax_rate_percent: "0".to_string(),
                }],
            },
        )
        .await?;

        CompanyService::get_workspace_overview(pool)
            .await?
            .ok_or_else(|| {
                VeltrixError::NotFound("Seeded demo workspace could not be loaded".into())
            })
    }
}
