use chrono::NaiveDate;
use rust_decimal::Decimal;
use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, BillLineDraftSpec, BillStatus,
    PurchaseBill, Vendor, VendorPayment,
};
use veltrix_shared::{Currency, Money, VeltrixError};

#[test]
fn test_bill_calculation_and_posting_journal() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let ap_id = accounts.iter().find(|a| a.code == "2000").unwrap().id;
    let rent_id = accounts.iter().find(|a| a.code == "6100").unwrap().id;

    let vendor = Vendor::new(
        company_id,
        "VEND-001".into(),
        "Metro Office Properties".into(),
        None,
        None,
        None,
    )
    .unwrap();

    let bill = PurchaseBill::new_draft(
        company_id,
        "BILL-2026-0001".into(),
        Some("RENT-2026-05".into()),
        vendor.id,
        NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 5, 15).unwrap(),
        Currency::USD,
        None,
        vec![BillLineDraftSpec {
            description: "May office lease".into(),
            expense_account_id: rent_id,
            quantity: Decimal::from(1),
            unit_price: Decimal::new(150000, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();

    assert_eq!(bill.total.amount, Decimal::new(150000, 2));

    let journal = bill
        .build_posting_journal("JE-2026-0001".into(), ap_id, &accounts, &periods)
        .expect("Bill posting journal should balance");
    assert!(journal.validate_double_entry().is_ok());
    assert_eq!(
        journal.total_debit().unwrap().amount,
        Decimal::new(150000, 2)
    );
}

#[test]
fn test_vendor_partial_full_payments_and_invalid_transitions() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let bank_id = accounts.iter().find(|a| a.code == "1010").unwrap().id;
    let ap_id = accounts.iter().find(|a| a.code == "2000").unwrap().id;
    let software_id = accounts.iter().find(|a| a.code == "6200").unwrap().id;

    let mut bill = PurchaseBill::new_draft(
        company_id,
        "BILL-2026-0001".into(),
        None,
        Uuid::new_v4(),
        NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 5, 30).unwrap(),
        Currency::USD,
        None,
        vec![BillLineDraftSpec {
            description: "Annual cloud hosting".into(),
            expense_account_id: software_id,
            quantity: Decimal::from(1),
            unit_price: Decimal::new(80000, 2),
            tax_rate_percent: Decimal::ZERO,
        }],
    )
    .unwrap();

    // Draft bill cannot be paid
    assert!(matches!(
        bill.apply_payment(Money::from_minor_units(10000, Currency::USD)),
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    bill.status = BillStatus::Posted;

    // Partial payment ($300 of $800)
    bill.apply_payment(Money::from_minor_units(30000, Currency::USD))
        .unwrap();
    assert_eq!(bill.status, BillStatus::PartiallyPaid);
    assert_eq!(
        bill.outstanding_amount().unwrap().amount,
        Decimal::new(50000, 2)
    );

    // Overpayment ($600 > $500 remaining) must fail
    assert!(matches!(
        bill.apply_payment(Money::from_minor_units(60000, Currency::USD)),
        Err(VeltrixError::Validation(_))
    ));

    // Full settlement ($500)
    let (_payment, journal) = VendorPayment::create_with_journal(
        company_id,
        "VPAY-2026-0001".into(),
        "JE-2026-0002".into(),
        bill.vendor_id,
        NaiveDate::from_ymd_opt(2026, 5, 20).unwrap(),
        bank_id,
        ap_id,
        Currency::USD,
        Decimal::new(50000, 2),
        Some("ACH-55".into()),
        vec![(bill.id, Decimal::new(50000, 2))],
        &accounts,
        &periods,
    )
    .unwrap();
    assert!(journal.validate_double_entry().is_ok());

    bill.apply_payment(Money::from_minor_units(50000, Currency::USD))
        .unwrap();
    assert_eq!(bill.status, BillStatus::Paid);
    assert!(bill.outstanding_amount().unwrap().is_zero());

    // Already paid bill cannot accept further payment
    assert!(matches!(
        bill.apply_payment(Money::from_minor_units(100, Currency::USD)),
        Err(VeltrixError::InvalidStateTransition(_))
    ));
}
