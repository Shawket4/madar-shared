//! `production_order`: a factory production order (table B #7).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, minor, push_signed, sub, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    /// Σ |consumed values|, net of a void.
    pub consumed: Decimal,
    /// Output value, net of a void.
    pub output: Decimal,
    /// Extra cost in piastres (0 when voided).
    pub extra_cost: i64,
    pub voided: bool,
}

/// Cr Inventory C ("consumed"), Dr Inventory O ("output"), Cr
/// ProductionOverhead X, and the remainder R = O − C − X on
/// ProductionVariance (R > 0 credit, R < 0 debit). The two inventory lines
/// are NOT netted. A voided order has an empty target (the poster reverses).
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    if i.voided {
        return Ok(Vec::new());
    }
    let c = minor(i.consumed)?;
    let o = minor(i.output)?;
    let x = i.extra_cost;
    let b = Some(i.branch_id);
    let inv = id_ref(i.branch_id);
    let mut out = Vec::new();
    push_signed(
        &mut out,
        Role::Inventory,
        &inv,
        Side::Credit,
        c,
        b,
        None,
        Some("consumed"),
    )?;
    push_signed(
        &mut out,
        Role::Inventory,
        &inv,
        Side::Debit,
        o,
        b,
        None,
        Some("output"),
    )?;
    push_signed(
        &mut out,
        Role::ProductionOverhead,
        "",
        Side::Credit,
        x,
        b,
        None,
        None,
    )?;
    let r = sub(sub(o, c)?, x)?;
    push_signed(
        &mut out,
        Role::ProductionVariance,
        "",
        Side::Credit,
        r,
        b,
        None,
        None,
    )?;
    Ok(out)
}
