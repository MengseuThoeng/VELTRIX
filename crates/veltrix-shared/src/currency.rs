use crate::errors::VeltrixError;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Currency {
    USD,
    EUR,
    GBP,
    KHR,
    CAD,
    AUD,
}

impl Currency {
    pub const ALL: [Currency; 6] = [
        Currency::USD,
        Currency::EUR,
        Currency::GBP,
        Currency::KHR,
        Currency::CAD,
        Currency::AUD,
    ];

    pub const fn code(&self) -> &'static str {
        match self {
            Self::USD => "USD",
            Self::EUR => "EUR",
            Self::GBP => "GBP",
            Self::KHR => "KHR",
            Self::CAD => "CAD",
            Self::AUD => "AUD",
        }
    }

    pub const fn symbol(&self) -> &'static str {
        match self {
            Self::USD => "$",
            Self::EUR => "€",
            Self::GBP => "£",
            Self::KHR => "៛",
            Self::CAD => "CA$",
            Self::AUD => "A$",
        }
    }

    /// Authoritative decimal precision for the currency (e.g., KHR = 0, USD = 2).
    pub const fn default_precision(&self) -> u32 {
        match self {
            Self::KHR => 0,
            _ => 2,
        }
    }

    pub fn from_code(code: &str) -> Result<Self, VeltrixError> {
        match code.trim().to_uppercase().as_str() {
            "USD" => Ok(Self::USD),
            "EUR" => Ok(Self::EUR),
            "GBP" => Ok(Self::GBP),
            "KHR" => Ok(Self::KHR),
            "CAD" => Ok(Self::CAD),
            "AUD" => Ok(Self::AUD),
            other => Err(VeltrixError::Validation(format!(
                "Unsupported currency code: {other}"
            ))),
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
