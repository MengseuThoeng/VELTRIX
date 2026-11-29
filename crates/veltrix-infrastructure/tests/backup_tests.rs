use chrono::NaiveDate;
use rust_decimal::Decimal;
use tokio::sync::RwLock;
use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Company, JournalEntry, ReportingBasis,
    TaxMode,
};
use veltrix_infrastructure::{
    initialize_database, AuditRepository, BackupManager, CompanyRepository, JournalRepository,
};
use veltrix_shared::Currency;

#[tokio::test]
async fn test_backup_restore_and_failed_restore_preserves_original_data() {
    let temp_dir = std::env::temp_dir().join(format!("veltrix_backup_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let db_path = temp_dir.join("veltrix.db");
    let backups_dir = temp_dir.join("backups");
    let db_url = format!("sqlite://{}", db_path.display());

    let pool = initialize_database(&db_url).await.unwrap();
    let company = Company::new(
        "Backup Co".into(),
        None,
        Currency::USD,
        1,
        ReportingBasis::Accrual,
        TaxMode::Exclusive,
        true,
    )
    .unwrap();
    let accounts = default_chart_of_accounts(company.id);
    let periods = generate_fiscal_year_periods(company.id, 2026, 1).unwrap();
    CompanyRepository::create_with_foundation(&pool, &company, &accounts, &periods)
        .await
        .unwrap();

    // Post initial entry JE-2026-0001
    let je1 = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 1, 10).unwrap(),
        Currency::USD,
        "Initial capital".into(),
        vec![
            (accounts[0].id, Decimal::new(100000, 2), Decimal::ZERO, None),
            (accounts[5].id, Decimal::ZERO, Decimal::new(100000, 2), None),
        ],
    )
    .unwrap();
    JournalRepository::create_entry(&pool, je1, true, true)
        .await
        .unwrap();

    // 1. Create verified backup snapshot
    let backup_file = backups_dir.join("snap1.db");
    let info = BackupManager::create_backup(&pool, &backup_file)
        .await
        .expect("Backup creation should succeed");
    assert!(info.size_bytes > 4096);
    assert_eq!(BackupManager::list_backups(&backups_dir).unwrap().len(), 1);

    // 2. Post a second entry AFTER backup
    let je2 = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        Currency::USD,
        "Post-backup entry".into(),
        vec![
            (accounts[0].id, Decimal::new(50000, 2), Decimal::ZERO, None),
            (accounts[7].id, Decimal::ZERO, Decimal::new(50000, 2), None),
        ],
    )
    .unwrap();
    JournalRepository::create_entry(&pool, je2, true, true)
        .await
        .unwrap();

    // Check unified transaction search & audit log before restore
    let search_hits = AuditRepository::search_transactions(&pool, company.id, "Post-backup")
        .await
        .unwrap();
    assert_eq!(search_hits.len(), 1);
    assert_eq!(search_hits[0].reference_number, "JE-2026-0002");

    let audits = AuditRepository::list_recent(&pool, company.id, 10)
        .await
        .unwrap();
    assert!(audits.len() >= 3);

    let pool_lock = RwLock::new(pool);

    // 3. Attempt restore from a CORRUPTED file -> must fail and NOT destroy active data
    let bad_file = temp_dir.join("corrupted.db");
    std::fs::write(&bad_file, b"not a valid sqlite database file at all...").unwrap();
    let bad_res = BackupManager::restore_backup(&pool_lock, &db_path, &bad_file).await;
    assert!(bad_res.is_err(), "Corrupt backup must be rejected");

    // Verify original active data (2 entries) is completely intact!
    {
        let active = pool_lock.read().await;
        let entries = JournalRepository::list_by_company(&active, company.id)
            .await
            .unwrap();
        assert_eq!(
            entries.len(),
            2,
            "Failed restore must not destroy live database"
        );
    }

    // 4. Restore valid snapshot -> reverts back to 1 entry, foreign keys remain ON
    BackupManager::restore_backup(&pool_lock, &db_path, &backup_file)
        .await
        .expect("Valid restore should succeed");

    {
        let restored = pool_lock.read().await;
        let entries_after = JournalRepository::list_by_company(&restored, company.id)
            .await
            .unwrap();
        assert_eq!(entries_after.len(), 1);
        assert_eq!(entries_after[0].memo, "Initial capital");

        let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys;")
            .fetch_one(&*restored)
            .await
            .unwrap();
        assert_eq!(fk, 1);

        let diag = BackupManager::get_diagnostics(&restored, &db_path, &backups_dir)
            .await
            .unwrap();
        assert_eq!(diag.integrity_status.to_lowercase(), "ok");
        assert!(diag.applied_migrations_count >= 4);

        restored.close().await;
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
