//! `stock_day`: one branch-day of stock movements (table B #2).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, minor, net, push_signed, R};
use crate::{Role, RoleLine, Side};

/// Movements of one type (and waste reason) summed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoveGroup {
    pub movement_type: String,
    #[serde(default)]
    pub reason: Option<String>,
    /// Σ qty × cost, signed like the quantity (out < 0, in > 0).
    pub value: Decimal,
    #[serde(default)]
    pub cost_missing: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    pub groups: Vec<MoveGroup>,
}

/// The expense side of a movement type.
fn contra(g: &MoveGroup) -> Role {
    match g.movement_type.as_str() {
        "sale" | "void_restock" | "refund_restock" => Role::Cogs,
        "waste" if g.reason.as_deref() == Some("staff_meal") => Role::StaffMeals,
        "waste" => Role::Waste,
        // adjustment_*, seed, import, anything unknown
        _ => Role::StockCountDiff,
    }
}

/// Inventory takes the sign of the value (v > 0 debit), the contra role the
/// opposite; everything is netted per role at the end.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let b = Some(i.branch_id);
    let inv = id_ref(i.branch_id);
    let mut out = Vec::new();
    for g in &i.groups {
        let v = minor(g.value)?;
        push_signed(
            &mut out,
            Role::Inventory,
            &inv,
            Side::Debit,
            v,
            b,
            None,
            None,
        )?;
        push_signed(&mut out, contra(g), "", Side::Credit, v, b, None, None)?;
    }
    net(out)
}
