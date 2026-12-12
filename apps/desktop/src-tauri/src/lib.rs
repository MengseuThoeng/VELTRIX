use serde::Serialize;
use sqlx::SqlitePool;
use std::path::PathBuf;
use tauri::{Manager, State};
use tokio::sync::RwLock;
use veltrix_application::{
    AccountBalanceDto, AccountDto, AccountService, AccountingPeriodDto, AuditEventDto,
    BackupFileDto, BalanceSheetDto, CashBankActivityDto, CompanyService, CreateAccountInput,
    CreateCompanyInput, CreateCustomerInput, CreateItemInput, CreateRecurringTemplateInput,
    CreateVendorInput, CsvMatchResultDto, CustomerDto, CustomerPaymentDto,
    CustomerReceivableAgingDto, DashboardSummaryDto, DatabaseDiagnosticsDto, GeneralLedgerRowDto,
    GenerateRecurringResultDto, ItemDto, JournalEntryDto, JournalService, MaintenanceService,
    PeriodService, ProfitAndLossDto, PurchaseBillDto, PurchasesService, ReconciliationDto,
    ReconciliationService, ReconciliationWorkspaceDto, RecordCustomerPaymentInput,
    RecordVendorPaymentInput, RecurringService, RecurringTemplateDto, ReportsService,
    SalesInvoiceDto, SalesService, SaveBillInput, SaveInvoiceInput, SaveJournalEntryInput,
    StartReconciliationInput, TransactionSearchHitDto, TrialBalanceDto, VendorDto,
    VendorPayableAgingDto, VendorPaymentDto, WorkspaceOverviewDto,
};
use veltrix_infrastructure::initialize_database_at_path;
use veltrix_shared::VeltrixError;

pub struct AppState {
    pub pool: RwLock<SqlitePool>,
    pub db_path: PathBuf,
    pub backups_dir: PathBuf,
}

