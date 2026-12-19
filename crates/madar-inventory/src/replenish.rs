//! Replenishment arithmetic: how much to move or buy once stock is low.
//!
//! Two functions share one low-stock rule (`par_min > 0 && on_hand <= par_min`,
//! the low-stock report's rule):
//!
//! - [`suggest`]: how much a warehouse should send a branch
//!   (WAREHOUSE_DESIGN.md §6). The branch needs enough to reach `par_max` (or
//!   `par_min` when no max is set), less what is already coming: in transit to
//!   it, and open requests or drafts addressed to it. The warehouse offers what
//!   it has that no open draft has claimed yet. The suggestion is the smaller of
//!   the two. Nothing is sent automatically; a person turns suggestions into a
//!   draft and dispatches it.
//! - [`supplier_reorder`]: how much to buy from a supplier (RELEASE-D §4.9). It
//!   nets what is already on order (drafts included) and on the way, so a second
//!   press of "Reorder" never orders the same thing again, then rounds up to
//!   whole packs.
//!
//! Everything is whole thousandths (milli), as in [`suggest`].

use serde::{Deserialize, Serialize};

use crate::{from_milli, milli};

/// One ingredient, one branch, one warehouse. All in the base stock unit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "ReplenishInput")
)]
pub struct Input {
    pub on_hand: f64,
    pub par_min: f64,
    pub par_max: Option<f64>,
    /// Σ `qty_sent` of `dispatched` transfers to this branch.
    pub in_transit: f64,
    /// Σ line quantities of `requested`/`draft` transfers to this branch.
    pub open_inbound: f64,
    /// The warehouse's on hand.
    pub warehouse_on_hand: f64,
    /// Σ line quantities of the warehouse's `draft` transfers to anyone.
    pub warehouse_drafted_out: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "ReplenishSuggestion")
)]
pub struct Suggestion {
    /// What the branch is short of after what is already coming.
    pub need: f64,
    /// What the warehouse can still promise.
    pub available: f64,
    /// `min(need, available)`.
    pub suggested: f64,
}

pub fn suggest(i: &Input) -> Suggestion {
    let on_hand = milli(i.on_hand);
    let par_min = milli(i.par_min);
    let need = if par_min > 0 && on_hand <= par_min {
        let target = i.par_max.map(milli).unwrap_or(par_min).max(par_min);
        (target - on_hand - milli(i.in_transit) - milli(i.open_inbound)).max(0)
    } else {
        0
    };
    let available = (milli(i.warehouse_on_hand) - milli(i.warehouse_drafted_out)).max(0);
    Suggestion {
        need: from_milli(need),
        available: from_milli(available),
        suggested: from_milli(need.min(available)),
    }
}

/// One ingredient at one location, for a supplier reorder. All quantities are
/// in the ingredient's base stock unit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "SupplierReorderInput")
)]
pub struct SupplierReorderInput {
    pub on_hand: f64,
    pub par_min: f64,
    pub par_max: Option<f64>,
    /// Σ open quantity of this location's purchase orders that are not
    /// received or cancelled (drafts included).
    pub on_order: f64,
    /// Σ still-on-the-way quantity of dispatched transfers to this location.
    pub in_transit: f64,
    /// Base units per pack; `None` or `<= 0` means no pack rounding.
    pub pack_size: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "SupplierReorder")
)]
pub struct SupplierReorder {
    /// `par_min > 0 && on_hand <= par_min`: the low-stock rule.
    pub low: bool,
    /// `low && suggested == 0`: what is on order or on the way already covers it.
    pub covered: bool,
    /// When `on_hand + on_order + in_transit <= par_min`: the shortfall to the
    /// target (`par_max`, else `par_min`), never negative; otherwise 0.
    pub need: f64,
    /// `need` rounded UP to whole packs (no pack: `need`).
    pub suggested: f64,
    /// `suggested / pack_size` when a pack is set (0 when nothing is needed).
    pub packs: Option<f64>,
}

/// How much to order from a supplier (RELEASE-D §4.9).
pub fn supplier_reorder(i: &SupplierReorderInput) -> SupplierReorder {
    let on_hand = milli(i.on_hand);
    let par_min = milli(i.par_min);
    let low = par_min > 0 && on_hand <= par_min;
    let position = on_hand + milli(i.on_order).max(0) + milli(i.in_transit).max(0);
    let target = i.par_max.map(milli).unwrap_or(par_min).max(par_min);
    let need = if low && position <= par_min {
        (target - position).max(0)
    } else {
        0
    };
    let pack_m = i.pack_size.map(milli).filter(|p| *p > 0);
    let suggested = match pack_m {
        Some(p) if need > 0 => (need + p - 1) / p * p,
        _ => need,
    };
    SupplierReorder {
        low,
        covered: low && suggested == 0,
        need: from_milli(need),
        suggested: from_milli(suggested),
        packs: pack_m.map(|p| suggested as f64 / p as f64),
    }
}

