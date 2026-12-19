//! # madar-ledger
//!
//! The double-entry posting rules of Madar's accounting module (Release D3), in
//! ONE copy. Design and contract: `~/work/sweep/fixes/d-accounting.md`
//! (sections A–F).
//!
//! - [`types`]: accounts, roles, lines, the mapping and what posting refuses;
//! - [`rules`]: one pure function per source type, from the source's figures
//!   to role lines that balance by construction;
//! - [`mapping`]: role lines → account lines through the org's mapping;
//! - [`delta`]: netting, the delta between the target and what is posted, the
//!   balance check;
//! - [`digest`]: the input fingerprint the poster compares;
//! - [`ids`]: the day streams' source ids;
//! - [`template`]: the chart-of-accounts template and its default mapping;
//! - [`report`]: trial balance, profit and loss and balance sheet roll-up;
//! - [`api`]: the request and response bodies of the `/accounting` endpoints;
//! - [`vectors`]: the vector files.
//!
//! Money is `i64` piastres; quantities and costs are exact decimals; values
//! are rounded once, half away from zero ([`to_minor`]). Nothing here reads a
//! clock or does I/O.
#![forbid(unsafe_code)]

pub mod api;
pub mod delta;
pub mod digest;
pub mod ids;
pub mod mapping;
pub mod report;
pub mod rules;
pub mod template;
pub mod types;
pub mod vectors;

pub use types::*;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};

/// An exact value in piastres rounded to whole piastres, half away from zero
/// (the one rounding rule). `None` when it does not fit an `i64`.
pub fn to_minor(value: Decimal) -> Option<i64> {
    value
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
}
