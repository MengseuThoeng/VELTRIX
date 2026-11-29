use chrono::NaiveDate;
use rust_decimal::Decimal;
use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Customer, CustomerPayment,
    InvoiceLineDraftSpec, InvoiceStatus, Item, ItemKind, SalesInvoice,
};
use veltrix_shared::{Currency, Money, VeltrixError};

#[test]
fn test_invoice_calculation_rounding_and_posting_journal() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let ar_id = accounts.iter().find(|a| a.code == "1200").unwrap().id;
    let rev_id = accounts.iter().find(|a| a.code == "4000").unwrap().id;
    let tax_id = accounts.iter().find(|a| a.code == "2100").unwrap().id;

    let customer = Customer::new(
        company_id,
        "CUST-001".into(),
        "Blue Harbor Co".into(),
        Some("ap@blueharbor.example".into()),
        None,
        None,
    )
    .unwrap();

    // 3 units @ 33.335 -> subtotal = 3 * 33.34 = 100.02, 10% tax = 10.002 -> 10.00, total = 110.02
    let invoice = SalesInvoice::new_draft(
        company_id,
        "INV-2026-0001".into(),
        customer.id,
        NaiveDate::from_ymd_opt(2026, 6, 10).unwrap(),
        NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        Currency::USD,
        None,
        vec![InvoiceLineDraftSpec {
            item_id: None,
            description: "Advisory Retainer".into(),
            income_account_id: rev_id,
            quantity: Decimal::from(3),
            unit_price: Decimal::new(33335, 3),
            tax_rate_percent: Decimal::from(10),
        }],
    )
    .unwrap();

    assert_eq!(invoice.subtotal.amount, Decimal::new(10002, 2));
    assert_eq!(invoice.tax_total.amount, Decimal::new(1000, 2));
    assert_eq!(invoice.total.amount, Decimal::new(11002, 2));

    let journal = invoice
        .build_posting_journal(
            "JE-2026-0001".into(),
            ar_id,
            Some(tax_id),
            &accounts,
            &periods,
        )
        .expect("Invoice posting journal should balance and succeed");

    assert!(journal.validate_double_entry().is_ok());
    assert_eq!(
        journal.total_debit().unwrap().amount,
        Decimal::new(11002, 2)
    );
    assert_eq!(
        journal.total_credit().unwrap().amount,
        Decimal::new(11002, 2)
    );
    assert_eq!(journal.lines.len(), 3);
}

#[test]
fn test_partial_full_payments_and_invalid_transitions() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let bank_id = accounts.iter().find(|a| a.code == "1010").unwrap().id;
    let ar_id = accounts.iter().find(|a| a.code == "1200").unwrap().id;
    let rev_id = accounts.iter().find(|a| a.code == "4000").unwrap().id;

    let item = Item::new(
        company_id,
        "SVC-01".into(),
        "Web Development".into(),
        ItemKind::Service,
        Decimal::new(50000, 2),
        Currency::USD,
        rev_id,
        None,
    )
    .unwrap();

    let mut invoice = SalesInvoice::new_draft(
        company_id,
        "INV-2026-0001".into(),
        Uuid::new_v4(),
        NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 5, 31).unwrap(),
        Currency::USD,
        None,
        vec![InvoiceLineDraftSpec {
            item_id: Some(item.id),
            description: item.name.clone(),
            income_account_id: item.income_account_id,
            quantity: Decimal::from(2),
            unit_price: item.unit_price.amount,
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();

    // Draft invoice cannot receive a payment
    assert!(matches!(
        invoice.apply_payment(Money::from_minor_units(10000, Currency::USD)),
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    // Mark posted
    invoice.status = InvoiceStatus::Posted;

    // Partial payment: $400.00 of $1,000.00
    invoice
        .apply_payment(Money::from_minor_units(40000, Currency::USD))
        .unwrap();
    assert_eq!(invoice.status, InvoiceStatus::PartiallyPaid);
    assert_eq!(
        invoice.outstanding_amount().unwrap().amount,
        Decimal::new(60000, 2)
    );

    // Overpayment ($700.00 > $600.00 remaining) must be rejected
    assert!(matches!(
        invoice.apply_payment(Money::from_minor_units(70000, Currency::USD)),
        Err(VeltrixError::Validation(_))
    ));

    // Full settlement: remaining $600.00
    let (payment, pay_journal) = CustomerPayment::create_with_journal(
        company_id,
        "PAY-2026-0001".into(),
        "JE-2026-0002".into(),
        invoice.customer_id,
        NaiveDate::from_ymd_opt(2026, 5, 15).unwrap(),
        bank_id,
        ar_id,
        Currency::USD,
        Decimal::new(60000, 2),
        Some("WIRE-889".into()),
        vec![(invoice.id, Decimal::new(60000, 2))],
        &accounts,
        &periods,
    )
    .unwrap();

    assert_eq!(payment.amount.amount, Decimal::new(60000, 2));
    assert!(pay_journal.validate_double_entry().is_ok());

    invoice
        .apply_payment(Money::from_minor_units(60000, Currency::USD))
        .unwrap();
    assert_eq!(invoice.status, InvoiceStatus::Paid);
    assert!(invoice.outstanding_amount().unwrap().is_zero());

    // Paid invoice cannot receive another payment
    assert!(matches!(
        invoice.apply_payment(Money::from_minor_units(100, Currency::USD)),
        Err(VeltrixError::InvalidStateTransition(_))
    ));
}
