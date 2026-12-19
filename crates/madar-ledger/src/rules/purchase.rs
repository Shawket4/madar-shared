//! `purchase`: the goods a purchase order received (table B #3).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, minor, push_signed, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    /// Σ `purchase_in` values.
    pub value: Decimal,
}

/// Dr Inventory (branch) / Cr Grni (supplier, branch); a negative value
/// mirrors.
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
        Role::Grni,
        "",
        Side::Credit,
        v,
        b,
        i.supplier_id,
        None,
    )?;
    Ok(out)
}
