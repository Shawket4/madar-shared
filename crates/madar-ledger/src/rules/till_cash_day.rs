//! `till_cash_day`: one branch-day of till cash movements (table B #10).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{id_ref, net, push_signed, R};
use crate::{Role, RoleLine, Side};

/// One cash movement. `amount` is signed as stored (pay_in > 0; pay_out and
/// safe_drop < 0); a correction is the negation of the corrected row and
/// carries that row's kind, payout type and advance flag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashMove {
    /// `pay_in`, `pay_out` or `safe_drop`.
    pub kind: String,
    #[serde(default)]
    pub payout_type: Option<String>,
    #[serde(default)]
    pub advance: bool,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    pub moves: Vec<CashMove>,
}

/// TillCash (ref = branch id) takes the sign of the amount (> 0 debit); the
/// contra is PayIn (`pay_in`), Payout (ref = payout type or "unspecified") or
/// EmployeeAdvances (an advance) for `pay_out`, SafeCash (ref = branch id) for
/// `safe_drop`, on the opposite side. Netted per (role, ref).
/// A movement of any other kind refuses the day (`UnknownKind`): it waits on
/// the not-posted list rather than posting the drawer without it.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let b = Some(i.branch_id);
    let loc = id_ref(i.branch_id);
    let mut out = Vec::new();
    for m in &i.moves {
        let contra = match m.kind.as_str() {
            "pay_in" => (Role::PayIn, String::new()),
            "pay_out" if m.advance => (Role::EmployeeAdvances, String::new()),
            "pay_out" => {
                let t = m
                    .payout_type
                    .as_deref()
                    .filter(|t| !t.is_empty())
                    .unwrap_or("unspecified");
                (Role::Payout, t.to_string())
            }
            "safe_drop" => (Role::SafeCash, loc.clone()),
            other => {
                return Err(crate::PostError::UnknownKind {
                    kind: other.to_string(),
                })
            }
        };
        push_signed(
            &mut out,
            Role::TillCash,
            &loc,
            Side::Debit,
            m.amount,
            b,
            None,
            None,
        )?;
        push_signed(
            &mut out,
            contra.0,
            &contra.1,
            Side::Credit,
            m.amount,
            b,
            None,
            None,
        )?;
    }
    net(out)
}
