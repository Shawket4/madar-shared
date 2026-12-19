//! `supplier_payment`: a payables payment (table B #9).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, push_signed, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Draft,
    Posted,
    Reversed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub status: PaymentStatus,
    /// `till_cash`, `safe_cash`, `bank_transfer`, `instapay`, `cheque`, `wallet`.
    pub method: String,
    pub amount: i64,
    pub supplier_id: Uuid,
    #[serde(default)]
    pub branch_id: Option<Uuid>,
}

/// posted: Dr Ap (supplier) / Cr TillCash (ref = branch id) for `till_cash`,
/// else Cr PayMethod (ref = method). Every line carries the payment's branch.
/// reversed / draft / cancelled: empty (the poster reverses a reversed one).
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    if i.status != PaymentStatus::Posted {
        return Ok(Vec::new());
    }
    let b = i.branch_id;
    let mut out = Vec::new();
    push_signed(&mut out, Role::Ap, "", Side::Debit, i.amount, b, Some(i.supplier_id), None)?;
    if i.method == "till_cash" {
        let r = b.map(id_ref).unwrap_or_default();
        push_signed(&mut out, Role::TillCash, &r, Side::Credit, i.amount, b, None, None)?;
    } else {
        push_signed(&mut out, Role::PayMethod, &i.method, Side::Credit, i.amount, b, None, None)?;
    }
    Ok(out)
}
