use chrono::{Datelike, NaiveDate, Utc};
use veltrix_application::{
    AccountService, BillLineInput, CreateRecurringTemplateInput, InvoiceLineInput,
    MaintenanceService, PurchasesService, RecurringService, SalesService,
};
use veltrix_infrastructure::initialize_database;

async fn setup() -> (sqlx::SqlitePool, String, String, String, String) {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    MaintenanceService::seed_demo_company(&pool).await.unwrap();
    let customer = SalesService::list_customers(&pool).await.unwrap()[0]
        .id
        .clone();
    let vendor = PurchasesService::list_vendors(&pool).await.unwrap()[0]
        .id
        .clone();
    let accounts = AccountService::list_accounts(&pool).await.unwrap();
    let income = accounts
        .iter()
        .find(|a| a.account_type == "revenue")
        .unwrap()
        .id
        .clone();
    let expense = accounts
        .iter()
        .find(|a| a.account_type == "expense")
        .unwrap()
        .id
        .clone();
    (pool, customer, vendor, income, expense)
}

fn invoice_template(
    customer: &str,
    income: &str,
    start: &str,
    end: Option<&str>,
) -> CreateRecurringTemplateInput {
    CreateRecurringTemplateInput {
        kind: "invoice".into(),
        name: "Retainer".into(),
        party_id: customer.into(),
        frequency: "monthly".into(),
        start_date: start.into(),
        end_date: end.map(String::from),
        due_days: 14,
        vendor_reference: None,
        notes: Some("Monthly retainer".into()),
        invoice_lines: vec![InvoiceLineInput {
            item_id: None,
            description: "Retainer".into(),
            income_account_id: income.into(),
            quantity: "1".into(),
            unit_price: "500.00".into(),
            tax_rate_percent: "0".into(),
        }],
        bill_lines: vec![],
    }
}

#[tokio::test]
async fn generates_draft_invoices_and_advances_schedule() {
    let (pool, customer, _vendor, income, _expense) = setup().await;
    let year = Utc::now().year();
    let start = format!("{year}-03-31");
    RecurringService::create_template(&pool, invoice_template(&customer, &income, &start, None))
        .await
        .unwrap();

    // Not due yet.
    let today = NaiveDate::from_ymd_opt(year, 3, 30).unwrap();
    let r = RecurringService::generate_due(&pool, today).await.unwrap();
    assert!(r.created.is_empty() && r.errors.is_empty());

    // Due on Mar 31 and Apr 30 (month-end clamped), so two drafts.
    let today = NaiveDate::from_ymd_opt(year, 5, 1).unwrap();
    let r = RecurringService::generate_due(&pool, today).await.unwrap();
    assert_eq!(r.created.len(), 2, "errors: {:?}", r.errors);
    assert_eq!(r.created[1].document_date, format!("{year}-04-30"));

    let invoices = SalesService::list_invoices(&pool).await.unwrap();
    let drafts = invoices.iter().filter(|i| i.status == "draft").count();
    assert!(drafts >= 2);

    let templates = RecurringService::list_templates(&pool).await.unwrap();
    assert_eq!(templates[0].next_run_date, format!("{year}-05-30"));

    // Idempotent for the same day.
    let again = RecurringService::generate_due(&pool, today).await.unwrap();
    assert!(again.created.is_empty());
}

#[tokio::test]
async fn template_deactivates_after_end_date_and_pause_skips() {
    let (pool, customer, _v, income, _e) = setup().await;
    let year = Utc::now().year();
    let t = RecurringService::create_template(
        &pool,
        invoice_template(
            &customer,
            &income,
            &format!("{year}-03-01"),
            Some(&format!("{year}-04-01")),
        ),
    )
    .await
    .unwrap();

    RecurringService::set_template_active(&pool, &t.id, false)
        .await
        .unwrap();
    let today = NaiveDate::from_ymd_opt(year, 6, 1).unwrap();
    assert!(RecurringService::generate_due(&pool, today)
        .await
        .unwrap()
        .created
        .is_empty());

    RecurringService::set_template_active(&pool, &t.id, true)
        .await
        .unwrap();
    let r = RecurringService::generate_due(&pool, today).await.unwrap();
    assert_eq!(r.created.len(), 2);
    let after = RecurringService::list_templates(&pool).await.unwrap();
    assert!(!after[0].is_active);
}

#[tokio::test]
async fn generates_draft_bills_and_validates_input() {
    let (pool, _c, vendor, _i, expense) = setup().await;
    let year = Utc::now().year();
    let input = CreateRecurringTemplateInput {
        kind: "bill".into(),
        name: "Rent".into(),
        party_id: vendor,
        frequency: "monthly".into(),
        start_date: format!("{year}-02-01"),
        end_date: None,
        due_days: 7,
        vendor_reference: Some("RENT".into()),
        notes: None,
        invoice_lines: vec![],
        bill_lines: vec![BillLineInput {
            description: "Office rent".into(),
            expense_account_id: expense,
            quantity: "1".into(),
            unit_price: "300.00".into(),
            tax_rate_percent: "0".into(),
        }],
    };
    RecurringService::create_template(&pool, input.clone())
        .await
        .unwrap();
    let r = RecurringService::generate_due(&pool, NaiveDate::from_ymd_opt(year, 2, 1).unwrap())
        .await
        .unwrap();
    assert_eq!(r.created.len(), 1, "errors: {:?}", r.errors);
    assert!(r.created[0].document_number.starts_with("BILL-"));

    let mut bad = input.clone();
    bad.bill_lines.clear();
    assert!(RecurringService::create_template(&pool, bad).await.is_err());
    let mut bad = input.clone();
    bad.frequency = "daily".into();
    assert!(RecurringService::create_template(&pool, bad).await.is_err());
    let mut bad = input;
    bad.end_date = Some(format!("{}-01-01", year - 1));
    assert!(RecurringService::create_template(&pool, bad).await.is_err());
}
