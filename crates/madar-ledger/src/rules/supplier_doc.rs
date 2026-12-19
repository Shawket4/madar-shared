//! `supplier_doc`: a payables bill, debit note or opening balance (table B #8).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{add, balance_with, flip, push_signed, sub, R};
use crate::{Role, RoleLine, Side};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    Bill,
    DebitNote,
    Opening,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocStatus {
    Draft,
    Posted,
    Reversed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocLine {
    /// A stock line (linked to a PO or receipt line) vs an expense line.
    pub stock: bool,
    #[serde(default)]
    pub expense_category: Option<String>,
    pub subtotal: i64,
    pub vat: i64,
    /// The receipt value of the billed quantity; `None` = the subtotal.
    #[serde(default)]
    pub receipt_value: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub kind: DocKind,
    pub status: DocStatus,
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    pub supplier_id: Uuid,
    pub total: i64,
    pub lines: Vec<DocLine>,
}

/// draft / cancelled: empty. posted / reversed (a reversal is a counter
/// document that posts itself; the original keeps its lines):
/// - bill: per stock line Dr Grni (supplier, branch) the receipt value (the
///   subtotal when unknown) and Ppv = subtotal − receipt value (Dr when > 0,
///   Cr when < 0); per expense line Dr Expense (ref = category or "")
///   subtotal; Dr VatInput Σ vat; Cr Ap (supplier) total; whatever is left to
///   balance goes to Rounding. Every line carries the document's branch
///   (including Ap: the AP gate sums all Ap lines regardless of branch).
/// - debit_note: the exact mirror of the bill.
/// - opening: total > 0 Cr Ap / Dr OpeningBalance; < 0 mirror; 0 empty.
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    if matches!(i.status, DocStatus::Draft | DocStatus::Cancelled) {
        return Ok(Vec::new());
    }
    let b = i.branch_id;
    let s = Some(i.supplier_id);
    let mut out = Vec::new();
    if i.kind == DocKind::Opening {
        push_signed(&mut out, Role::Ap, "", Side::Credit, i.total, b, s, None)?;
        push_signed(
            &mut out,
            Role::OpeningBalance,
            "",
            Side::Debit,
            i.total,
            b,
            None,
            None,
        )?;
        return Ok(out);
    }
    let mut vat = 0i64;
    for l in &i.lines {
        if l.stock {
            let rv = l.receipt_value.unwrap_or(l.subtotal);
            push_signed(&mut out, Role::Grni, "", Side::Debit, rv, b, s, None)?;
            push_signed(
                &mut out,
                Role::Ppv,
                "",
                Side::Debit,
                sub(l.subtotal, rv)?,
                b,
                None,
                None,
            )?;
        } else {
            let cat = l.expense_category.as_deref().unwrap_or("");
            push_signed(
                &mut out,
                Role::Expense,
                cat,
                Side::Debit,
                l.subtotal,
                b,
                None,
                None,
            )?;
        }
        vat = add(vat, l.vat)?;
    }
    push_signed(
        &mut out,
        Role::VatInput,
        "",
        Side::Debit,
        vat,
        b,
        None,
        None,
    )?;
    push_signed(&mut out, Role::Ap, "", Side::Credit, i.total, b, s, None)?;
    balance_with(&mut out, Role::Rounding, b, None)?;
    if i.kind == DocKind::DebitNote {
        for l in &mut out {
            l.side = flip(l.side);
        }
    }
    Ok(out)
}
