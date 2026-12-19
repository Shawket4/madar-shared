//! `stock_valuation`: the true-up of a branch's inventory to its valuation
//! (table B #12).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, push_signed, sub, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    /// The stock valuation at the end of the day (piastres).
    pub valuation: i64,
    /// The ledger's inventory balance for the branch at that instant.
    pub ledger_balance: i64,
}

/// d = valuation − ledger balance: d > 0 Dr Inventory / Cr StockValuationDiff,
/// d < 0 the mirror, 0 empty.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let d = sub(i.valuation, i.ledger_balance)?;
    let b = Some(i.branch_id);
    let mut out = Vec::new();
    push_signed(
        &mut out,
        Role::Inventory,
        &id_ref(i.branch_id),
        Side::Debit,
        d,
        b,
        None,
        None,
    )?;
    push_signed(
        &mut out,
        Role::StockValuationDiff,
        "",
        Side::Credit,
        d,
        b,
        None,
        None,
    )?;
    Ok(out)
}
