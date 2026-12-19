//! # madar-payables
//!
//! Supplier payables rules the backend (MadarRust `payables/`) and the
//! dashboards must agree on, in ONE copy (Release D):
//!
//! - [`terms`]: a payment term and a total become frozen installments (the
//!   last line takes the remainder, so they sum to the total exactly);
//! - [`allocate`]: how paid money is set against open installments (oldest
//!   due first), the manual-allocation check and a bill's pay state;
//! - [`matching`]: the three-way match of a bill line against its order and
//!   receipt (quantity billed, quantity left to bill, quantity and price
//!   warnings);
//! - [`aging`]: as-of residuals and the aging buckets;
//! - [`statement`]: a supplier statement's running balance, and the due
//!   schedule's weekly groups;
//! - [`api`]: the request and response bodies of the payables endpoints
//!   (OpenAPI schemas behind the `utoipa` feature);
//! - [`error`]: what the arithmetic refuses.
//!
//! Money is `i64` piastres with checked arithmetic. Quantities are JSON
//! numbers compared in whole thousandths ([`milli`]); unit prices are exact
//! decimals. Nothing here reads a clock or does I/O. Pinned by
//! `vectors/payables_vectors.json` (hand-computed from the Delta Mills worked
//! example).

pub mod aging;
pub mod allocate;
pub mod api;
pub mod error;
pub mod matching;
pub mod statement;
pub mod terms;
pub mod vectors;

pub use error::PayablesError;

use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::{Decimal, RoundingStrategy};

/// A quantity read as the decimal it prints as and rounded to 3 dp half away
/// from zero, as the `numeric(12,3)` column stores it (non-finite reads 0).
pub fn quantity_dec(q: f64) -> Decimal {
    Decimal::from_f64(q)
        .unwrap_or(Decimal::ZERO)
        .round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero)
}

/// A quantity in whole thousandths (the `numeric(12,3)` grain), so float
/// noise never decides a warning. NaN or out of range reads 0.
pub fn milli(q: f64) -> i64 {
    quantity_dec(q)
        .checked_mul(Decimal::ONE_THOUSAND)
        .and_then(|m| m.to_i64())
        .unwrap_or(0)
}

/// Back from thousandths to a quantity.
pub fn from_milli(m: i64) -> f64 {
    Decimal::new(m, 3).to_f64().unwrap_or(0.0)
}
