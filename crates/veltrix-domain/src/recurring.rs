use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use veltrix_shared::VeltrixError;

/// How often a recurring template generates a new draft document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFrequency {
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
}

impl RecurrenceFrequency {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Quarterly => "quarterly",
            Self::Yearly => "yearly",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, VeltrixError> {
        match raw {
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            "quarterly" => Ok(Self::Quarterly),
            "yearly" => Ok(Self::Yearly),
            other => Err(VeltrixError::Validation(format!(
                "Unknown recurrence frequency '{other}'"
            ))),
        }
    }

    /// The date of the next occurrence after `date`.
    ///
    /// Month-based schedules clamp to the last day of shorter months
    /// (31 Jan + 1 month = 28/29 Feb).
    pub fn next_after(&self, date: NaiveDate) -> NaiveDate {
        match self {
            Self::Weekly => date + Duration::days(7),
            Self::Monthly => add_months(date, 1),
            Self::Quarterly => add_months(date, 3),
            Self::Yearly => add_months(date, 12),
        }
    }
}

fn add_months(date: NaiveDate, months: u32) -> NaiveDate {
    let total = date.year() * 12 + (date.month0() as i32) + months as i32;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    let mut day = date.day();
    loop {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
            return d;
        }
        day -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn weekly_adds_seven_days() {
        assert_eq!(
            RecurrenceFrequency::Weekly.next_after(d(2026, 12, 28)),
            d(2027, 1, 4)
        );
    }

    #[test]
    fn monthly_clamps_to_month_end() {
        assert_eq!(
            RecurrenceFrequency::Monthly.next_after(d(2026, 1, 31)),
            d(2026, 2, 28)
        );
        assert_eq!(
            RecurrenceFrequency::Monthly.next_after(d(2028, 1, 31)),
            d(2028, 2, 29)
        );
    }

    #[test]
    fn monthly_rolls_over_year() {
        assert_eq!(
            RecurrenceFrequency::Monthly.next_after(d(2026, 12, 15)),
            d(2027, 1, 15)
        );
    }

    #[test]
    fn quarterly_and_yearly() {
        assert_eq!(
            RecurrenceFrequency::Quarterly.next_after(d(2026, 11, 30)),
            d(2027, 2, 28)
        );
        assert_eq!(
            RecurrenceFrequency::Yearly.next_after(d(2028, 2, 29)),
            d(2029, 2, 28)
        );
    }

    #[test]
    fn parse_round_trip_and_reject_unknown() {
        for f in [
            RecurrenceFrequency::Weekly,
            RecurrenceFrequency::Monthly,
            RecurrenceFrequency::Quarterly,
            RecurrenceFrequency::Yearly,
        ] {
            assert_eq!(RecurrenceFrequency::parse(f.as_str()).unwrap(), f);
        }
        assert!(RecurrenceFrequency::parse("daily").is_err());
    }
}
