//! The three-way match of a bill line against its order and receipt.
//!
//! Quantities are compared in thousandths ([`crate::milli`]) so float noise
//! never raises a warning. Prices are exact decimals: an `f64` is read as the
//! decimal it prints as (`Decimal::from_f64`, as Postgres reads a float into
//! `numeric`), the variance in basis points is
//! `round_half_away((bill - base) / base x 10000)` and the amount is
//! `round_half_away((bill - base) x line_qty)`, both SIGNED (a dearer bill is
//! positive). A price warning is raised when `|diff_bp| > tolerance_bp`.
//! Warnings never block by themselves; whether they need an approver is the
//! organization's setting.

use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::{BillControl, MatchWarning, PriceAgainst};
use crate::{from_milli, milli};

/// What is billed on a PO line: the bill quantities (every non-cancelled
/// bill, drafts included) less the debit-note quantities.
pub fn qty_billed(bill_qtys: &[f64], debit_note_qtys: &[f64]) -> f64 {
    let bills: i64 = bill_qtys.iter().map(|q| milli(*q)).sum();
    let notes: i64 = debit_note_qtys.iter().map(|q| milli(*q)).sum();
    from_milli(bills - notes)
}

/// What is left to bill on a PO line: under `received` control
/// `received - returned - billed`, under `ordered` control `ordered - billed`.
/// May be negative (billed more than the base).
pub fn qty_to_bill(
    control: BillControl,
    ordered: f64,
    received: f64,
    returned: f64,
    billed: f64,
) -> f64 {
    from_milli(base_milli(control, ordered, received, returned) - milli(billed))
}

fn base_milli(control: BillControl, ordered: f64, received: f64, returned: f64) -> i64 {
    match control {
        BillControl::Received => milli(received) - milli(returned),
        BillControl::Ordered => milli(ordered),
    }
}

/// One bill line's match inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchInput {
    pub control: BillControl,
    pub tolerance_bp: i32,
    pub ordered_qty: f64,
    pub received_qty: f64,
    pub returned_qty: f64,
    /// Billed on the PO line including this line (net of debit notes).
    pub billed_qty_incl_this: f64,
    /// This bill line's quantity (prices the amount of a price warning).
    pub line_qty: f64,
    pub bill_unit_price: f64,
    pub po_unit_price: f64,
    /// The receipt's price, when there is one.
    pub receipt_unit_price: Option<f64>,
}

/// The warnings of one bill line: quantity over the base, then price against
/// the order, then price against the receipt.
pub fn match_line(input: &MatchInput) -> Vec<MatchWarning> {
    let mut out = Vec::new();
    let base = base_milli(
        input.control,
        input.ordered_qty,
        input.received_qty,
        input.returned_qty,
    );
    let billed = milli(input.billed_qty_incl_this);
    if billed > base {
        out.push(MatchWarning::QtyOver {
            base: input.control,
            billed_qty: from_milli(billed),
            base_qty: from_milli(base),
            over_qty: from_milli(billed - base),
        });
    }
    let against = [
        (PriceAgainst::Order, Some(input.po_unit_price)),
        (PriceAgainst::Receipt, input.receipt_unit_price),
    ];
    for (which, base_price) in against {
        if let Some(base_price) = base_price {
            if let Some(w) = price_warning(
                which,
                input.bill_unit_price,
                base_price,
                input.line_qty,
                input.tolerance_bp,
            ) {
                out.push(w);
            }
        }
    }
    out
}

/// A price warning when the bill price differs from `base_price` by more than
/// `tolerance_bp`; none when the base is not positive (nothing to compare).
pub fn price_warning(
    against: PriceAgainst,
    bill_price: f64,
    base_price: f64,
    line_qty: f64,
    tolerance_bp: i32,
) -> Option<MatchWarning> {
    let bill = Decimal::from_f64(bill_price)?;
    let base = Decimal::from_f64(base_price)?;
    if base <= Decimal::ZERO {
        return None;
    }
    let diff = bill.checked_sub(base)?;
    let bp = diff
        .checked_mul(Decimal::from(10_000))?
        .checked_div(base)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i32()?;
    if i64::from(bp).abs() <= i64::from(tolerance_bp) {
        return None;
    }
    let amount = diff
        .checked_mul(Decimal::from_f64(line_qty)?)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()?;
    Some(MatchWarning::PriceOff {
        against,
        diff_bp: bp,
        tolerance_bp,
        amount,
    })
}

/// The duplicate-number warning. Finding the other bill is a lookup the
/// server makes (same supplier, same `supplier_number`, another posted or
/// reversed bill).
pub fn duplicate_number(other_doc_id: Uuid, other_ref: &str) -> MatchWarning {
    MatchWarning::duplicate_number(other_doc_id, other_ref)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> MatchInput {
        MatchInput {
            control: BillControl::Received,
            tolerance_bp: 200,
            ordered_qty: 14.0,
            received_qty: 14.0,
            returned_qty: 0.0,
            billed_qty_incl_this: 14.0,
            line_qty: 14.0,
            bill_unit_price: 154_000.0,
            po_unit_price: 150_000.0,
            receipt_unit_price: Some(150_000.0),
        }
    }

    #[test]
    fn dearer_than_order_and_receipt() {
        let got = match_line(&input());
        assert_eq!(
            got,
            vec![
                MatchWarning::PriceOff {
                    against: PriceAgainst::Order,
                    diff_bp: 267,
                    tolerance_bp: 200,
                    amount: 56_000
                },
                MatchWarning::PriceOff {
                    against: PriceAgainst::Receipt,
                    diff_bp: 267,
                    tolerance_bp: 200,
                    amount: 56_000
                },
            ]
        );
    }

    #[test]
    fn within_tolerance_is_quiet() {
        let mut i = input();
        i.bill_unit_price = 151_000.0;
        assert!(match_line(&i).is_empty());
    }

    #[test]
    fn cheaper_is_negative() {
        let mut i = input();
        i.bill_unit_price = 100_000.0;
        i.receipt_unit_price = None;
        let got = match_line(&i);
        assert_eq!(
            got,
            vec![MatchWarning::PriceOff {
                against: PriceAgainst::Order,
                diff_bp: -3333,
                tolerance_bp: 200,
                amount: -700_000
            }]
        );
    }

    #[test]
    fn qty_over_by_control() {
        let mut i = input();
        i.bill_unit_price = 150_000.0;
        i.ordered_qty = 10.0;
        i.received_qty = 8.0;
        i.billed_qty_incl_this = 10.0;
        i.line_qty = 10.0;
        assert_eq!(
            match_line(&i),
            vec![MatchWarning::QtyOver {
                base: BillControl::Received,
                billed_qty: 10.0,
                base_qty: 8.0,
                over_qty: 2.0
            }]
        );
        i.control = BillControl::Ordered;
        assert!(match_line(&i).is_empty());
    }

    #[test]
    fn billed_and_to_bill() {
        assert_eq!(qty_billed(&[8.0, 2.0], &[1.5]), 8.5);
        assert_eq!(qty_to_bill(BillControl::Received, 10.0, 8.0, 1.0, 2.0), 5.0);
        assert_eq!(
            qty_to_bill(BillControl::Ordered, 10.0, 8.0, 1.0, 12.0),
            -2.0
        );
    }
}
