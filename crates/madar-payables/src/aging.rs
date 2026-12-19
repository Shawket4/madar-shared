//! Payables aging as of a date: what each installment still owes on that day,
//! bucketed by how overdue it was, and what is on account.
//!
//! Residuals are derived, never stored, and "as of D" means exactly what was
//! true on D: an installment counts when its bill is dated on or before D;
//! an allocation counts when it was made on or before D, not released by D
//! (`released_on` is `None` or after D) and its credit is dated on or before
//! D; a credit counts when dated on or before D and not voided by D. A credit
//! is a posted payment (`date` = `paid_on`, `void_on` = `reversed_on`), a debit
//! note or a negative opening balance (`date` = `doc_date`). What a counted
//! credit has not set against a bill is on account. Sums saturate at the
//! `i64` bounds (real amounts are nowhere near).

use madar_time::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::AgingBucket;

/// A posted bill's (or positive opening's) installment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgingInstallment {
    pub id: Uuid,
    pub supplier_id: Uuid,
    #[serde(with = "madar_time::ser::date")]
    pub doc_date: Date,
    #[serde(with = "madar_time::ser::date")]
    pub due_date: Date,
    pub amount: i64,
}

/// Money a supplier is owed against: a payment, a debit note or a negative
/// opening balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgingCredit {
    pub id: Uuid,
    pub supplier_id: Uuid,
    #[serde(with = "madar_time::ser::date")]
    pub date: Date,
    pub amount: i64,
    /// When it was voided (a reversed payment's `reversed_on`).
    #[serde(with = "madar_time::ser::date_opt", default)]
    pub void_on: Option<Date>,
}

/// Some of a credit set against an installment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgingAllocation {
    /// The credit's id.
    pub from: Uuid,
    pub to_installment: Uuid,
    pub amount: i64,
    #[serde(with = "madar_time::ser::date")]
    pub on: Date,
    #[serde(with = "madar_time::ser::date_opt", default)]
    pub released_on: Option<Date>,
}

/// An installment's residual on the as-of date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Residual {
    pub installment_id: Uuid,
    pub supplier_id: Uuid,
    #[serde(with = "madar_time::ser::date")]
    pub due_date: Date,
    pub residual: i64,
}

/// A credit's unallocated part on the as-of date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnAccount {
    pub credit_id: Uuid,
    pub supplier_id: Uuid,
    pub amount: i64,
}

/// One supplier's aging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplierAging {
    pub supplier_id: Uuid,
    pub not_due: i64,
    pub d1_30: i64,
    pub d31_60: i64,
    pub d61_90: i64,
    pub d90_plus: i64,
    pub on_account: i64,
    /// The buckets summed, less `on_account`.
    pub total: i64,
}

/// The aging buckets summed over suppliers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgingSums {
    pub not_due: i64,
    pub d1_30: i64,
    pub d31_60: i64,
    pub d61_90: i64,
    pub d90_plus: i64,
    pub on_account: i64,
    pub total: i64,
}

/// The bucket of an installment due on `due_date`, seen on `as_of`.
pub fn bucket(as_of: Date, due_date: Date) -> AgingBucket {
    match (as_of - due_date).whole_days() {
        i64::MIN..=0 => AgingBucket::NotDue,
        1..=30 => AgingBucket::D1_30,
        31..=60 => AgingBucket::D31_60,
        61..=90 => AgingBucket::D61_90,
        _ => AgingBucket::D90Plus,
    }
}

/// Every counted installment's open residual (> 0) and every counted
/// credit's on-account part (> 0), as of `as_of`.
pub fn residuals_as_of(
    as_of: Date,
    installments: &[AgingInstallment],
    credits: &[AgingCredit],
    allocations: &[AgingAllocation],
) -> (Vec<Residual>, Vec<OnAccount>) {
    let credit_counts = |c: &AgingCredit| c.date <= as_of && c.void_on.is_none_or(|v| v > as_of);
    let counted_credits: Vec<&AgingCredit> = credits.iter().filter(|c| credit_counts(c)).collect();
    let counted: Vec<&AgingAllocation> = allocations
        .iter()
        .filter(|a| {
            a.on <= as_of
                && a.released_on.is_none_or(|r| r > as_of)
                && credits.iter().any(|c| c.id == a.from && c.date <= as_of)
        })
        .collect();

    let residuals = installments
        .iter()
        .filter(|i| i.doc_date <= as_of)
        .filter_map(|i| {
            let settled = counted
                .iter()
                .filter(|a| a.to_installment == i.id)
                .fold(0_i64, |s, a| s.saturating_add(a.amount));
            let residual = i.amount.saturating_sub(settled);
            (residual > 0).then_some(Residual {
                installment_id: i.id,
                supplier_id: i.supplier_id,
                due_date: i.due_date,
                residual,
            })
        })
        .collect();

    let on_account = counted_credits
        .iter()
        .filter_map(|c| {
            let used = counted
                .iter()
                .filter(|a| a.from == c.id)
                .fold(0_i64, |s, a| s.saturating_add(a.amount));
            let left = c.amount.saturating_sub(used);
            (left > 0).then_some(OnAccount {
                credit_id: c.id,
                supplier_id: c.supplier_id,
                amount: left,
            })
        })
        .collect();
    (residuals, on_account)
}

