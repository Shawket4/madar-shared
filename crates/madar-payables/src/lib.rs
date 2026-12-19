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

/// A quantity in whole thousandths (the `numeric(12,3)` grain), so float
/// noise never decides a warning. Half away from zero; NaN reads 0.
#[allow(
    clippy::cast_possible_truncation,
    reason = "`as` saturates (NaN reads 0); a numeric(12,3) quantity is far inside i64 in thousandths"
)]
pub fn milli(q: f64) -> i64 {
    (q * 1000.0).round() as i64
}

/// Back from thousandths to a quantity.
#[allow(
    clippy::cast_precision_loss,
    reason = "a numeric(12,3) quantity in thousandths is far inside 2^53"
)]
pub fn from_milli(m: i64) -> f64 {
    m as f64 / 1000.0
}
