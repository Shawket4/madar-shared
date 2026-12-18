//! Loyalty rules both sides run.
//!
//! v1 holds the reward COVER only: what one reward takes off a line. Which
//! picks a sale may redeem (the server's `redeem::plan`, the till's
//! `loyalty.rs`) is still decided on each side.

#[allow(
    clippy::unwrap_used,
    reason = "fixture code: a literal that fails to parse is a bug in this file"
)]
pub mod vectors;

/// Minor units a reward takes off one line: whole units at the price the line
/// was charged per unit, modifiers included, never more than the line itself.
///
/// Moved from MadarRust `loyalty::redeem::covered_minor`. madar-core's
/// `loyalty::covered_minor(line_total, qty, units)` is this with
/// `charged_per_unit = line_total / qty`. Pinned by
/// `vectors/loyalty_reward_vectors.json`.
///
/// Exact for every input: a product past i64 saturates, and a saturated
/// product is more than any line, so the cover is the line (the right
/// answer). It used to wrap, e.g. `(2^62, 100, 2)` gave `i64::MIN`.
pub fn covered_minor(charged_per_unit: i64, line_subtotal: i64, units: i64) -> i64 {
    charged_per_unit
        .max(0)
        .saturating_mul(units.max(0))
        .min(line_subtotal.max(0))
}
