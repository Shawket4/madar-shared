//! `till_close`: the cash discrepancy of a closed till (table B #11).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, push_signed, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    /// declared − system; `None` when nothing was declared.
    #[serde(default)]
    pub discrepancy: Option<i64>,
}

/// Over (> 0): Dr TillCash / Cr CashOverShort; short (< 0): the mirror;
/// `None` or 0: empty.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let d = i.discrepancy.unwrap_or(0);
    let b = Some(i.branch_id);
    let mut out = Vec::new();
    push_signed(
        &mut out,
        Role::TillCash,
        &id_ref(i.branch_id),
        Side::Debit,
        d,
        b,
        None,
        None,
    )?;
    push_signed(
        &mut out,
        Role::CashOverShort,
        "",
        Side::Credit,
        d,
        b,
        None,
        None,
    )?;
    Ok(out)
}
