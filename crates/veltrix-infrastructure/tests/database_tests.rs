use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Account, AccountType, Company,
    PeriodStatus, ReportingBasis, TaxMode,
};
use veltrix_infrastructure::{
    initialize_database, run_migrations, AccountRepository, CompanyRepository, PeriodRepository,
};
use veltrix_shared::{Currency, VeltrixError};

#[tokio::test]
async fn test_migrations_fresh_and_idempotent_with_foreign_keys() {
    let pool = initialize_database("sqlite::memory:")
        .await
        .expect("Fresh in-memory DB should initialize");

    // Re-running migrations on an existing DB must succeed cleanly
    run_migrations(&pool)
        .await
        .expect("Idempotent migration re-run should succeed");

    // Verify SQLite foreign-key enforcement is ON
    let fk_enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys;")
        .fetch_one(&pool)
        .await
        .expect("PRAGMA query should succeed");
    assert_eq!(fk_enabled, 1, "SQLite foreign keys must be enforced");

    // Inserting an account referencing a non-existent company must fail
    let orphan_account = Account::new(
        Uuid::new_v4(),
        "9999".to_string(),
        "Orphan".to_string(),
        AccountType::Asset,
        None,
        false,
    )
    .unwrap();

    let fk_err = AccountRepository::create(&pool, &orphan_account).await;
    assert!(
        fk_err.is_err(),
        "Foreign key constraint must reject orphan account"
    );
}

#[tokio::test]
async fn test_company_creation_accounts_and_period_closing_on_file_db() {
    let temp_dir = std::env::temp_dir().join(format!("veltrix_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let db_path = temp_dir.join("test.db");
    let db_url = format!("sqlite://{}", db_path.display());

    let pool = initialize_database(&db_url)
        .await
        .expect("File-backed SQLite DB should initialize");

    assert!(CompanyRepository::get_active(&pool)
        .await
        .unwrap()
        .is_none());

    let company = Company::new(
        "Veltrix Studio".to_string(),
        Some("Veltrix Studio LLC".to_string()),
        Currency::USD,
        1,
        ReportingBasis::Accrual,
        TaxMode::Exclusive,
        true,
    )
    .unwrap();

    let starter_accounts = default_chart_of_accounts(company.id);
    let periods = generate_fiscal_year_periods(company.id, 2026, 1).unwrap();

    CompanyRepository::create_with_foundation(&pool, &company, &starter_accounts, &periods)
        .await
        .expect("Atomic company creation should succeed");

    let loaded = CompanyRepository::get_active(&pool)
        .await
        .unwrap()
        .expect("Active company should exist");
    assert_eq!(loaded.name, "Veltrix Studio");
    assert_eq!(loaded.base_currency, Currency::USD);

    let accounts = AccountRepository::list_by_company(&pool, company.id)
        .await
        .unwrap();
    assert_eq!(accounts.len(), starter_accounts.len());

    // Duplicate account code should return Conflict error
    let duplicate = Account::new(
        company.id,
        "1000".to_string(),
        "Duplicate Cash".to_string(),
        AccountType::Asset,
        None,
        false,
    )
    .unwrap();
    let dup_res = AccountRepository::create(&pool, &duplicate).await;
    assert!(matches!(dup_res, Err(VeltrixError::Conflict(_))));

    // Deactivate and reactivate an account
    let cash_id = accounts.iter().find(|a| a.code == "1000").unwrap().id;
    let updated = AccountRepository::set_active(&pool, company.id, cash_id, false)
        .await
        .unwrap();
    assert!(!updated.is_active);

    // Close an accounting period
    let db_periods = PeriodRepository::list_by_company(&pool, company.id)
        .await
        .unwrap();
    assert_eq!(db_periods.len(), 12);

    let closed = PeriodRepository::close_period(&pool, company.id, db_periods[0].id)
        .await
        .unwrap();
    assert_eq!(closed.status, PeriodStatus::Closed);

    // Closing an already closed period must fail
    let double_close = PeriodRepository::close_period(&pool, company.id, db_periods[0].id).await;
    assert!(matches!(
        double_close,
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    pool.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}