impl AppState {
    async fn pool(&self) -> SqlitePool {
        self.pool.read().await.clone()
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub app_name: String,
    pub version: String,
    pub domain_engine_ready: bool,
    pub double_entry_enforced: bool,
    pub database_ready: bool,
}

fn map_err(err: VeltrixError) -> String {
    err.to_string()
}

#[tauri::command]
fn get_system_status() -> SystemStatus {
    SystemStatus {
        app_name: "VELTRIX Desktop".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        domain_engine_ready: true,
        double_entry_enforced: true,
        database_ready: true,
    }
}

#[tauri::command]
async fn get_workspace_overview(
    state: State<'_, AppState>,
) -> Result<Option<WorkspaceOverviewDto>, String> {
    let pool = state.pool().await;
    CompanyService::get_workspace_overview(&pool)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn setup_company(
    state: State<'_, AppState>,
    input: CreateCompanyInput,
) -> Result<WorkspaceOverviewDto, String> {
    let pool = state.pool().await;
    CompanyService::setup_company(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountDto>, String> {
    let pool = state.pool().await;
    AccountService::list_accounts(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn create_account(
    state: State<'_, AppState>,
    input: CreateAccountInput,
) -> Result<AccountDto, String> {
    let pool = state.pool().await;
    AccountService::create_account(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn toggle_account_active(
    state: State<'_, AppState>,
    account_id: String,
    is_active: bool,
) -> Result<AccountDto, String> {
    let pool = state.pool().await;
    AccountService::toggle_account_active(&pool, &account_id, is_active)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_periods(state: State<'_, AppState>) -> Result<Vec<AccountingPeriodDto>, String> {
    let pool = state.pool().await;
    PeriodService::list_periods(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn close_period(
    state: State<'_, AppState>,
    period_id: String,
) -> Result<AccountingPeriodDto, String> {
    let pool = state.pool().await;
    PeriodService::close_period(&pool, &period_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_journal_entries(state: State<'_, AppState>) -> Result<Vec<JournalEntryDto>, String> {
    let pool = state.pool().await;
    JournalService::list_entries(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn save_journal_entry(
    state: State<'_, AppState>,
    input: SaveJournalEntryInput,
) -> Result<JournalEntryDto, String> {
    let pool = state.pool().await;
    JournalService::save_entry(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn post_journal_entry(
    state: State<'_, AppState>,
    entry_id: String,
) -> Result<JournalEntryDto, String> {
    let pool = state.pool().await;
    JournalService::post_draft(&pool, &entry_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_journal_draft(state: State<'_, AppState>, entry_id: String) -> Result<(), String> {
    let pool = state.pool().await;
    JournalService::delete_draft(&pool, &entry_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn reverse_journal_entry(
    state: State<'_, AppState>,
    entry_id: String,
    reversal_date: String,
) -> Result<JournalEntryDto, String> {
    let pool = state.pool().await;
    JournalService::reverse_entry(&pool, &entry_id, &reversal_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_account_balances(
    state: State<'_, AppState>,
    as_of_date: Option<String>,
) -> Result<Vec<AccountBalanceDto>, String> {
    let pool = state.pool().await;
    JournalService::get_account_balances(&pool, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_general_ledger(
    state: State<'_, AppState>,
    account_id: String,
    start_date: Option<String>,
    end_date: Option<String>,
) -> Result<Vec<GeneralLedgerRowDto>, String> {
    let pool = state.pool().await;
    JournalService::get_general_ledger(&pool, &account_id, start_date, end_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_customers(state: State<'_, AppState>) -> Result<Vec<CustomerDto>, String> {
    let pool = state.pool().await;
    SalesService::list_customers(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn create_customer(
    state: State<'_, AppState>,
    input: CreateCustomerInput,
) -> Result<CustomerDto, String> {
    let pool = state.pool().await;
    SalesService::create_customer(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_items(state: State<'_, AppState>) -> Result<Vec<ItemDto>, String> {
    let pool = state.pool().await;
    SalesService::list_items(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn create_item(
    state: State<'_, AppState>,
    input: CreateItemInput,
) -> Result<ItemDto, String> {
    let pool = state.pool().await;
    SalesService::create_item(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_sales_invoices(state: State<'_, AppState>) -> Result<Vec<SalesInvoiceDto>, String> {
    let pool = state.pool().await;
    SalesService::list_invoices(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn save_sales_invoice(
    state: State<'_, AppState>,
    input: SaveInvoiceInput,
) -> Result<SalesInvoiceDto, String> {
    let pool = state.pool().await;
    SalesService::save_invoice(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn post_sales_invoice(
    state: State<'_, AppState>,
    invoice_id: String,
) -> Result<SalesInvoiceDto, String> {
    let pool = state.pool().await;
    SalesService::post_invoice(&pool, &invoice_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_draft_invoice(
    state: State<'_, AppState>,
    invoice_id: String,
) -> Result<(), String> {
    let pool = state.pool().await;
    SalesService::delete_draft_invoice(&pool, &invoice_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_customer_payments(
    state: State<'_, AppState>,
) -> Result<Vec<CustomerPaymentDto>, String> {
    let pool = state.pool().await;
    SalesService::list_payments(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn record_customer_payment(
    state: State<'_, AppState>,
    input: RecordCustomerPaymentInput,
) -> Result<CustomerPaymentDto, String> {
    let pool = state.pool().await;
    SalesService::record_payment(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_receivables_aging(
    state: State<'_, AppState>,
    as_of_date: Option<String>,
) -> Result<Vec<CustomerReceivableAgingDto>, String> {
    let pool = state.pool().await;
    SalesService::get_receivables_aging(&pool, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_vendors(state: State<'_, AppState>) -> Result<Vec<VendorDto>, String> {
    let pool = state.pool().await;
    PurchasesService::list_vendors(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn create_vendor(
    state: State<'_, AppState>,
    input: CreateVendorInput,
) -> Result<VendorDto, String> {
    let pool = state.pool().await;
    PurchasesService::create_vendor(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_purchase_bills(state: State<'_, AppState>) -> Result<Vec<PurchaseBillDto>, String> {
    let pool = state.pool().await;
    PurchasesService::list_bills(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn save_purchase_bill(
    state: State<'_, AppState>,
    input: SaveBillInput,
) -> Result<PurchaseBillDto, String> {
    let pool = state.pool().await;
    PurchasesService::save_bill(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn post_purchase_bill(
    state: State<'_, AppState>,
    bill_id: String,
) -> Result<PurchaseBillDto, String> {
    let pool = state.pool().await;
    PurchasesService::post_bill(&pool, &bill_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_draft_bill(state: State<'_, AppState>, bill_id: String) -> Result<(), String> {
    let pool = state.pool().await;
    PurchasesService::delete_draft_bill(&pool, &bill_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_vendor_payments(state: State<'_, AppState>) -> Result<Vec<VendorPaymentDto>, String> {
    let pool = state.pool().await;
    PurchasesService::list_payments(&pool)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn record_vendor_payment(
    state: State<'_, AppState>,
    input: RecordVendorPaymentInput,
) -> Result<VendorPaymentDto, String> {
    let pool = state.pool().await;
    PurchasesService::record_payment(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_payables_aging(
    state: State<'_, AppState>,
    as_of_date: Option<String>,
) -> Result<Vec<VendorPayableAgingDto>, String> {
    let pool = state.pool().await;
    PurchasesService::get_payables_aging(&pool, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_recurring_templates(
    state: State<'_, AppState>,
) -> Result<Vec<RecurringTemplateDto>, String> {
    let pool = state.pool().await;
    RecurringService::list_templates(&pool)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn create_recurring_template(
    state: State<'_, AppState>,
    input: CreateRecurringTemplateInput,
) -> Result<RecurringTemplateDto, String> {
    let pool = state.pool().await;
    RecurringService::create_template(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn set_recurring_template_active(
    state: State<'_, AppState>,
    template_id: String,
    active: bool,
) -> Result<(), String> {
    let pool = state.pool().await;
    RecurringService::set_template_active(&pool, &template_id, active)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn delete_recurring_template(
    state: State<'_, AppState>,
    template_id: String,
) -> Result<(), String> {
    let pool = state.pool().await;
    RecurringService::delete_template(&pool, &template_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn generate_due_recurring(
    state: State<'_, AppState>,
    today: Option<String>,
) -> Result<GenerateRecurringResultDto, String> {
    let pool = state.pool().await;
    RecurringService::generate_due_on(&pool, today)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_reconciliations(
    state: State<'_, AppState>,
) -> Result<Vec<ReconciliationDto>, String> {
    let pool = state.pool().await;
    ReconciliationService::list(&pool).await.map_err(map_err)
}

#[tauri::command]
async fn start_reconciliation(
    state: State<'_, AppState>,
    input: StartReconciliationInput,
) -> Result<ReconciliationWorkspaceDto, String> {
    let pool = state.pool().await;
    ReconciliationService::start(&pool, input)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_reconciliation(
    state: State<'_, AppState>,
    reconciliation_id: String,
) -> Result<ReconciliationWorkspaceDto, String> {
    let pool = state.pool().await;
    ReconciliationService::workspace(&pool, &reconciliation_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn set_reconciliation_line_cleared(
    state: State<'_, AppState>,
    reconciliation_id: String,
    journal_line_id: String,
    cleared: bool,
) -> Result<ReconciliationWorkspaceDto, String> {
    let pool = state.pool().await;
    ReconciliationService::set_line_cleared(&pool, &reconciliation_id, &journal_line_id, cleared)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn import_reconciliation_csv(
    state: State<'_, AppState>,
    reconciliation_id: String,
    csv_text: String,
) -> Result<CsvMatchResultDto, String> {
    let pool = state.pool().await;
    ReconciliationService::import_csv(&pool, &reconciliation_id, &csv_text)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn complete_reconciliation(
    state: State<'_, AppState>,
    reconciliation_id: String,
) -> Result<ReconciliationWorkspaceDto, String> {
    let pool = state.pool().await;
    ReconciliationService::complete(&pool, &reconciliation_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn discard_reconciliation(
    state: State<'_, AppState>,
    reconciliation_id: String,
) -> Result<(), String> {
    let pool = state.pool().await;
    ReconciliationService::discard(&pool, &reconciliation_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_dashboard_summary(state: State<'_, AppState>) -> Result<DashboardSummaryDto, String> {
    let pool = state.pool().await;
    ReportsService::get_dashboard_summary(&pool)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_trial_balance(
    state: State<'_, AppState>,
    as_of_date: Option<String>,
) -> Result<TrialBalanceDto, String> {
    let pool = state.pool().await;
    ReportsService::get_trial_balance(&pool, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_profit_and_loss(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<ProfitAndLossDto, String> {
    let pool = state.pool().await;
    ReportsService::get_profit_and_loss(&pool, start_date, end_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_balance_sheet(
    state: State<'_, AppState>,
    as_of_date: Option<String>,
) -> Result<BalanceSheetDto, String> {
    let pool = state.pool().await;
    ReportsService::get_balance_sheet(&pool, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_cash_bank_activity(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<CashBankActivityDto, String> {
    let pool = state.pool().await;
    ReportsService::get_cash_bank_activity(&pool, start_date, end_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn export_report_csv(
    state: State<'_, AppState>,
    report_type: String,
    start_date: Option<String>,
    end_date: Option<String>,
    as_of_date: Option<String>,
) -> Result<String, String> {
    let pool = state.pool().await;
    ReportsService::export_report_csv(&pool, &report_type, start_date, end_date, as_of_date)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn create_backup(
    state: State<'_, AppState>,
    custom_path: Option<String>,
) -> Result<BackupFileDto, String> {
    let pool = state.pool().await;
    MaintenanceService::create_backup(&pool, &state.backups_dir, custom_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupFileDto>, String> {
    MaintenanceService::list_backups(&state.backups_dir).map_err(map_err)
}

#[tauri::command]
async fn restore_backup(state: State<'_, AppState>, backup_path: String) -> Result<(), String> {
    MaintenanceService::restore_backup(&state.pool, &state.db_path, &backup_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn get_diagnostics_info(
    state: State<'_, AppState>,
) -> Result<DatabaseDiagnosticsDto, String> {
    let pool = state.pool().await;
    MaintenanceService::get_diagnostics(&pool, &state.db_path, &state.backups_dir)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn list_audit_events(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<AuditEventDto>, String> {
    let pool = state.pool().await;
    MaintenanceService::list_audit_events(&pool, limit)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn search_transactions(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<TransactionSearchHitDto>, String> {
    let pool = state.pool().await;
    MaintenanceService::search_transactions(&pool, &query)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn seed_demo_company(state: State<'_, AppState>) -> Result<WorkspaceOverviewDto, String> {
    let pool = state.pool().await;
    MaintenanceService::seed_demo_company(&pool)
        .await
        .map_err(map_err)
}

fn report_startup_error(log_dir: Option<&PathBuf>, message: &str) {
    let target_dir = log_dir.cloned().unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&target_dir);
    let log_path = target_dir.join("veltrix-startup-error.log");
    let _ = std::fs::write(&log_path, message);

    #[cfg(target_os = "windows")]
    {
        let full_msg = format!("{message}\n\nLog saved to: {}", log_path.display());
        let title: Vec<u16> = "VELTRIX Desktop Startup Error\0".encode_utf16().collect();
        let body: Vec<u16> = full_msg.encode_utf16().chain(std::iter::once(0)).collect();
        extern "system" {
            fn MessageBoxW(
                hwnd: *mut core::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                utype: u32,
            ) -> i32;
        }
        // SAFETY: title and body are null-terminated UTF-16 buffers valid for the call duration.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), 0x10);
        }
    }
}

fn init_app_state(app: &tauri::App) -> Result<AppState, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve application data directory: {e}"))?;

    if let Err(e) = std::fs::create_dir_all(&app_data_dir) {
        let msg = format!(
            "Failed to create application data directory '{}': {e}",
            app_data_dir.display()
        );
        report_startup_error(None, &msg);
        return Err(msg);
    }

    let backups_dir = app_data_dir.join("backups");
    if let Err(e) = std::fs::create_dir_all(&backups_dir) {
        let msg = format!(
            "Failed to create backups directory '{}': {e}",
            backups_dir.display()
        );
        report_startup_error(Some(&app_data_dir), &msg);
        return Err(msg);
    }

    let db_path = app_data_dir.join("veltrix.db");
    let pool = match tauri::async_runtime::block_on(initialize_database_at_path(&db_path)) {
        Ok(pool) => pool,
        Err(e) => {
            let msg = format!(
                "Failed to initialize local SQLite database at '{}': {e}",
                db_path.display()
            );
            report_startup_error(Some(&app_data_dir), &msg);
            return Err(msg);
        }
    };

    Ok(AppState {
        pool: RwLock::new(pool),
        db_path,
        backups_dir,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = init_app_state(app).map_err(std::io::Error::other)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_system_status,
            get_workspace_overview,
            setup_company,
            list_accounts,
            create_account,
            toggle_account_active,
            list_periods,
            close_period,
            list_journal_entries,
            save_journal_entry,
            post_journal_entry,
            delete_journal_draft,
            reverse_journal_entry,
            get_account_balances,
            get_general_ledger,
            list_customers,
            create_customer,
            list_items,
            create_item,
            list_sales_invoices,
            save_sales_invoice,
            post_sales_invoice,
            delete_draft_invoice,
            list_customer_payments,
            record_customer_payment,
            get_receivables_aging,
            list_vendors,
            create_vendor,
            list_purchase_bills,
            save_purchase_bill,
            post_purchase_bill,
            delete_draft_bill,
            list_vendor_payments,
            record_vendor_payment,
            get_payables_aging,
            get_dashboard_summary,
            get_trial_balance,
            get_profit_and_loss,
            get_balance_sheet,
            get_cash_bank_activity,
            export_report_csv,
            list_reconciliations,
            start_reconciliation,
            get_reconciliation,
            set_reconciliation_line_cleared,
            import_reconciliation_csv,
            complete_reconciliation,
            discard_reconciliation,
            list_recurring_templates,
            create_recurring_template,
            set_recurring_template_active,
            delete_recurring_template,
            generate_due_recurring,
            create_backup,
            list_backups,
            restore_backup,
            get_diagnostics_info,
            list_audit_events,
            search_transactions,
            seed_demo_company,
        ])
        .run(tauri::generate_context!())
        .expect("error while running veltrix desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_status_command() {
        let status = get_system_status();
        assert_eq!(status.app_name, "VELTRIX Desktop");
        assert!(status.domain_engine_ready);
        assert!(status.double_entry_enforced);
        assert!(status.database_ready);
    }
}
