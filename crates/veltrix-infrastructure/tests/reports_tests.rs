use chrono::NaiveDate;
use rust_decimal::Decimal;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, BillLineDraftSpec, Company, Customer,
    InvoiceLineDraftSpec, JournalEntry, PurchaseBill, ReportingBasis, SalesInvoice, TaxMode,
    Vendor,
};
use veltrix_infrastructure::{
    initialize_database, CompanyRepository, CustomerRepository, JournalRepository,
    PurchasesRepository, ReportsRepository, SalesRepository, VendorRepository,
};
use veltrix_shared::Currency;

#[tokio::test]
async fn test_reports_reconcile_with_ledger_and_exclude_drafts() {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    let company = Company::new(
        "Reports Co".into(),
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

    let cash_id = accounts.iter().find(|a| a.code == "1000").unwrap().id;
    let bank_id = accounts.iter().find(|a| a.code == "1010").unwrap().id;
    let equity_id = accounts.iter().find(|a| a.code == "3000").unwrap().id;
    let rev_id = accounts.iter().find(|a| a.code == "4000").unwrap().id;
    let rent_id = accounts.iter().find(|a| a.code == "6100").unwrap().id;

    // 1. Owner invests $2,000 into Bank (posted)
    let je = JournalEntry::new_draft(
        company.id,
        String::new(),
        NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
        Currency::USD,
        "Seed capital".into(),
        vec![
            (bank_id, Decimal::new(200000, 2), Decimal::ZERO, None),
            (equity_id, Decimal::ZERO, Decimal::new(200000, 2), None),
        ],
    )
    .unwrap();
    JournalRepository::create_entry(&pool, je, true, true)
        .await
        .unwrap();

    // 2. Customer + Posted Invoice ($1,000) + Partial Payment ($400 to Cash)
    let cust = Customer::new(
        company.id,
        "C1".into(),
        "Alpha Corp".into(),
        None,
        None,
        None,
    )
    .unwrap();
    CustomerRepository::create(&pool, &cust).await.unwrap();

    let inv = SalesInvoice::new_draft(
        company.id,
        String::new(),
        cust.id,
        NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
        Currency::USD,
        None,
        vec![InvoiceLineDraftSpec {
            item_id: None,
            description: "Design work".into(),
            income_account_id: rev_id,
            quantity: Decimal::from(1),
            unit_price: Decimal::new(100000, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();
    let saved_inv = SalesRepository::create_draft_invoice(&pool, inv, true)
        .await
        .unwrap();
    SalesRepository::post_invoice(&pool, company.id, saved_inv.id, true)
        .await
        .unwrap();
    SalesRepository::record_customer_payment(
        &pool,
        company.id,
        cust.id,
        NaiveDate::from_ymd_opt(2026, 2, 10).unwrap(),
        cash_id,
        Currency::USD,
        Decimal::new(40000, 2),
        None,
        vec![(saved_inv.id, Decimal::new(40000, 2))],
        true,
    )
    .await
    .unwrap();

    // Draft invoice ($9,999) MUST BE IGNORED by all financial reports!
    let draft_inv = SalesInvoice::new_draft(
        company.id,
        String::new(),
        cust.id,
        NaiveDate::from_ymd_opt(2026, 2, 12).unwrap(),
        NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
        Currency::USD,
        None,
        vec![InvoiceLineDraftSpec {
            item_id: None,
            description: "Unposted draft".into(),
            income_account_id: rev_id,
            quantity: Decimal::from(1),
            unit_price: Decimal::new(999900, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();
    SalesRepository::create_draft_invoice(&pool, draft_inv, true)
        .await
        .unwrap();

    // 3. Vendor + Posted Bill ($300) + Full Payment from Bank
    let vend = Vendor::new(
        company.id,
        "V1".into(),
        "OfficeSpace".into(),
        None,
        None,
        None,
    )
    .unwrap();
    VendorRepository::create(&pool, &vend).await.unwrap();

    let bill = PurchaseBill::new_draft(
        company.id,
        String::new(),
        None,
        vend.id,
        NaiveDate::from_ymd_opt(2026, 2, 15).unwrap(),
        NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
        Currency::USD,
        None,
        vec![BillLineDraftSpec {
            description: "Feb rent".into(),
            expense_account_id: rent_id,
            quantity: Decimal::from(1),
            unit_price: Decimal::new(30000, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();
    let saved_bill = PurchasesRepository::create_draft_bill(&pool, bill, true)
        .await
        .unwrap();
    PurchasesRepository::post_bill(&pool, company.id, saved_bill.id, true)
        .await
        .unwrap();
    PurchasesRepository::record_vendor_payment(
        &pool,
        company.id,
        vend.id,
        NaiveDate::from_ymd_opt(2026, 2, 20).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(30000, 2),
        None,
        vec![(saved_bill.id, Decimal::new(30000, 2))],
        true,
    )
    .await
    .unwrap();

    // Verify Reports as of 2026-02-28
    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let end = NaiveDate::from_ymd_opt(2026, 2, 28).unwrap();

    let tb = ReportsRepository::get_trial_balance(&pool, company.id, Currency::USD, end)
        .await
        .unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debits, tb.total_credits);
    // Cash ($400) + Bank ($1700) + AR ($600) + Expense ($300) = $3,000 DR
    // Equity ($2000) + Revenue ($1000) = $3,000 CR
    assert_eq!(tb.total_debits.amount, Decimal::new(300000, 2));

    let pnl = ReportsRepository::get_profit_and_loss(&pool, company.id, Currency::USD, start, end)
        .await
        .unwrap();
    assert_eq!(pnl.total_revenue.amount, Decimal::new(100000, 2));
    assert_eq!(pnl.total_expenses.amount, Decimal::new(30000, 2));
    assert_eq!(pnl.net_income.amount, Decimal::new(70000, 2));

    let bs = ReportsRepository::get_balance_sheet(&pool, company.id, Currency::USD, end)
        .await
        .unwrap();
    assert!(bs.is_balanced);
    // Assets = Cash $400 + Bank $1700 + AR $600 = $2,700
    assert_eq!(bs.total_assets.amount, Decimal::new(270000, 2));
    // Liabilities = $0, Equity = $2,000 + $700 Net Income = $2,700
    assert_eq!(
        bs.total_liabilities_and_equity.amount,
        Decimal::new(270000, 2)
    );

    let cash_report =
        ReportsRepository::get_cash_bank_activity(&pool, company.id, Currency::USD, start, end)
            .await
            .unwrap();
    // Cash ($400) + Bank ($1700) = $2,100
    assert_eq!(
        cash_report.total_cash_closing.amount,
        Decimal::new(210000, 2)
    );
    assert_eq!(cash_report.transactions.len(), 3);
}
