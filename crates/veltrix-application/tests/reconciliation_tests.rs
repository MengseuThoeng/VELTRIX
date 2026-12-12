use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use std::str::FromStr;
use veltrix_application::{
    AccountService, MaintenanceService, ReconciliationService, ReconciliationWorkspaceDto,
    StartReconciliationInput,
};
use veltrix_infrastructure::initialize_database;

async fn setup() -> (sqlx::SqlitePool, String) {
    let pool = initialize_database("sqlite::memory:").await.unwrap();
    MaintenanceService::seed_demo_company(&pool).await.unwrap();
    let bank = AccountService::list_accounts(&pool)
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.code == "1010")
        .unwrap()
        .id;
    (pool, bank)
}

fn start_input(bank: &str, ending: &str) -> StartReconciliationInput {
    StartReconciliationInput {
        account_id: bank.into(),
        statement_date: format!("{}-12-31", Utc::now().year()),
        ending_balance: ending.into(),
    }
}

fn total(ws: &ReconciliationWorkspaceDto) -> Decimal {
    ws.lines
        .iter()
        .map(|l| Decimal::from_str(&l.amount).unwrap())
        .sum()
}

#[tokio::test]
async fn reconcile_by_ticking_then_complete_is_immutable() {
    let (pool, bank) = setup().await;

    let ws = ReconciliationService::start(&pool, start_input(&bank, "1.00"))
        .await
        .unwrap();
    assert!(!ws.lines.is_empty());
    assert!(!ws.can_complete);
    let ending = total(&ws);
    // Only one in-progress reconciliation per account.
    assert!(
        ReconciliationService::start(&pool, start_input(&bank, "1.00"))
            .await
            .is_err()
    );
    ReconciliationService::discard(&pool, &ws.reconciliation.id)
        .await
        .unwrap();

    let ws = ReconciliationService::start(&pool, start_input(&bank, &ending.to_string()))
        .await
        .unwrap();
    let rec_id = ws.reconciliation.id.clone();
    // Nothing ticked: difference equals the whole balance.
    assert!(!ws.can_complete);
    assert!(ReconciliationService::complete(&pool, &rec_id)
        .await
        .is_err());

    let mut ws = ws;
    for line in ws.lines.clone() {
        ws = ReconciliationService::set_line_cleared(&pool, &rec_id, &line.journal_line_id, true)
            .await
            .unwrap();
    }
    assert!(ws.can_complete, "difference was {}", ws.difference);
    let done = ReconciliationService::complete(&pool, &rec_id)
        .await
        .unwrap();
    assert_eq!(done.reconciliation.status, "completed");

    // Immutable afterwards.
    let first = done.lines[0].journal_line_id.clone();
    assert!(
        ReconciliationService::set_line_cleared(&pool, &rec_id, &first, false)
            .await
            .is_err()
    );
    assert!(ReconciliationService::discard(&pool, &rec_id)
        .await
        .is_err());

    // A follow-up reconciliation starts from the reconciled balance with no open lines.
    let next = ReconciliationService::start(&pool, start_input(&bank, &ending.to_string()))
        .await
        .unwrap();
    assert!(next.lines.is_empty());
    assert_eq!(Decimal::from_str(&next.opening_balance).unwrap(), ending);
    assert!(next.can_complete);
}

#[tokio::test]
async fn csv_import_matches_ledger_and_reports_unmatched() {
    let (pool, bank) = setup().await;
    let probe = ReconciliationService::start(&pool, start_input(&bank, "0"))
        .await
        .unwrap();
    let ending = total(&probe);
    ReconciliationService::discard(&pool, &probe.reconciliation.id)
        .await
        .unwrap();

    let ws = ReconciliationService::start(&pool, start_input(&bank, &ending.to_string()))
        .await
        .unwrap();
    // Bank posts one day after the ledger date.
    let mut csv = String::from("Date,Description,Amount\n");
    for l in &ws.lines {
        let d = chrono::NaiveDate::parse_from_str(&l.entry_date, "%Y-%m-%d").unwrap()
            + chrono::Duration::days(1);
        csv.push_str(&format!("{d},{},{}\n", l.memo.replace(',', " "), l.amount));
    }
    csv.push_str(&format!("{}-06-01,Mystery,9999.99\n", Utc::now().year()));

    let result = ReconciliationService::import_csv(&pool, &ws.reconciliation.id, &csv)
        .await
        .unwrap();
    assert_eq!(result.matched, ws.lines.len());
    assert_eq!(result.unmatched.len(), 1);
    assert_eq!(result.unmatched[0].amount, "9999.99");
    assert!(result.workspace.can_complete);

    let bad = ReconciliationService::import_csv(
        &pool,
        &ws.reconciliation.id,
        "date,amount\n01/02/2026,1\n",
    )
    .await;
    assert!(bad.is_err());
}

#[tokio::test]
async fn only_asset_accounts_can_be_reconciled() {
    let (pool, _bank) = setup().await;
    let revenue = AccountService::list_accounts(&pool)
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.account_type == "revenue")
        .unwrap()
        .id;
    assert!(
        ReconciliationService::start(&pool, start_input(&revenue, "0"))
            .await
            .is_err()
    );
}
