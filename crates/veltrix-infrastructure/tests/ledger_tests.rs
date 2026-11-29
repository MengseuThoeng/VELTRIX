use chrono::NaiveDate;
use rust_decimal::Decimal;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Company, EntryStatus, JournalEntry,
    ReportingBasis, TaxMode,
};
use veltrix_infrastructure::{
    initialize_database, AccountRepository, CompanyRepository, JournalRepository, PeriodRepository,
};
use veltrix_shared::{Currency, VeltrixError};

async fn setup_test_company() -> (
    sqlx::SqlitePool,
    Company,
    Vec<veltrix_domain::Account>,
    Vec<veltrix_domain::AccountingPeriod>,
) {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    let company = Company::new(
        "Ledger Test Co".to_string(),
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
    (pool, company, accounts, periods)
}

#[tokio::test]
async fn test_draft_edit_post_immutability_and_reversal_flow() {
    let (pool, company, accounts, _periods) = setup_test_company().await;
    let cash_id = accounts.iter().find(|a| a.code == "1000").unwrap().id;
    let equity_id = accounts.iter().find(|a| a.code == "3000").unwrap().id;
    let revenue_id = accounts.iter().find(|a| a.code == "4000").unwrap().id;

    // 1. Unbalanced entry can be saved as draft, but posting must fail
    let unbalanced_draft = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 2, 15).unwrap(),
        Currency::USD,
        "Draft investment".to_string(),
        vec![
            (cash_id, Decimal::new(50000, 2), Decimal::ZERO, None),
            (equity_id, Decimal::ZERO, Decimal::new(40000, 2), None),
        ],
    )
    .unwrap();

    // Direct create & post of unbalanced entry must fail
    let post_unbalanced =
        JournalRepository::create_entry(&pool, unbalanced_draft.clone(), true, true).await;
    assert!(matches!(
        post_unbalanced,
        Err(VeltrixError::AccountingInvariant(_))
    ));

    // Save as draft succeeds and gets JE-2026-0001
    let draft = JournalRepository::create_entry(&pool, unbalanced_draft, false, true)
        .await
        .unwrap();
    assert_eq!(draft.status, EntryStatus::Draft);
    assert_eq!(draft.entry_number, "JE-2026-0001");

    // Draft is ignored by account balances and general ledger
    let balances_before =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert!(balances_before.iter().all(|b| b.net_balance.is_zero()));

    // Trying to post unbalanced draft fails
    assert!(matches!(
        JournalRepository::post_draft(&pool, company.id, draft.id).await,
        Err(VeltrixError::AccountingInvariant(_))
    ));

    // Edit draft to make it balanced
    let updated_draft = JournalRepository::update_draft(
        &pool,
        company.id,
        draft.id,
        NaiveDate::from_ymd_opt(2026, 2, 15).unwrap(),
        "Capital contribution".to_string(),
        vec![
            (
                cash_id,
                Decimal::new(50000, 2),
                Decimal::ZERO,
                Some("Cash in".into()),
            ),
            (
                equity_id,
                Decimal::ZERO,
                Decimal::new(50000, 2),
                Some("Owner equity".into()),
            ),
        ],
    )
    .await
    .unwrap();
    assert_eq!(updated_draft.memo, "Capital contribution");

    // Post the balanced draft
    let posted = JournalRepository::post_draft(&pool, company.id, draft.id)
        .await
        .unwrap();
    assert_eq!(posted.status, EntryStatus::Posted);

    // 2. Posted entry CANNOT be edited or deleted (repository + SQLite trigger protection)
    let edit_posted = JournalRepository::update_draft(
        &pool,
        company.id,
        posted.id,
        NaiveDate::from_ymd_opt(2026, 2, 15).unwrap(),
        "Tampered".to_string(),
        vec![],
    )
    .await;
    assert!(matches!(
        edit_posted,
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    let delete_posted = JournalRepository::delete_draft(&pool, company.id, posted.id).await;
    assert!(matches!(
        delete_posted,
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    // Even raw SQL DELETE or UPDATE must be blocked by SQLite trigger!
    let raw_delete = sqlx::query("DELETE FROM journal_entries WHERE id = ?1")
        .bind(posted.id.to_string())
        .execute(&pool)
        .await;
    assert!(
        raw_delete.is_err(),
        "SQLite trigger must abort DELETE of posted entry"
    );

    let raw_update = sqlx::query("UPDATE journal_entries SET memo = 'Hacked' WHERE id = ?1")
        .bind(posted.id.to_string())
        .execute(&pool)
        .await;
    assert!(
        raw_update.is_err(),
        "SQLite trigger must abort silent UPDATE of posted entry"
    );

    // 3. Post a second entry for revenue, verify account balances and general ledger
    let rev_entry = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 3, 5).unwrap(),
        Currency::USD,
        "Consulting service".to_string(),
        vec![
            (cash_id, Decimal::new(25000, 2), Decimal::ZERO, None),
            (revenue_id, Decimal::ZERO, Decimal::new(25000, 2), None),
        ],
    )
    .unwrap();
    let rev_posted = JournalRepository::create_entry(&pool, rev_entry, true, true)
        .await
        .unwrap();
    assert_eq!(rev_posted.entry_number, "JE-2026-0002");

    let balances = JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
        .await
        .unwrap();
    let cash_bal = balances.iter().find(|b| b.code == "1000").unwrap();
    assert_eq!(cash_bal.net_balance.amount, Decimal::new(75000, 2)); // $500 + $250 = $750.00

    let ledger = JournalRepository::get_general_ledger(
        &pool,
        company.id,
        cash_id,
        Currency::USD,
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(ledger.len(), 2);
    assert_eq!(ledger[0].running_balance.amount, Decimal::new(50000, 2));
    assert_eq!(ledger[1].running_balance.amount, Decimal::new(75000, 2));

    // 4. Reverse the revenue entry -> zeroes out revenue & reduces cash back to $500.00
    let (marked_orig, reversal) = JournalRepository::reverse_entry(
        &pool,
        company.id,
        rev_posted.id,
        NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
        true,
    )
    .await
    .unwrap();
    assert_eq!(marked_orig.status, EntryStatus::Reversed);
    assert_eq!(marked_orig.reversed_by_id, Some(reversal.id));
    assert_eq!(reversal.reversal_of_id, Some(marked_orig.id));
    assert_eq!(reversal.entry_number, "JE-2026-0003");

    let balances_after =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    let cash_after = balances_after.iter().find(|b| b.code == "1000").unwrap();
    let rev_after = balances_after.iter().find(|b| b.code == "4000").unwrap();
    assert_eq!(cash_after.net_balance.amount, Decimal::new(50000, 2));
    assert!(rev_after.net_balance.is_zero());

    // Reversing an already reversed entry fails
    let double_rev = JournalRepository::reverse_entry(
        &pool,
        company.id,
        rev_posted.id,
        NaiveDate::from_ymd_opt(2026, 3, 12).unwrap(),
        true,
    )
    .await;
    assert!(matches!(
        double_rev,
        Err(VeltrixError::InvalidStateTransition(_))
    ));
}

#[tokio::test]
async fn test_closed_period_and_inactive_account_rejection_in_db() {
    let (pool, company, accounts, periods) = setup_test_company().await;
    let cash_id = accounts[0].id;
    let equity_id = accounts[5].id;

    // Close Jan 2026
    PeriodRepository::close_period(&pool, company.id, periods[0].id)
        .await
        .unwrap();

    let closed_entry = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 1, 20).unwrap(),
        Currency::USD,
        "Jan entry".to_string(),
        vec![
            (cash_id, Decimal::new(1000, 2), Decimal::ZERO, None),
            (equity_id, Decimal::ZERO, Decimal::new(1000, 2), None),
        ],
    )
    .unwrap();

    let res = JournalRepository::create_entry(&pool, closed_entry, true, true).await;
    assert!(matches!(res, Err(VeltrixError::LockedPeriod(_))));

    // Deactivate equity account and try posting in Feb (Open)
    AccountRepository::set_active(&pool, company.id, equity_id, false)
        .await
        .unwrap();

    let inactive_entry = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 2, 20).unwrap(),
        Currency::USD,
        "Inactive account".to_string(),
        vec![
            (cash_id, Decimal::new(1000, 2), Decimal::ZERO, None),
            (equity_id, Decimal::ZERO, Decimal::new(1000, 2), None),
        ],
    )
    .unwrap();

    let res_inactive = JournalRepository::create_entry(&pool, inactive_entry, true, true).await;
    assert!(matches!(res_inactive, Err(VeltrixError::Validation(_))));
}
