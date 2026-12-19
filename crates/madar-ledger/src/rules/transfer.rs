//! `transfer`: stock moved between locations (table B #6).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, minor, net, push_signed, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransferMove {
    /// The location the movement is at.
    pub branch_id: Uuid,
    /// `transfer_out` (value < 0) or `transfer_in` (value > 0).
    pub movement_type: String,
    pub value: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub source_branch_id: Uuid,
    pub destination_branch_id: Uuid,
    pub moves: Vec<TransferMove>,
    pub is_final: bool,
    #[serde(default)]
    pub loss_branch_id: Option<Uuid>,
}

/// Each move: Inventory (that location) takes the sign of the value, goods in
/// transit (no branch) the opposite, so `transfer_out` is Cr Inventory / Dr
/// GoodsInTransit and `transfer_in` Dr Inventory / Cr GoodsInTransit. Lines
/// are netted per (role, location). When `is_final` the value left in transit
/// (GIT debits − credits) goes to TransferDifferences (branch = loss branch,
/// else the destination): a residual > 0 (lost) is Dr TransferDifferences / Cr
/// GIT, a residual < 0 (over-received) is Dr GIT / Cr TransferDifferences.
/// A GIT that nets to zero disappears.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let mut out = Vec::new();
    for m in &i.moves {
        let v = minor(m.value)?;
        let loc = Some(m.branch_id);
        push_signed(
            &mut out,
            Role::Inventory,
            &id_ref(m.branch_id),
            Side::Debit,
            v,
            loc,
            None,
            None,
        )?;
        push_signed(
            &mut out,
            Role::GoodsInTransit,
            "",
            Side::Credit,
            v,
            None,
            None,
            None,
        )?;
    }
    let mut out = net(out)?;
    if i.is_final {
        // GIT lines are signed debit-positive: Σ debits − Σ credits.
        let mut residual = 0i64;
        for l in out.iter().filter(|l| l.role == Role::GoodsInTransit) {
            residual = match l.side {
                Side::Debit => super::add(residual, l.amount)?,
                Side::Credit => super::sub(residual, l.amount)?,
            };
        }
        let at = Some(i.loss_branch_id.unwrap_or(i.destination_branch_id));
        push_signed(
            &mut out,
            Role::TransferDifferences,
            "",
            Side::Debit,
            residual,
            at,
            None,
            None,
        )?;
        push_signed(
            &mut out,
            Role::GoodsInTransit,
            "",
            Side::Credit,
            residual,
            None,
            None,
            None,
        )?;
        out = net(out)?;
    }
    Ok(out)
}
