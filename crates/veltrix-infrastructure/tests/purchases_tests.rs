use chrono::NaiveDate;
use rust_decimal::Decimal;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, BillLineDraftSpec, BillStatus,
    Company, PurchaseBill, ReportingBasis, TaxMode, Vendor,
};
use veltrix_infrastructure::{
    initialize_database, CompanyRepository, JournalRepository, PurchasesRepository,
    VendorRepository,
};
use veltrix_shared::{Currency, VeltrixError};

#[tokio::test]
async fn test_purchase_bill_posting_partial_full_payments_and_ap_aging() {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    let company = Company::new(
        "Purchases Co".into(),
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

    let bank_id = accounts.iter().find(|a| a.code == "1010").unwrap().id;
    let ap_id = accounts.iter().find(|a| a.code == "2000").unwrap().id;
    let rent_id = accounts.iter().find(|a| a.code == "6100").unwrap().id;

    let vendor = Vendor::new(
        company.id,
        "VEND-001".into(),
        "CloudHost Inc".into(),
        Some("ar@cloudhost.test".into()),
        None,
        None,
    )
    .unwrap();
    VendorRepository::create(&pool, &vendor).await.unwrap();

    let draft = PurchaseBill::new_draft(
        company.id,
        String::new(),
        Some("CH-901".into()),
        vendor.id,
        NaiveDate::from_ymd_opt(2026, 4, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 4, 30).unwrap(),
        Currency::USD,
        Some("April servers".into()),
        vec![BillLineDraftSpec {
            description: "Server cluster".into(),
            expense_account_id: rent_id,
            quantity: Decimal::from(2),
            unit_price: Decimal::new(40000, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();

    let saved = PurchasesRepository::create_draft_bill(&pool, draft, true)
        .await
        .unwrap();
    assert_eq!(saved.bill_number, "BILL-2026-0001");
    assert_eq!(saved.status, BillStatus::Draft);
    assert_eq!(saved.total.amount, Decimal::new(80000, 2));

    // Paying a draft bill must fail
    let pay_draft = PurchasesRepository::record_vendor_payment(
        &pool,
        company.id,
        vendor.id,
        NaiveDate::from_ymd_opt(2026, 4, 5).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(20000, 2),
        None,
        vec![(saved.id, Decimal::new(20000, 2))],
        true,
    )
    .await;
    assert!(matches!(
        pay_draft,
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    // Post bill -> AP becomes $800.00, Rent Expense becomes $800.00
    let posted = PurchasesRepository::post_bill(&pool, company.id, saved.id, true)
        .await
        .unwrap();
    assert_eq!(posted.status, BillStatus::Posted);

    let balances_posted =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert_eq!(
        balances_posted
            .iter()
            .find(|b| b.account_id == ap_id)
            .unwrap()
            .net_balance
            .amount,
        Decimal::new(80000, 2)
    );
    assert_eq!(
        balances_posted
            .iter()
            .find(|b| b.account_id == rent_id)
            .unwrap()
            .net_balance
            .amount,
        Decimal::new(80000, 2)
    );

    // Partial payment ($300.00) -> AP drops to $500.00
    PurchasesRepository::record_vendor_payment(
        &pool,
        company.id,
        vendor.id,
        NaiveDate::from_ymd_opt(2026, 4, 15).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(30000, 2),
        Some("WIRE-1".into()),
        vec![(posted.id, Decimal::new(30000, 2))],
        true,
    )
    .await
    .unwrap();

    let after_partial = PurchasesRepository::get_bill(&pool, company.id, posted.id)
        .await
        .unwrap();
    assert_eq!(after_partial.status, BillStatus::PartiallyPaid);
    assert_eq!(
        after_partial.outstanding_amount().unwrap().amount,
        Decimal::new(50000, 2)
    );

    let aging = PurchasesRepository::get_payables_aging(
        &pool,
        company.id,
        Currency::USD,
        NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(aging.len(), 1);
    assert_eq!(aging[0].days_1_to_30.amount, Decimal::new(50000, 2));

    // Full settlement ($500.00) -> Bill Paid, AP $0.00
    PurchasesRepository::record_vendor_payment(
        &pool,
        company.id,
        vendor.id,
        NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(50000, 2),
        Some("WIRE-2".into()),
        vec![(posted.id, Decimal::new(50000, 2))],
        true,
    )
    .await
    .unwrap();

    let settled = PurchasesRepository::get_bill(&pool, company.id, posted.id)
        .await
        .unwrap();
    assert_eq!(settled.status, BillStatus::Paid);

    let balances_final =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert!(balances_final
        .iter()
        .find(|b| b.account_id == ap_id)
        .unwrap()
        .net_balance
        .is_zero());
}
