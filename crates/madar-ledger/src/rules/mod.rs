//! One pure function per source type (contract table B): the source's figures
//! in, role lines out, balanced by construction. Written by task L2.
//!
//! Conventions shared by every rule:
//! - amounts are `i64` piastres; exact decimals are rounded ONCE with
//!   [`crate::to_minor`] (half away from zero), `Overflow` when they do not fit;
//! - all arithmetic is checked, `Overflow` on failure;
//! - a line has `amount > 0` (a zero is never emitted); a signed value becomes
//!   a debit or a credit by its sign;
//! - one side of every rule is computed as a remainder, so the lines balance
//!   by construction.

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{PostError, Role, RoleLine, Side};

pub mod pos_day;
pub mod production;
pub mod purchase;
pub mod purchase_return;
pub mod stock_day;
pub mod stock_valuation;
pub mod stocktake;
pub mod supplier_doc;
pub mod supplier_payment;
pub mod till_cash_day;
pub mod till_close;
pub mod transfer;
pub mod vectors;

pub(crate) type R<T> = Result<T, PostError>;

/// An exact value rounded to whole piastres (half away from zero).
pub(crate) fn minor(v: Decimal) -> R<i64> {
    crate::to_minor(v).ok_or(PostError::Overflow)
}

pub(crate) fn add(a: i64, b: i64) -> R<i64> {
    a.checked_add(b).ok_or(PostError::Overflow)
}

pub(crate) fn sub(a: i64, b: i64) -> R<i64> {
    a.checked_sub(b).ok_or(PostError::Overflow)
}

pub(crate) fn neg(a: i64) -> R<i64> {
    a.checked_neg().ok_or(PostError::Overflow)
}

pub(crate) fn flip(s: Side) -> Side {
    match s {
        Side::Debit => Side::Credit,
        Side::Credit => Side::Debit,
    }
}

/// The debit-positive signed amount of a line.
fn signed_of(l: &RoleLine) -> R<i64> {
    match l.side {
        Side::Debit => Ok(l.amount),
        Side::Credit => neg(l.amount),
    }
}

/// Push a line for a signed value: `v > 0` goes on `positive_side`, `v < 0`
/// on the opposite side with `|v|`; zero pushes nothing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_signed(
    out: &mut Vec<RoleLine>,
    role: Role,
    ref_: &str,
    positive_side: Side,
    v: i64,
    branch_id: Option<Uuid>,
    supplier_id: Option<Uuid>,
    label: Option<&str>,
) -> R<()> {
    if v == 0 {
        return Ok(());
    }
    let (side, amount) = if v > 0 {
        (positive_side, v)
    } else {
        (flip(positive_side), neg(v)?)
    };
    out.push(RoleLine {
        role,
        ref_: ref_.to_string(),
        side,
        amount,
        branch_id,
        supplier_id,
        label: label.map(str::to_string),
    });
    Ok(())
}

/// Σ debits − Σ credits of `lines`.
pub(crate) fn imbalance(lines: &[RoleLine]) -> R<i64> {
    let mut acc = 0i64;
    for l in lines {
        acc = add(acc, signed_of(l)?)?;
    }
    Ok(acc)
}

/// Append a line on `role` that makes `lines` balance (a credit when the
/// debits are larger, a debit when the credits are).
pub(crate) fn balance_with(
    lines: &mut Vec<RoleLine>,
    role: Role,
    branch_id: Option<Uuid>,
    label: Option<&str>,
) -> R<()> {
    let d = imbalance(lines)?;
    // d > 0: debits exceed credits -> a credit of d (positive side Credit).
    push_signed(lines, role, "", Side::Credit, d, branch_id, None, label)
}

/// Net lines per `(role, ref, branch, supplier, label)`: debits and credits of
/// one key collapse into one line on the net side; a key that nets to zero
/// disappears. The output order is the key order (deterministic).
pub(crate) fn net(lines: Vec<RoleLine>) -> R<Vec<RoleLine>> {
    type Key = (Role, String, Option<Uuid>, Option<Uuid>, Option<String>);
    let mut m: BTreeMap<Key, i64> = BTreeMap::new();
    for l in lines {
        let s = signed_of(&l)?;
        let key = (l.role, l.ref_, l.branch_id, l.supplier_id, l.label);
        let e = m.entry(key).or_insert(0);
        *e = add(*e, s)?;
    }
    let mut out = Vec::new();
    for ((role, ref_, branch_id, supplier_id, label), v) in m {
        push_signed(
            &mut out,
            role,
            &ref_,
            Side::Debit,
            v,
            branch_id,
            supplier_id,
            label.as_deref(),
        )?;
    }
    Ok(out)
}

/// The lowercase hyphenated id text used as the `ref` of location-keyed roles.
pub(crate) fn id_ref(id: Uuid) -> String {
    id.to_string()
}
