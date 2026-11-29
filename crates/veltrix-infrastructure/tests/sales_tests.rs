use chrono::NaiveDate;
use rust_decimal::Decimal;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Company, Customer,
    InvoiceLineDraftSpec, InvoiceStatus, Item, ItemKind, ReportingBasis, SalesInvoice, TaxMode,
};
use veltrix_infrastructure::{
    initialize_database, CompanyRepository, CustomerRepository, ItemRepository, JournalRepository,
    SalesRepository,
};
use veltrix_shared::{Currency, VeltrixError};

#[tokio::test]
async fn test_sales_invoice_posting_partial_full_payments_and_aging() {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    let company = Company::new(
        "Sales Co".into(),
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
    let ar_id = accounts.iter().find(|a| a.code == "1200").unwrap().id;
    let rev_id = accounts.iter().find(|a| a.code == "4000").unwrap().id;

    let customer = Customer::new(
        company.id,
        "CUST-001".into(),
        "Harbor Retail".into(),
        Some("billing@harbor.test".into()),
        None,
        None,
    )
    .unwrap();
    CustomerRepository::create(&pool, &customer).await.unwrap();

    let item = Item::new(
        company.id,
        "SVC-100".into(),
        "Monthly Advisory".into(),
        ItemKind::Service,
        Decimal::new(100000, 2),
        Currency::USD,
        rev_id,
        None,
    )
    .unwrap();
    ItemRepository::create(&pool, &item).await.unwrap();

    // 1. Create Draft Invoice ($1,000 + 10% tax = $1,100.00)
    let draft = SalesInvoice::new_draft(
        company.id,
        String::new(),
        customer.id,
        NaiveDate::from_ymd_opt(2026, 4, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 4, 30).unwrap(),
        Currency::USD,
        Some("April retainer".into()),
        vec![InvoiceLineDraftSpec {
            item_id: Some(item.id),
            description: item.name.clone(),
            income_account_id: item.income_account_id,
            quantity: Decimal::from(1),
            unit_price: item.unit_price.amount,
            tax_rate_percent: Decimal::from(10),
        }],
    )
    .unwrap();

    let saved = SalesRepository::create_draft_invoice(&pool, draft, true)
        .await
        .unwrap();
    assert_eq!(saved.invoice_number, "INV-2026-0001");
    assert_eq!(saved.status, InvoiceStatus::Draft);
    assert_eq!(saved.total.amount, Decimal::new(110000, 2));

    // Draft invoice must NOT affect AR GL balance or aging
    let balances_draft =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert!(balances_draft
        .iter()
        .find(|b| b.id_eq(ar_id))
        .unwrap()
        .net_balance
        .is_zero());

    // Payment against draft invoice must fail
    let pay_draft = SalesRepository::record_customer_payment(
        &pool,
        company.id,
        customer.id,
        NaiveDate::from_ymd_opt(2026, 4, 10).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(50000, 2),
        None,
        vec![(saved.id, Decimal::new(50000, 2))],
        true,
    )
    .await;
    assert!(matches!(
        pay_draft,
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    // 2. Post Invoice -> creates JE-2026-0001 and updates AR to $1,100.00
    let posted = SalesRepository::post_invoice(&pool, company.id, saved.id, true)
        .await
        .unwrap();
    assert_eq!(posted.status, InvoiceStatus::Posted);
    assert!(posted.journal_entry_id.is_some());

    let balances_posted =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert_eq!(
        balances_posted
            .iter()
            .find(|b| b.id_eq(ar_id))
            .unwrap()
            .net_balance
            .amount,
        Decimal::new(110000, 2)
    );

    // 3. Partial Payment ($400.00) -> AR drops to $700.00, Invoice -> PartiallyPaid
    SalesRepository::record_customer_payment(
        &pool,
        company.id,
        customer.id,
        NaiveDate::from_ymd_opt(2026, 4, 15).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(40000, 2),
        Some("CHK-101".into()),
        vec![(posted.id, Decimal::new(40000, 2))],
        true,
    )
    .await
    .unwrap();

    let after_partial = SalesRepository::get_invoice(&pool, company.id, posted.id)
        .await
        .unwrap();
    assert_eq!(after_partial.status, InvoiceStatus::PartiallyPaid);
    assert_eq!(
        after_partial.outstanding_amount().unwrap().amount,
        Decimal::new(70000, 2)
    );

    // Aging as of 2026-05-15 (15 days past 2026-04-30 due date -> 1-30 days bucket)
    let aging = SalesRepository::get_receivables_aging(
        &pool,
        company.id,
        Currency::USD,
        NaiveDate::from_ymd_opt(2026, 5, 15).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(aging.len(), 1);
    assert_eq!(aging[0].days_1_to_30.amount, Decimal::new(70000, 2));
    assert_eq!(aging[0].total_outstanding.amount, Decimal::new(70000, 2));

    // 4. Full Settlement ($700.00) -> Invoice Paid, AR $0.00, Bank $1,100.00
    SalesRepository::record_customer_payment(
        &pool,
        company.id,
        customer.id,
        NaiveDate::from_ymd_opt(2026, 5, 16).unwrap(),
        bank_id,
        Currency::USD,
        Decimal::new(70000, 2),
        Some("WIRE-202".into()),
        vec![(posted.id, Decimal::new(70000, 2))],
        true,
    )
    .await
    .unwrap();

    let settled = SalesRepository::get_invoice(&pool, company.id, posted.id)
        .await
        .unwrap();
    assert_eq!(settled.status, InvoiceStatus::Paid);
    assert!(settled.outstanding_amount().unwrap().is_zero());

    let balances_final =
        JournalRepository::get_account_balances(&pool, company.id, Currency::USD, None)
            .await
            .unwrap();
    assert!(balances_final
        .iter()
        .find(|b| b.id_eq(ar_id))
        .unwrap()
        .net_balance
        .is_zero());
    assert_eq!(
        balances_final
            .iter()
            .find(|b| b.id_eq(bank_id))
            .unwrap()
            .net_balance
            .amount,
        Decimal::new(110000, 2)
    );

    let aging_final = SalesRepository::get_receivables_aging(
        &pool,
        company.id,
        Currency::USD,
        NaiveDate::from_ymd_opt(2026, 5, 20).unwrap(),
    )
    .await
    .unwrap();
    assert!(aging_final.is_empty());
}

trait HasAccountId {
    fn id_eq(&self, id: uuid::Uuid) -> bool;
}
impl HasAccountId for veltrix_infrastructure::AccountBalanceRow {
    fn id_eq(&self, id: uuid::Uuid) -> bool {
        self.account_id == id
    }
}
