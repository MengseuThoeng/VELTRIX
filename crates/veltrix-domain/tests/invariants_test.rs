use chrono::NaiveDate;
use rust_decimal::Decimal;
use uuid::Uuid;
use veltrix_domain::{
    default_chart_of_accounts, generate_fiscal_year_periods, Account, AccountType, Company,
    EntryStatus, JournalEntry, NormalBalance, PeriodStatus, ReportingBasis, TaxMode,
};
use veltrix_shared::{Currency, Money, VeltrixError};

#[test]
fn test_balanced_journal_entry_succeeds() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let cash_id = accounts.iter().find(|a| a.code == "1000").unwrap().id;
    let equity_id = accounts.iter().find(|a| a.code == "3000").unwrap().id;

    let entry = JournalEntry::new_draft(
        company_id,
        "JE-2026-0001".to_string(),
        NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
        Currency::USD,
        "Initial owner investment".to_string(),
        vec![
            (
                cash_id,
                Decimal::new(100000, 2),
                Decimal::ZERO,
                Some("Cash".into()),
            ),
            (
                equity_id,
                Decimal::ZERO,
                Decimal::new(100000, 2),
                Some("Equity".into()),
            ),
        ],
    )
    .unwrap();

    assert!(entry.validate_double_entry().is_ok());
    assert!(entry.validate_for_posting(&accounts, &periods).is_ok());
}

#[test]
fn test_unbalanced_journal_entry_fails() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let entry = JournalEntry::new_draft(
        company_id,
        "JE-2026-0002".to_string(),
        NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
        Currency::USD,
        "Unbalanced entry".to_string(),
        vec![
            (accounts[0].id, Decimal::new(100000, 2), Decimal::ZERO, None),
            (accounts[1].id, Decimal::ZERO, Decimal::new(90000, 2), None),
        ],
    )
    .unwrap();

    assert!(matches!(
        entry.validate_double_entry(),
        Err(VeltrixError::AccountingInvariant(_))
    ));
    assert!(matches!(
        entry.validate_for_posting(&accounts, &periods),
        Err(VeltrixError::AccountingInvariant(_))
    ));
}

#[test]
fn test_single_line_entry_fails() {
    let company_id = Uuid::new_v4();
    let entry = JournalEntry::new_draft(
        company_id,
        "JE-2026-0003".to_string(),
        NaiveDate::from_ymd_opt(2026, 5, 10).unwrap(),
        Currency::USD,
        "Single line".to_string(),
        vec![(Uuid::new_v4(), Decimal::new(100, 2), Decimal::ZERO, None)],
    )
    .unwrap();

    assert!(matches!(
        entry.validate_double_entry(),
        Err(VeltrixError::AccountingInvariant(_))
    ));
}

#[test]
fn test_posting_rejects_inactive_or_unknown_accounts_and_closed_periods() {
    let company_id = Uuid::new_v4();
    let mut accounts = default_chart_of_accounts(company_id);
    let mut periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    let active_acct = accounts[0].id;
    accounts[1].is_active = false;
    let inactive_acct = accounts[1].id;

    // Reject inactive account
    let entry_inactive = JournalEntry::new_draft(
        company_id,
        "JE-2026-0004".to_string(),
        NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        Currency::USD,
        "Inactive account test".to_string(),
        vec![
            (active_acct, Decimal::new(5000, 2), Decimal::ZERO, None),
            (inactive_acct, Decimal::ZERO, Decimal::new(5000, 2), None),
        ],
    )
    .unwrap();
    assert!(matches!(
        entry_inactive.validate_for_posting(&accounts, &periods),
        Err(VeltrixError::Validation(_))
    ));

    // Reject unknown account
    let entry_unknown = JournalEntry::new_draft(
        company_id,
        "JE-2026-0005".to_string(),
        NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        Currency::USD,
        "Unknown account test".to_string(),
        vec![
            (active_acct, Decimal::new(5000, 2), Decimal::ZERO, None),
            (Uuid::new_v4(), Decimal::ZERO, Decimal::new(5000, 2), None),
        ],
    )
    .unwrap();
    assert!(matches!(
        entry_unknown.validate_for_posting(&accounts, &periods),
        Err(VeltrixError::Validation(_))
    ));

    // Reactivate account & close January period -> reject posting into closed period
    accounts[1].is_active = true;
    periods[0].close().unwrap();

    let entry_closed_period = JournalEntry::new_draft(
        company_id,
        "JE-2026-0006".to_string(),
        NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        Currency::USD,
        "Closed period test".to_string(),
        vec![
            (active_acct, Decimal::new(5000, 2), Decimal::ZERO, None),
            (accounts[1].id, Decimal::ZERO, Decimal::new(5000, 2), None),
        ],
    )
    .unwrap();
    assert!(matches!(
        entry_closed_period.validate_for_posting(&accounts, &periods),
        Err(VeltrixError::LockedPeriod(_))
    ));
}

