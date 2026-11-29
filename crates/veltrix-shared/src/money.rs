use crate::currency::Currency;
use crate::errors::VeltrixError;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Exact monetary amount with explicit currency. Never uses floating-point types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub amount: Decimal,
    pub currency: Currency,
}

impl Money {
    /// Creates a new Money value rounded to the currency's authoritative precision
    /// using standard Half-Away-From-Zero rounding.
    pub fn new(amount: Decimal, currency: Currency) -> Self {
        let rounded = amount.round_dp_with_strategy(
            currency.default_precision(),
            RoundingStrategy::MidpointAwayFromZero,
        );
        Self {
            amount: rounded,
            currency,
        }
    }

    pub fn zero(currency: Currency) -> Self {
        Self {
            amount: Decimal::ZERO.round_dp(currency.default_precision()),
            currency,
        }
    }

    /// Constructs Money from integer minor units (e.g., 1050 cents = $10.50 USD, 5000 = 5000 KHR).
    pub fn from_minor_units(minor_units: i64, currency: Currency) -> Self {
        let scale = currency.default_precision();
        Self {
            amount: Decimal::new(minor_units, scale),
            currency,
        }
    }

    /// Converts Money into integer minor units at the currency's precision.
    pub fn to_minor_units(&self) -> Result<i64, VeltrixError> {
        let scale = self.currency.default_precision();
        let multiplier = Decimal::from(10_i64.pow(scale));
        let scaled = self
            .amount
            .checked_mul(multiplier)
            .ok_or_else(|| VeltrixError::Validation("Monetary value overflow".to_string()))?;
        scaled
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_i64()
            .ok_or_else(|| VeltrixError::Validation("Monetary value out of i64 range".to_string()))
    }

    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.amount.is_sign_negative() && !self.amount.is_zero()
    }

    pub fn add(&self, other: &Self) -> Result<Self, VeltrixError> {
        if self.currency != other.currency {
            return Err(VeltrixError::CurrencyMismatch {
                expected: self.currency.code(),
                actual: other.currency.code(),
            });
        }
        let sum = self
            .amount
            .checked_add(other.amount)
            .ok_or_else(|| VeltrixError::Validation("Monetary addition overflow".to_string()))?;
        Ok(Self::new(sum, self.currency))
    }

    pub fn sub(&self, other: &Self) -> Result<Self, VeltrixError> {
        if self.currency != other.currency {
            return Err(VeltrixError::CurrencyMismatch {
                expected: self.currency.code(),
                actual: other.currency.code(),
            });
        }
        let diff = self
            .amount
            .checked_sub(other.amount)
            .ok_or_else(|| VeltrixError::Validation("Monetary subtraction overflow".to_string()))?;
        Ok(Self::new(diff, self.currency))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minor_units_precision() {
        let usd = Money::from_minor_units(12345, Currency::USD);
        assert_eq!(usd.amount, Decimal::new(12345, 2));
        assert_eq!(usd.to_minor_units().unwrap(), 12345);

        let khr = Money::from_minor_units(4100, Currency::KHR);
        assert_eq!(khr.amount, Decimal::new(4100, 0));
        assert_eq!(khr.to_minor_units().unwrap(), 4100);
    }

    #[test]
    fn test_rounding_rules() {
        let rounded_usd = Money::new(Decimal::new(10055, 3), Currency::USD); // 10.055 -> 10.06
        assert_eq!(rounded_usd.amount, Decimal::new(1006, 2));

        let rounded_khr = Money::new(Decimal::new(1005, 1), Currency::KHR); // 100.5 -> 101
        assert_eq!(rounded_khr.amount, Decimal::new(101, 0));
    }

    #[test]
    fn test_large_value_arithmetic() {
        let a = Money::from_minor_units(999_999_999_999, Currency::USD);
        let b = Money::from_minor_units(1, Currency::USD);
        let sum = a.add(&b).unwrap();
        assert_eq!(sum.to_minor_units().unwrap(), 1_000_000_000_000);
    }
}
