//! Bank reconciliation rules that need no database: bank-statement CSV
//! parsing and ledger-line matching.
//!
//! Reconciliation only *marks* existing posted ledger lines as cleared. It
//! never creates or changes accounting entries.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::str::FromStr;
use veltrix_shared::{Currency, Money, VeltrixError};

/// Maximum distance (days) between a bank row date and a ledger date for an
/// automatic match.
pub const MATCH_TOLERANCE_DAYS: i64 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankStatementRow {
    /// 1-based line number in the source file (header counted).
    pub source_line: usize,
    pub date: NaiveDate,
    pub description: String,
    /// Signed minor units: deposits positive, withdrawals negative.
    pub amount_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerCandidate {
    pub id: String,
    pub date: NaiveDate,
    /// Signed minor units from the bank account's perspective (debit − credit).
    pub amount_minor: i64,
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

fn parse_amount(raw: &str, currency: Currency) -> Result<Option<i64>, VeltrixError> {
    let mut s: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && !"$€£៛".contains(*c))
        .collect();
    if s.is_empty() {
        return Ok(None);
    }
    let mut negative = false;
    if s.starts_with('(') && s.ends_with(')') {
        negative = true;
        s = s[1..s.len() - 1].to_string();
    }
    let mut value = Decimal::from_str(&s)
        .map_err(|_| VeltrixError::Validation(format!("Invalid amount '{raw}'")))?;
    if negative {
        value = -value;
    }
    Money::new(value, currency).to_minor_units().map(Some)
}

fn find_column(header: &[String], names: &[&str]) -> Option<usize> {
    header
        .iter()
        .position(|h| names.contains(&h.trim().to_lowercase().as_str()))
}

/// Parses a bank statement CSV.
///
/// Required: a header row with a `date` column (ISO `YYYY-MM-DD` only, because
/// `DD/MM` vs `MM/DD` cannot be told apart safely) and either one signed
/// `amount` column or separate `debit`/`withdrawal` and `credit`/`deposit`
/// columns. `description`/`memo`/`details` is optional.
pub fn parse_bank_csv(
    text: &str,
    currency: Currency,
) -> Result<Vec<BankStatementRow>, VeltrixError> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    let (_, header_line) = lines
        .next()
        .ok_or_else(|| VeltrixError::Validation("The CSV file is empty".into()))?;
    let header = split_csv_line(header_line);

    let date_col = find_column(&header, &["date", "transaction date", "posting date"])
        .ok_or_else(|| VeltrixError::Validation("CSV needs a 'Date' column".into()))?;
    let desc_col = find_column(
        &header,
        &["description", "memo", "details", "payee", "narrative"],
    );
    let amount_col = find_column(&header, &["amount"]);
    let debit_col = find_column(&header, &["debit", "withdrawal", "withdrawals", "paid out"]);
    let credit_col = find_column(&header, &["credit", "deposit", "deposits", "paid in"]);
    if amount_col.is_none() && (debit_col.is_none() || credit_col.is_none()) {
        return Err(VeltrixError::Validation(
            "CSV needs an 'Amount' column, or both 'Debit' and 'Credit' columns".into(),
        ));
    }

    let mut rows = Vec::new();
    for (idx, line) in lines {
        let fields = split_csv_line(line);
        let line_no = idx + 1;
        let get = |col: usize| fields.get(col).map(String::as_str).unwrap_or("");

        let date_raw = get(date_col);
        let date = NaiveDate::parse_from_str(date_raw, "%Y-%m-%d").map_err(|_| {
            VeltrixError::Validation(format!(
                "Line {line_no}: date '{date_raw}' must be formatted YYYY-MM-DD"
            ))
        })?;

        let amount_minor = if let Some(col) = amount_col {
            parse_amount(get(col), currency)
                .map_err(|e| VeltrixError::Validation(format!("Line {line_no}: {e}")))?
        } else {
            let debit = parse_amount(get(debit_col.unwrap_or(0)), currency)
                .map_err(|e| VeltrixError::Validation(format!("Line {line_no}: {e}")))?
                .unwrap_or(0);
            let credit = parse_amount(get(credit_col.unwrap_or(0)), currency)
                .map_err(|e| VeltrixError::Validation(format!("Line {line_no}: {e}")))?
                .unwrap_or(0);
            // Money out of the bank (debit/withdrawal column) is negative.
            Some(credit.abs() - debit.abs())
        }
        .ok_or_else(|| VeltrixError::Validation(format!("Line {line_no}: amount is missing")))?;

        rows.push(BankStatementRow {
            source_line: line_no,
            date,
            description: desc_col.map(|c| get(c).to_string()).unwrap_or_default(),
            amount_minor,
        });
    }
    Ok(rows)
}

