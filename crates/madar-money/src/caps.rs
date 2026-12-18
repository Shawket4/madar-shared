//! The largest price, quantity and stored figure a sale may carry.
//!
//! One copy of the limits, so the server, the till and the dashboards refuse
//! the same values (owner decision, 2026-12-12, sweep M2):
//!
//! - [`UNIT_PRICE_MAX`]: 1,000,000.00 EGP for one unit of anything (a menu
//!   price, a size, an override, an add-on, an optional field, a modifier
//!   option, a combo's price or surcharge, a deal's price, a delivery fee, a
//!   reward's value). Real prices sit three orders of magnitude lower.
//! - [`LINE_QTY_MAX`]: 10,000 units on one sale line.
//! - [`ADDON_QTY_MAX`]: 99 of one add-on per unit (the public ordering limit).
//! - [`STORED_MAX`]: the most one money cell holds (the server's `integer`
//!   columns). Not a policy: a figure past it cannot be recorded at all.
//!
//! A value over a cap is refused where a person is typing it (the dashboard,
//! a live sale, the till's cart). A sale a till already rang is never refused
//! for a cap: the server books it and flags it for the owner. Only a figure
//! past [`STORED_MAX`] is refused there, because it cannot be stored.

use serde::Serialize;

/// 1,000,000.00 EGP, in piastres.
pub const UNIT_PRICE_MAX: i64 = 100_000_000;
/// Units on one sale line.
pub const LINE_QTY_MAX: i64 = 10_000;
/// Units of one add-on per unit of its line.
pub const ADDON_QTY_MAX: i64 = 99;
/// The largest figure one money cell holds: 21,474,836.47 EGP.
pub const STORED_MAX: i64 = i32::MAX as i64;

/// A value past its limit: which field, what it was, and the most it may be.
/// The server's `AMOUNT_OUT_OF_RANGE` refusal carries these as its `vars`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OverCap {
    pub field: &'static str,
    pub value: i64,
    pub max: i64,
}

fn at_most(field: &'static str, value: i64, max: i64) -> Result<(), OverCap> {
    if value > max {
        Err(OverCap { field, value, max })
    } else {
        Ok(())
    }
}

/// A price of one unit (`field` names it for the refusal). Negative prices
/// are not this check's business: each caller already refuses them.
pub fn unit_price(field: &'static str, piastres: i64) -> Result<(), OverCap> {
    at_most(field, piastres, UNIT_PRICE_MAX)
}

/// The quantity of one sale line.
pub fn line_qty(field: &'static str, units: i64) -> Result<(), OverCap> {
    at_most(field, units, LINE_QTY_MAX)
}

/// The quantity of one add-on per unit of its line.
pub fn addon_qty(field: &'static str, units: i64) -> Result<(), OverCap> {
    at_most(field, units, ADDON_QTY_MAX)
}

/// A money figure as one stored cell: the figure itself when it fits, else
/// the refusal. Below zero is checked against `i32::MIN` the same way (the
/// cells are signed; the callers refuse negative figures on their own).
pub fn stored(field: &'static str, piastres: i64) -> Result<i32, OverCap> {
    i32::try_from(piastres).map_err(|_| OverCap {
        field,
        value: piastres,
        max: if piastres < 0 {
            i64::from(i32::MIN)
        } else {
            STORED_MAX
        },
    })
}

/// A figure an old till may read (v0.19-v0.26 decode 32-bit money): within
/// `i32::MIN..=STORED_MAX`, returned WIDE for a BIGINT column. Same refusal as [`stored`].
pub fn till_range(field: &'static str, piastres: i64) -> Result<i64, OverCap> {
    stored(field, piastres).map(i64::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cap_takes_its_limit_and_refuses_one_more() {
        assert_eq!(unit_price("price", UNIT_PRICE_MAX), Ok(()));
        assert_eq!(
            unit_price("price", UNIT_PRICE_MAX + 1),
            Err(OverCap {
                field: "price",
                value: UNIT_PRICE_MAX + 1,
                max: UNIT_PRICE_MAX
            })
        );
        assert_eq!(line_qty("quantity", LINE_QTY_MAX), Ok(()));
        assert!(line_qty("quantity", LINE_QTY_MAX + 1).is_err());
        assert_eq!(addon_qty("quantity", ADDON_QTY_MAX), Ok(()));
        assert!(addon_qty("quantity", ADDON_QTY_MAX + 1).is_err());
        // Zero and negatives are the callers' own checks, not a cap.
        assert_eq!(unit_price("price", 0), Ok(()));
        assert_eq!(line_qty("quantity", -3), Ok(()));
    }

    #[test]
    fn a_stored_figure_fits_an_integer_cell_or_is_refused() {
        assert_eq!(stored("total", 0), Ok(0));
        assert_eq!(stored("total", STORED_MAX), Ok(i32::MAX));
        assert_eq!(
            stored("total", STORED_MAX + 1),
            Err(OverCap {
                field: "total",
                value: STORED_MAX + 1,
                max: STORED_MAX
            })
        );
        assert_eq!(stored("total", i64::from(i32::MIN)), Ok(i32::MIN));
        assert_eq!(
            stored("total", i64::from(i32::MIN) - 1).map_err(|e| e.max),
            Err(i64::from(i32::MIN))
        );
    }

    #[test]
    fn a_till_range_figure_is_returned_wide_with_the_same_refusal() {
        assert_eq!(till_range("total", 0), Ok(0));
        assert_eq!(till_range("total", STORED_MAX), Ok(i64::from(i32::MAX)));
        assert_eq!(
            till_range("total", STORED_MAX + 1),
            Err(OverCap {
                field: "total",
                value: STORED_MAX + 1,
                max: STORED_MAX
            })
        );
        assert_eq!(
            till_range("total", i64::from(i32::MIN)),
            Ok(i64::from(i32::MIN))
        );
        assert_eq!(
            till_range("total", i64::from(i32::MIN) - 1).map_err(|e| e.max),
            Err(i64::from(i32::MIN))
        );
    }

    #[test]
    fn the_limits_are_the_owners() {
        // 1,000,000.00 EGP / 10,000 / 99 (owner, 2026-12-12) and an int4 cell.
        assert_eq!(UNIT_PRICE_MAX, 1_000_000 * 100);
        assert_eq!(LINE_QTY_MAX, 10_000);
        assert_eq!(ADDON_QTY_MAX, 99);
        assert_eq!(STORED_MAX, 2_147_483_647);
        // 21 units of the dearest thing still fit one stored line.
        const { assert!(UNIT_PRICE_MAX * 21 <= STORED_MAX) };
    }
}
