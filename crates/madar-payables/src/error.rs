//! What the payables arithmetic refuses.

use std::fmt;

/// An error from the payables math.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayablesError {
    /// An amount overflowed `i64` piastres.
    Overflow,
    /// A payment-term line is malformed (the message says how).
    BadTerm(String),
}

impl fmt::Display for PayablesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PayablesError::Overflow => f.write_str("amount overflow"),
            PayablesError::BadTerm(why) => write!(f, "bad payment term: {why}"),
        }
    }
}

impl std::error::Error for PayablesError {}