/// The aging of every supplier with anything open as of `as_of`, in supplier
/// id order (the server sorts by name for display).
pub fn aging(
    as_of: Date,
    installments: &[AgingInstallment],
    credits: &[AgingCredit],
    allocations: &[AgingAllocation],
) -> Vec<SupplierAging> {
    let (residuals, on_account) = residuals_as_of(as_of, installments, credits, allocations);
    let mut rows: Vec<SupplierAging> = Vec::new();
    let row = |rows: &mut Vec<SupplierAging>, supplier_id: Uuid| -> usize {
        match rows.iter().position(|r| r.supplier_id == supplier_id) {
            Some(i) => i,
            None => {
                rows.push(SupplierAging {
                    supplier_id,
                    not_due: 0,
                    d1_30: 0,
                    d31_60: 0,
                    d61_90: 0,
                    d90_plus: 0,
                    on_account: 0,
                    total: 0,
                });
                rows.len() - 1
            }
        }
    };
    for r in &residuals {
        let i = row(&mut rows, r.supplier_id);
        let slot = match bucket(as_of, r.due_date) {
            AgingBucket::NotDue => &mut rows[i].not_due,
            AgingBucket::D1_30 => &mut rows[i].d1_30,
            AgingBucket::D31_60 => &mut rows[i].d31_60,
            AgingBucket::D61_90 => &mut rows[i].d61_90,
            AgingBucket::D90Plus => &mut rows[i].d90_plus,
        };
        *slot = slot.saturating_add(r.residual);
    }
    for c in &on_account {
        let i = row(&mut rows, c.supplier_id);
        rows[i].on_account = rows[i].on_account.saturating_add(c.amount);
    }
    for r in &mut rows {
        let buckets = [r.not_due, r.d1_30, r.d31_60, r.d61_90, r.d90_plus]
            .iter()
            .fold(0_i64, |s, v| s.saturating_add(*v));
        r.total = buckets.saturating_sub(r.on_account);
    }
    rows.sort_by_key(|r| r.supplier_id);
    rows
}

/// The column totals of an aging report.
pub fn totals(rows: &[SupplierAging]) -> AgingSums {
    rows.iter().fold(AgingSums::default(), |mut t, r| {
        t.not_due = t.not_due.saturating_add(r.not_due);
        t.d1_30 = t.d1_30.saturating_add(r.d1_30);
        t.d31_60 = t.d31_60.saturating_add(r.d31_60);
        t.d61_90 = t.d61_90.saturating_add(r.d61_90);
        t.d90_plus = t.d90_plus.saturating_add(r.d90_plus);
        t.on_account = t.on_account.saturating_add(r.on_account);
        t.total = t.total.saturating_add(r.total);
        t
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use madar_time::Month::{December, November};

    fn d(m: madar_time::Month, day: u8) -> Date {
        Date::from_calendar_date(2026, m, day).expect("a real date")
    }

    #[test]
    fn buckets_at_the_edges() {
        let as_of = d(December, 20);
        assert_eq!(bucket(as_of, d(December, 20)), AgingBucket::NotDue);
        assert_eq!(bucket(as_of, d(December, 19)), AgingBucket::D1_30);
        assert_eq!(bucket(as_of, d(November, 20)), AgingBucket::D1_30);
        assert_eq!(bucket(as_of, d(November, 19)), AgingBucket::D31_60);
    }

    #[test]
    fn unpaid_credit_is_on_account() {
        let s = Uuid::from_u128(1);
        let credits = [AgingCredit {
            id: Uuid::from_u128(9),
            supplier_id: s,
            date: d(December, 15),
            amount: 100_000,
            void_on: None,
        }];
        let rows = aging(d(December, 20), &[], &credits, &[]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].on_account, 100_000);
        assert_eq!(rows[0].total, -100_000);
        assert!(aging(d(December, 14), &[], &credits, &[]).is_empty());
    }

    #[test]
    fn voided_credit_stops_counting() {
        let s = Uuid::from_u128(1);
        let credits = [AgingCredit {
            id: Uuid::from_u128(9),
            supplier_id: s,
            date: d(December, 15),
            amount: 100_000,
            void_on: Some(d(December, 18)),
        }];
        assert_eq!(aging(d(December, 17), &[], &credits, &[]).len(), 1);
        assert!(aging(d(December, 18), &[], &credits, &[]).is_empty());
    }
}
