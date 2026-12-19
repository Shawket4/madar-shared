//! `stocktake`: a finalized stock count (table B #5).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, minor, push_signed, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    /// Σ `stock_count` values (signed).
    pub value: Decimal,
}

/// v > 0: Dr Inventory / Cr StockCountDiff; v < 0: the mirror.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let v = minor(i.value)?;
    let b = Some(i.branch_id);
    let mut out = Vec::new();
    push_signed(
        &mut out,
        Role::Inventory,
        &id_ref(i.branch_id),
        Side::Debit,
        v,
        b,
        None,
        None,
    )?;
    push_signed(
        &mut out,
        Role::StockCountDiff,
        "",
        Side::Credit,
        v,
        b,
        None,
        None,
    )?;
    Ok(out)
}
