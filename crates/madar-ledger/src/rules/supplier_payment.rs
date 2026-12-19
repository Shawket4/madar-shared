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
    /// A reversed `till_cash` payment: `true` when the reversal put the cash
    /// back into the (still open) till (`reversal_cash_movement_id` set),
    /// `false` when the till had closed and no till movement was written.
    #[serde(default)]
    pub reversed_into_till: bool,
}

/// posted: Dr Ap (supplier) / Cr TillCash (ref = branch id) for `till_cash`,
/// else Cr PayMethod (ref = method). Every line carries the payment's branch.
/// draft / cancelled: empty. reversed: empty (the poster reverses it) EXCEPT a
/// `till_cash` payment reversed after its till closed: the cash did not go
/// back into a drawer, so the payment's net effect is that the till's cash
/// moved to the safe: Dr SafeCash (ref = branch id) / Cr TillCash (ref = branch
/// id) — the delta against the posted entry is then Dr SafeCash / Cr Ap.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let b = i.branch_id;
    if i.status == PaymentStatus::Reversed && i.method == "till_cash" && !i.reversed_into_till {
        let r = b.map(id_ref).unwrap_or_default();
        let mut out = Vec::new();
        push_signed(
            &mut out,
            Role::SafeCash,
            &r,
            Side::Debit,
            i.amount,
            b,
            None,
            Some("Reversed after the till closed"),
        )?;
        push_signed(
            &mut out,
            Role::TillCash,
            &r,
            Side::Credit,
            i.amount,
            b,
            None,
            Some("Reversed after the till closed"),
        )?;
        return Ok(out);
    }
    if i.status != PaymentStatus::Posted {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    push_signed(
        &mut out,
        Role::Ap,
        "",
        Side::Debit,
        i.amount,
        b,
        Some(i.supplier_id),
        None,
    )?;
    if i.method == "till_cash" {
        let r = b.map(id_ref).unwrap_or_default();
        push_signed(
            &mut out,
            Role::TillCash,
            &r,
            Side::Credit,
            i.amount,
            b,
            None,
            None,
        )?;
    } else {
        push_signed(
            &mut out,
            Role::PayMethod,
            &i.method,
            Side::Credit,
            i.amount,
            b,
            None,
            None,
        )?;
    }
    Ok(out)
}
