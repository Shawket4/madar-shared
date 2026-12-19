//! Netting, the delta between what a source should have posted and what it
//! has posted, and the balance check.
//!
//! All sums are checked `i64`: a figure that does not fit is
//! [`PostError::Overflow`], never a wrap.

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use crate::types::{Line, PostError, Role};

type Key = (Uuid, Option<Uuid>, Option<Uuid>);

/// Net lines per `(account_id, branch_id, supplier_id)`: Σ debit − Σ credit,
/// zero keys dropped, one side per line. Sorted by account, branch, supplier
/// (`None` first). A line's `role` is the role of the first contributing line
/// that has one; its `label` the first non-empty label.
pub fn net(lines: &[Line]) -> Result<Vec<Line>, PostError> {
    struct Acc {
        sum: i64,
        role: Option<Role>,
        label: Option<String>,
    }
    let mut map: BTreeMap<Key, Acc> = BTreeMap::new();
    for l in lines {
        let signed = l.debit.checked_sub(l.credit).ok_or(PostError::Overflow)?;
        let a = map
            .entry((l.account_id, l.branch_id, l.supplier_id))
            .or_insert(Acc {
                sum: 0,
                role: None,
                label: None,
            });
        a.sum = a.sum.checked_add(signed).ok_or(PostError::Overflow)?;
        if a.role.is_none() {
            a.role = l.role;
        }
        if a.label.is_none() {
            if let Some(s) = &l.label {
                if !s.is_empty() {
                    a.label = Some(s.clone());
                }
            }
        }
    }
    let mut out = Vec::new();
    for ((account_id, branch_id, supplier_id), a) in map {
        if a.sum == 0 {
            continue;
        }
        let (debit, credit) = if a.sum > 0 {
            (a.sum, 0)
        } else {
            (0, a.sum.checked_neg().ok_or(PostError::Overflow)?)
        };
        out.push(Line {
            account_id,
            role: a.role,
            debit,
            credit,
            branch_id,
            supplier_id,
            label: a.label,
        });
    }
    Ok(out)
}

/// What must be posted now: `net(target ∪ negated posted)`. Empty when the
/// books already say what the source says.
pub fn delta(target: &[Line], posted: &[Line]) -> Result<Vec<Line>, PostError> {
    let mut all: Vec<Line> = Vec::with_capacity(target.len() + posted.len());
    all.extend_from_slice(target);
    all.extend(posted.iter().map(|l| Line {
        debit: l.credit,
        credit: l.debit,
        ..l.clone()
    }));
    net(&all)
}

/// `(Σ debit, Σ credit)`, saturating at `i64::MAX`.
pub fn totals(lines: &[Line]) -> (i64, i64) {
    lines.iter().fold((0i64, 0i64), |(d, c), l| {
        (d.saturating_add(l.debit), c.saturating_add(l.credit))
    })
}

/// Σ debit = Σ credit, at least two lines when there are any, and every line
/// exactly one side above 0. An empty set is fine (nothing to post). A
/// malformed line or an unequal sum is [`PostError::Unbalanced`].
pub fn check_balanced(lines: &[Line]) -> Result<(), PostError> {
    if lines.is_empty() {
        return Ok(());
    }
    let (mut d, mut c) = (0i64, 0i64);
    let mut malformed = false;
    for l in lines {
        let one_side = l.debit >= 0 && l.credit >= 0 && ((l.debit > 0) != (l.credit > 0));
        malformed |= !one_side;
        d = d.checked_add(l.debit).ok_or(PostError::Overflow)?;
        c = c.checked_add(l.credit).ok_or(PostError::Overflow)?;
    }
    if malformed || lines.len() < 2 || d != c {
        return Err(PostError::Unbalanced {
            debit: d,
            credit: c,
        });
    }
    Ok(())
}

/// The lines of an ORIGINAL entry: identical `(account, branch, supplier,
/// side, label)` lines merged and zero amounts dropped, but the two sides of
/// an account kept apart (so a production entry reads "Dr output / Cr
/// consumed / Cr overhead"). First-seen order is kept; a merged line takes the
/// first role.
pub fn gross(lines: &[Line]) -> Result<Vec<Line>, PostError> {
    type GKey = (Uuid, Option<Uuid>, Option<Uuid>, bool, Option<String>);
    let mut index: HashMap<GKey, usize> = HashMap::new();
    let mut out: Vec<Line> = Vec::new();
    for l in lines {
        for (is_debit, amount) in [(true, l.debit), (false, l.credit)] {
            if amount == 0 {
                continue;
            }
            let key = (
                l.account_id,
                l.branch_id,
                l.supplier_id,
                is_debit,
                l.label.clone(),
            );
            if let Some(&i) = index.get(&key) {
                let slot = if is_debit {
                    &mut out[i].debit
                } else {
                    &mut out[i].credit
                };
                *slot = slot.checked_add(amount).ok_or(PostError::Overflow)?;
                if out[i].role.is_none() {
                    out[i].role = l.role;
                }
            } else {
                index.insert(key, out.len());
                out.push(Line {
                    account_id: l.account_id,
                    role: l.role,
                    debit: if is_debit { amount } else { 0 },
                    credit: if is_debit { 0 } else { amount },
                    branch_id: l.branch_id,
                    supplier_id: l.supplier_id,
                    label: l.label.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(acc: u128, debit: i64, credit: i64) -> Line {
        Line {
            account_id: Uuid::from_u128(acc),
            role: None,
            debit,
            credit,
            branch_id: None,
            supplier_id: None,
            label: None,
        }
    }

    #[test]
    fn net_merges_and_drops_zero() {
        let got = net(&[l(2, 5, 0), l(1, 0, 3), l(1, 3, 0), l(2, 0, 2)]).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].account_id, got[0].debit, got[0].credit),
            (Uuid::from_u128(2), 3, 0)
        );
    }

    #[test]
    fn delta_of_equal_is_empty() {
        let t = [l(1, 10, 0), l(2, 0, 10)];
        assert!(delta(&t, &t).unwrap().is_empty());
    }

    #[test]
    fn overflow_is_reported() {
        assert_eq!(
            net(&[l(1, i64::MAX, 0), l(1, 1, 0)]),
            Err(PostError::Overflow)
        );
    }

    #[test]
    fn balance_checks() {
        assert!(check_balanced(&[]).is_ok());
        assert!(check_balanced(&[l(1, 5, 0), l(2, 0, 5)]).is_ok());
        assert!(check_balanced(&[l(1, 5, 0), l(2, 0, 4)]).is_err());
        assert!(check_balanced(&[l(1, 5, 5)]).is_err());
        assert!(check_balanced(&[l(1, 0, 0), l(2, 0, 0)]).is_err());
        assert_eq!(totals(&[l(1, 5, 0), l(2, 0, 4)]), (5, 4));
    }
}
