use veltrix_application::{MaintenanceService, ReportsService};
use veltrix_infrastructure::initialize_database;

#[tokio::test]
async fn test_seed_demo_company_reconciles_and_rejects_duplicate() {
    let pool = initialize_database("sqlite::memory:")
        .await
        .expect("init memory db");

    let overview = MaintenanceService::seed_demo_company(&pool)
        .await
        .expect("seed demo company");

    assert_eq!(overview.company.name, "VELTRIX Demo Studio [Demo Data]");
    assert_eq!(overview.cash_and_bank_balance, "26050.00");
    assert_eq!(overview.accounts_receivable_total, "1140.00");
    assert_eq!(overview.accounts_payable_total, "1100.00");

    let tb = ReportsService::get_trial_balance(&pool, None)
        .await
        .expect("trial balance");
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debits, "28740.00");
    assert_eq!(tb.total_credits, "28740.00");

    let bs = ReportsService::get_balance_sheet(&pool, None)
        .await
        .expect("balance sheet");
    assert!(bs.is_balanced);
    assert_eq!(bs.total_assets, "27190.00");
    assert_eq!(bs.total_liabilities_and_equity, "27190.00");

    let dup = MaintenanceService::seed_demo_company(&pool).await;
    assert!(dup.is_err());
}