/// Greedily pairs bank rows with ledger candidates of the exact same amount
/// within [`MATCH_TOLERANCE_DAYS`]. Each candidate is used at most once and
/// the closest date wins (earlier ledger date on ties). Returns, for each row,
/// the matched candidate id.
pub fn match_rows(
    rows: &[BankStatementRow],
    candidates: &[LedgerCandidate],
) -> Vec<Option<String>> {
    let mut used = vec![false; candidates.len()];
    rows.iter()
        .map(|row| {
            let best = candidates
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    !used[*i]
                        && c.amount_minor == row.amount_minor
                        && (c.date - row.date).num_days().abs() <= MATCH_TOLERANCE_DAYS
                })
                .min_by_key(|(_, c)| ((c.date - row.date).num_days().abs(), c.date))
                .map(|(i, _)| i);
            best.map(|i| {
                used[i] = true;
                candidates[i].id.clone()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn parses_signed_amount_csv_with_quotes_and_bom() {
        let csv = "\u{feff}Date,Description,Amount\n2026-01-05,\"ACME, Inc\",\"1,200.50\"\n2026-01-06,Fee,(15.00)\n";
        let rows = parse_bank_csv(csv, Currency::USD).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].description, "ACME, Inc");
        assert_eq!(rows[0].amount_minor, 120_050);
        assert_eq!(rows[1].amount_minor, -1_500);
    }

    #[test]
    fn parses_debit_credit_columns() {
        let csv =
            "Date,Details,Withdrawal,Deposit\n2026-02-01,Rent,300.00,\n2026-02-02,Sale,,45.10\n";
        let rows = parse_bank_csv(csv, Currency::USD).unwrap();
        assert_eq!(rows[0].amount_minor, -30_000);
        assert_eq!(rows[1].amount_minor, 4_510);
    }

    #[test]
    fn khr_has_no_minor_units() {
        let rows = parse_bank_csv("date,amount\n2026-01-01,40000\n", Currency::KHR).unwrap();
        assert_eq!(rows[0].amount_minor, 40_000);
    }

    #[test]
    fn rejects_ambiguous_dates_and_missing_columns() {
        assert!(parse_bank_csv("date,amount\n05/01/2026,1.00\n", Currency::USD).is_err());
        assert!(parse_bank_csv("date,memo\n2026-01-01,x\n", Currency::USD).is_err());
        assert!(parse_bank_csv("", Currency::USD).is_err());
        assert!(parse_bank_csv("date,amount\n2026-01-01,abc\n", Currency::USD).is_err());
    }

    #[test]
    fn matching_uses_closest_date_and_each_candidate_once() {
        let rows = vec![
            BankStatementRow {
                source_line: 2,
                date: d(2026, 1, 10),
                description: "a".into(),
                amount_minor: 1_000,
            },
            BankStatementRow {
                source_line: 3,
                date: d(2026, 1, 10),
                description: "b".into(),
                amount_minor: 1_000,
            },
            BankStatementRow {
                source_line: 4,
                date: d(2026, 1, 10),
                description: "c".into(),
                amount_minor: 1_000,
            },
            BankStatementRow {
                source_line: 5,
                date: d(2026, 1, 10),
                description: "d".into(),
                amount_minor: 999,
            },
        ];
        let cands = vec![
            LedgerCandidate {
                id: "far".into(),
                date: d(2026, 1, 13),
                amount_minor: 1_000,
            },
            LedgerCandidate {
                id: "near".into(),
                date: d(2026, 1, 11),
                amount_minor: 1_000,
            },
            LedgerCandidate {
                id: "toofar".into(),
                date: d(2026, 1, 20),
                amount_minor: 1_000,
            },
        ];
        let m = match_rows(&rows, &cands);
        assert_eq!(m[0].as_deref(), Some("near"));
        assert_eq!(m[1].as_deref(), Some("far"));
        assert_eq!(m[2], None);
        assert_eq!(m[3], None);
    }
}