#[test]
fn test_rounding_and_reversal_traceability() {
    let company_id = Uuid::new_v4();
    let accounts = default_chart_of_accounts(company_id);
    let mut periods = generate_fiscal_year_periods(company_id, 2026, 1).unwrap();

    // 10.005 rounds to 10.01 per USD central rule
    let mut entry = JournalEntry::new_draft(
        company_id,
        "JE-2026-0007".to_string(),
        NaiveDate::from_ymd_opt(2026, 2, 10).unwrap(),
        Currency::USD,
        "Rounded service fee".to_string(),
        vec![
            (accounts[0].id, Decimal::new(10005, 3), Decimal::ZERO, None),
            (accounts[7].id, Decimal::ZERO, Decimal::new(1001, 2), None),
        ],
    )
    .unwrap();

    // Draft cannot be reversed
    assert!(matches!(
        entry.build_reversal(
            "JE-2026-0008".into(),
            NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
            &accounts,
            &periods,
        ),
        Err(VeltrixError::InvalidStateTransition(_))
    ));

    // Mark posted and build reversal in March
    entry.validate_for_posting(&accounts, &periods).unwrap();
    entry.status = EntryStatus::Posted;

    // Close February; reversal in March (Open) still works even though original period is closed
    periods[1].close().unwrap();

    let reversal = entry
        .build_reversal(
            "JE-2026-0008".to_string(),
            NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
            &accounts,
            &periods,
        )
        .expect("Reversal in open period should succeed");

    assert_eq!(reversal.status, EntryStatus::Posted);
    assert_eq!(reversal.reversal_of_id, Some(entry.id));
    assert_eq!(reversal.lines[0].credit.amount, Decimal::new(1001, 2));
    assert_eq!(reversal.lines[1].debit.amount, Decimal::new(1001, 2));

    // Reversing into a closed period fails
    assert!(matches!(
        entry.build_reversal(
            "JE-2026-0009".to_string(),
            NaiveDate::from_ymd_opt(2026, 2, 20).unwrap(),
            &accounts,
            &periods,
        ),
        Err(VeltrixError::LockedPeriod(_))
    ));
}

#[test]
fn test_money_addition_and_currency_safety() {
    let m1 = Money::new(Decimal::new(1550, 2), Currency::USD);
    let m2 = Money::new(Decimal::new(450, 2), Currency::USD);
    let sum = m1.add(&m2).expect("Addition should succeed");

    assert_eq!(sum.amount, Decimal::new(2000, 2));

    let m_khr = Money::new(Decimal::new(10000, 0), Currency::KHR);
    let err = m1.add(&m_khr);
    assert!(matches!(err, Err(VeltrixError::CurrencyMismatch { .. })));
}

#[test]
fn test_company_validation_and_defaults() {
    let err = Company::new(
        "   ".to_string(),
        None,
        Currency::USD,
        1,
        ReportingBasis::Accrual,
        TaxMode::Exclusive,
        true,
    );
    assert!(matches!(err, Err(VeltrixError::Validation(_))));

    let valid = Company::new(
        "Acme Corp".to_string(),
        Some("Acme Holdings LLC".to_string()),
        Currency::KHR,
        4,
        ReportingBasis::Accrual,
        TaxMode::Exclusive,
        true,
    )
    .expect("Valid company should succeed");

    assert_eq!(valid.name, "Acme Corp");
    assert_eq!(valid.base_currency, Currency::KHR);
    assert_eq!(valid.fiscal_year_start_month, 4);
}

#[test]
fn test_accounts_and_normal_balances() {
    let company_id = Uuid::new_v4();
    let starter = default_chart_of_accounts(company_id);
    assert!(starter.len() >= 10);

    let cash = starter.iter().find(|a| a.code == "1000").unwrap();
    assert_eq!(cash.normal_balance(), NormalBalance::Debit);

    let revenue = starter.iter().find(|a| a.code == "4000").unwrap();
    assert_eq!(revenue.normal_balance(), NormalBalance::Credit);

    let bad_acct = Account::new(
        company_id,
        "".to_string(),
        "Test".to_string(),
        AccountType::Asset,
        None,
        false,
    );
    assert!(matches!(bad_acct, Err(VeltrixError::Validation(_))));
}

#[test]
fn test_fiscal_periods_generation_and_hard_lock() {
    let company_id = Uuid::new_v4();
    let mut periods = generate_fiscal_year_periods(company_id, 2026, 4).unwrap();
    assert_eq!(periods.len(), 12);
    assert_eq!(periods[0].name, "2026-04");
    assert_eq!(periods[11].name, "2027-03");

    periods[0].close().unwrap();
    assert_eq!(periods[0].status, PeriodStatus::Closed);
    assert!(matches!(
        periods[0].close(),
        Err(VeltrixError::InvalidStateTransition(_))
    ));
}