/// Hand-computed cases for [`supplier_reorder`], pinned by `reorder_vectors`.
pub const REORDER_VECTORS: &str = include_str!("../vectors/reorder_vectors.json");

#[cfg(test)]
mod tests {
    use super::*;

    fn input(on_hand: f64, par_min: f64, par_max: Option<f64>, wh: f64) -> Input {
        Input {
            on_hand,
            par_min,
            par_max,
            in_transit: 0.0,
            open_inbound: 0.0,
            warehouse_on_hand: wh,
            warehouse_drafted_out: 0.0,
        }
    }

    #[test]
    fn fills_to_max_capped_by_the_warehouse() {
        assert_eq!(suggest(&input(2.0, 5.0, Some(20.0), 100.0)).suggested, 18.0);
        assert_eq!(suggest(&input(2.0, 5.0, Some(20.0), 7.5)).suggested, 7.5);
        assert_eq!(suggest(&input(2.0, 5.0, None, 100.0)).suggested, 3.0);
    }

    #[test]
    fn above_par_or_no_par_needs_nothing() {
        assert_eq!(suggest(&input(6.0, 5.0, Some(20.0), 100.0)).need, 0.0);
        assert_eq!(suggest(&input(-3.0, 0.0, Some(20.0), 100.0)).need, 0.0);
    }

    #[test]
    fn what_is_coming_counts() {
        let mut i = input(2.0, 5.0, Some(20.0), 100.0);
        i.in_transit = 10.0;
        i.open_inbound = 5.0;
        assert_eq!(suggest(&i).suggested, 3.0);
        i.warehouse_drafted_out = 99.0;
        assert_eq!(suggest(&i).suggested, 1.0);
    }

    fn reorder(
        on_hand: f64,
        par_min: f64,
        par_max: Option<f64>,
        on_order: f64,
        in_transit: f64,
        pack_size: Option<f64>,
    ) -> SupplierReorder {
        supplier_reorder(&SupplierReorderInput {
            on_hand,
            par_min,
            par_max,
            on_order,
            in_transit,
            pack_size,
        })
    }

    #[test]
    fn reorder_nets_what_is_on_order() {
        let r = reorder(100.0, 150.0, Some(600.0), 500.0, 0.0, Some(50.0));
        assert!(r.low && r.covered);
        assert_eq!((r.need, r.suggested, r.packs), (0.0, 0.0, Some(0.0)));
        let r = reorder(100.0, 150.0, Some(600.0), 0.0, 0.0, Some(50.0));
        assert!(r.low && !r.covered);
        assert_eq!((r.need, r.suggested, r.packs), (500.0, 500.0, Some(10.0)));
    }

    #[test]
    fn reorder_rounds_up_to_whole_packs() {
        let r = reorder(20.0, 100.0, Some(450.0), 0.0, 0.0, Some(50.0));
        assert_eq!((r.need, r.suggested, r.packs), (430.0, 450.0, Some(9.0)));
        let r = reorder(20.0, 100.0, Some(450.0), 0.0, 0.0, None);
        assert_eq!((r.suggested, r.packs), (430.0, None));
        let r = reorder(20.0, 100.0, Some(450.0), 0.0, 0.0, Some(0.0));
        assert_eq!((r.suggested, r.packs), (430.0, None));
    }

    #[test]
    fn reorder_never_when_not_low() {
        assert!(!reorder(151.0, 150.0, Some(600.0), 0.0, 0.0, None).low);
        assert_eq!(
            reorder(151.0, 150.0, Some(600.0), 0.0, 0.0, None).suggested,
            0.0
        );
        let r = reorder(0.0, 0.0, Some(600.0), 0.0, 0.0, None);
        assert!(!r.low && !r.covered && r.suggested == 0.0);
    }

    #[test]
    fn reorder_position_above_min_orders_nothing() {
        // 6 on hand, 24 min, 48 on the way: position 54 > min, covered.
        let r = reorder(6.0, 24.0, None, 0.0, 48.0, None);
        assert!(r.low && r.covered);
        // position exactly at min still tops up to the target.
        let r = reorder(6.0, 24.0, Some(30.0), 18.0, 0.0, None);
        assert_eq!(r.suggested, 6.0);
    }

    #[test]
    fn reorder_vectors() {
        #[derive(serde::Deserialize)]
        struct Case {
            name: String,
            input: SupplierReorderInput,
            out: SupplierReorder,
        }
        #[derive(serde::Deserialize)]
        struct File {
            cases: Vec<Case>,
        }
        let f: File = serde_json::from_str(REORDER_VECTORS).unwrap();
        assert!(f.cases.len() >= 12);
        for c in f.cases {
            assert_eq!(supplier_reorder(&c.input), c.out, "case {}", c.name);
        }
    }
}
