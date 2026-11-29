use chrono::NaiveDate;
use uuid::Uuid;
use veltrix_domain::{
    build_balance_sheet_report, build_profit_and_loss_report, build_trial_balance_report,
    csv_escape, AccountType,
};
use veltrix_shared::{Currency, Money};

#[test]
fn test_trial_balance_pnl_and_balance_sheet_reconciliation() {
    let as_of = NaiveDate::from_ymd_opt(2026, 6, 30).unwrap();
    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();

    // Cash: +1,000 equity + 500 revenue - 200 expense = 1,300 DR
    // AP: 100 CR
    // Equity: 1,000 CR
    // Revenue: 500 CR
    // Expense: 300 DR (200 paid + 100 AP)
    let raw = vec![
        (
            Uuid::new_v4(),
            "1000".into(),
            "Cash, \"Main\"".into(),
            AccountType::Asset,
            Money::from_minor_units(150000, Currency::USD),
            Money::from_minor_units(20000, Currency::USD),
        ),
        (
            Uuid::new_v4(),
            "2000".into(),
            "Accounts Payable".into(),
            AccountType::Liability,
            Money::zero(Currency::USD),
            Money::from_minor_units(10000, Currency::USD),
        ),
        (
            Uuid::new_v4(),
            "3000".into(),
            "Owner Equity".into(),
            AccountType::Equity,
            Money::zero(Currency::USD),
            Money::from_minor_units(100000, Currency::USD),
        ),
        (
            Uuid::new_v4(),
            "4000".into(),
            "Sales Revenue".into(),
            AccountType::Revenue,
            Money::zero(Currency::USD),
            Money::from_minor_units(50000, Currency::USD),
        ),
        (
            Uuid::new_v4(),
            "6000".into(),
            "Operating Expenses".into(),
            AccountType::Expense,
            Money::from_minor_units(30000, Currency::USD),
            Money::zero(Currency::USD),
        ),
    ];

    let tb = build_trial_balance_report(as_of, Currency::USD, raw.clone()).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(
        tb.total_debits,
        Money::from_minor_units(160000, Currency::USD)
    );
    assert_eq!(
        tb.total_credits,
        Money::from_minor_units(160000, Currency::USD)
    );

    let tb_csv = tb.to_csv();
    assert!(tb_csv.contains("\"Cash, \"\"Main\"\"\""));
    assert!(tb_csv.contains("TOTAL,,,1600.00,1600.00"));

    let pnl = build_profit_and_loss_report(start, as_of, Currency::USD, raw.clone()).unwrap();
    assert_eq!(
        pnl.total_revenue,
        Money::from_minor_units(50000, Currency::USD)
    );
    assert_eq!(
        pnl.total_expenses,
        Money::from_minor_units(30000, Currency::USD)
    );
    assert_eq!(
        pnl.net_income,
        Money::from_minor_units(20000, Currency::USD)
    );

    let bs = build_balance_sheet_report(as_of, Currency::USD, raw).unwrap();
    assert!(bs.is_balanced);
    assert_eq!(
        bs.total_assets,
        Money::from_minor_units(130000, Currency::USD)
    );
    assert_eq!(
        bs.total_liabilities,
        Money::from_minor_units(10000, Currency::USD)
    );
    assert_eq!(
        bs.current_earnings,
        Money::from_minor_units(20000, Currency::USD)
    );
    assert_eq!(
        bs.total_equity,
        Money::from_minor_units(120000, Currency::USD)
    );
    assert_eq!(
        bs.total_liabilities_and_equity,
        Money::from_minor_units(130000, Currency::USD)
    );
    assert!(bs.to_csv().contains("Total Assets,,,1300.00"));
    assert_eq!(csv_escape("plain"), "plain");
}
