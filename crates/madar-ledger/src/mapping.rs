//! Role lines → account lines through the org's mapping (contract section D).
//!
//! Resolution of a line `(role, ref)`: the exact row, then the role's default
//! `(role, "")`, else [`PostError::MappingMissing`]. A `Tender` never falls
//! back to `""`: its exact row, else (for a cash method) the till cash of the
//! line's branch, then the org's till cash default, else `MappingMissing`
//! naming the tender and the method. A mapped account that is archived gives
//! [`PostError::AccountArchived`].

use crate::types::{Line, MappedAccount, Mapping, PostError, Role, RoleLine, Side, Subtype};

fn get<'a>(m: &'a Mapping, role: Role, ref_: &str) -> Option<&'a MappedAccount> {
    m.rows.get(&(role, ref_.to_owned()))
}

/// The account of one role line, by the fallback rules above.
fn lookup<'a>(line: &RoleLine, m: &'a Mapping) -> Result<&'a MappedAccount, PostError> {
    let missing = || PostError::MappingMissing {
        role: line.role,
        ref_: line.ref_.clone(),
    };
    match line.role {
        Role::Tender => {
            if let Some(a) = get(m, Role::Tender, &line.ref_) {
                return Ok(a);
            }
            if m.cash_methods.contains(&line.ref_) {
                if let Some(branch) = line.branch_id {
                    if let Some(a) = get(m, Role::TillCash, &branch.to_string()) {
                        return Ok(a);
                    }
                }
                if let Some(a) = get(m, Role::TillCash, "") {
                    return Ok(a);
                }
            }
            Err(missing())
        }
        role => get(m, role, &line.ref_)
            .or_else(|| get(m, role, ""))
            .ok_or_else(missing),
    }
}

/// Resolve role lines to account lines. Each line becomes a [`Line`] with
/// `debit` or `credit` = the amount (the other 0), `role: Some(role)` and the
/// dimensions and label copied. A zero amount is dropped; a negative amount
/// is the same figure on the other side. Fails on the first line that cannot
/// be resolved.
pub fn resolve(lines: &[RoleLine], m: &Mapping) -> Result<Vec<Line>, PostError> {
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        if l.amount == 0 {
            continue;
        }
        let acc = lookup(l, m)?;
        if !acc.is_active {
            return Err(PostError::AccountArchived {
                role: l.role,
                account_id: acc.account_id,
            });
        }
        let (side, amount) = if l.amount < 0 {
            let flipped = match l.side {
                Side::Debit => Side::Credit,
                Side::Credit => Side::Debit,
            };
            (flipped, l.amount.checked_neg().ok_or(PostError::Overflow)?)
        } else {
            (l.side, l.amount)
        };
        let (debit, credit) = match side {
            Side::Debit => (amount, 0),
            Side::Credit => (0, amount),
        };
        out.push(Line {
            account_id: acc.account_id,
            role: Some(l.role),
            debit,
            credit,
            branch_id: l.branch_id,
            supplier_id: l.supplier_id,
            label: l.label.clone(),
        });
    }
    Ok(out)
}

/// May an account of this subtype be mapped to this role (the PUT mapping
/// handler's check, `ACC_MAPPING_TYPE`)?
pub fn check_allowed(role: Role, subtype: Subtype) -> bool {
    role.allowed().contains(&subtype)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn row(n: u128, subtype: Subtype, active: bool) -> MappedAccount {
        MappedAccount {
            account_id: id(n),
            subtype,
            is_active: active,
        }
    }

    fn line(role: Role, r: &str, side: Side, amount: i64, branch: Option<Uuid>) -> RoleLine {
        RoleLine {
            role,
            ref_: r.to_owned(),
            side,
            amount,
            branch_id: branch,
            supplier_id: None,
            label: Some("x".into()),
        }
    }

    #[test]
    fn exact_beats_default_and_default_is_the_fallback() {
        let mut m = Mapping::default();
        m.rows.insert(
            (Role::Inventory, String::new()),
            row(1, Subtype::Inventory, true),
        );
        let b = id(77);
        m.rows.insert(
            (Role::Inventory, b.to_string()),
            row(2, Subtype::Inventory, true),
        );
        let on_b = resolve(
            &[line(
                Role::Inventory,
                &b.to_string(),
                Side::Debit,
                5,
                Some(b),
            )],
            &m,
        )
        .unwrap();
        assert_eq!(on_b[0].account_id, id(2));
        assert_eq!((on_b[0].debit, on_b[0].credit), (5, 0));
        assert_eq!(on_b[0].role, Some(Role::Inventory));
        let other = resolve(&[line(Role::Inventory, "other", Side::Credit, 5, None)], &m).unwrap();
        assert_eq!(other[0].account_id, id(1));
        assert_eq!((other[0].debit, other[0].credit), (0, 5));
    }

    #[test]
    fn tender_is_exact_only_and_cash_falls_back_to_till_cash() {
        let mut m = Mapping::default();
        m.rows
            .insert((Role::Tender, String::new()), row(9, Subtype::Cash, true));
        m.cash_methods.insert("cash2".into());
        let r = resolve(&[line(Role::Tender, "card", Side::Debit, 1, None)], &m);
        assert!(matches!(
            r,
            Err(PostError::MappingMissing {
                role: Role::Tender,
                ..
            })
        ));
        let r = resolve(&[line(Role::Tender, "cash2", Side::Debit, 1, None)], &m);
        assert!(matches!(
            r,
            Err(PostError::MappingMissing {
                role: Role::Tender,
                ..
            })
        ));
        m.rows
            .insert((Role::TillCash, String::new()), row(3, Subtype::Cash, true));
        let b = id(5);
        let r = resolve(&[line(Role::Tender, "cash2", Side::Debit, 1, Some(b))], &m).unwrap();
        assert_eq!(r[0].account_id, id(3));
        m.rows
            .insert((Role::TillCash, b.to_string()), row(4, Subtype::Cash, true));
        let r = resolve(&[line(Role::Tender, "cash2", Side::Debit, 1, Some(b))], &m).unwrap();
        assert_eq!(r[0].account_id, id(4));
    }

    #[test]
    fn archived_and_negative_and_zero() {
        let mut m = Mapping::default();
        m.rows
            .insert((Role::Sales, String::new()), row(1, Subtype::Sales, false));
        let r = resolve(&[line(Role::Sales, "", Side::Credit, 1, None)], &m);
        assert_eq!(
            r,
            Err(PostError::AccountArchived {
                role: Role::Sales,
                account_id: id(1)
            })
        );
        m.rows
            .insert((Role::Sales, String::new()), row(1, Subtype::Sales, true));
        let r = resolve(
            &[
                line(Role::Sales, "", Side::Credit, -4, None),
                line(Role::Sales, "", Side::Credit, 0, None),
            ],
            &m,
        )
        .unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].debit, r[0].credit), (4, 0));
    }

    #[test]
    fn allowed_subtypes() {
        assert!(check_allowed(Role::Sales, Subtype::Sales));
        assert!(!check_allowed(Role::Sales, Subtype::ContraSales));
        assert!(check_allowed(Role::Grni, Subtype::Payable));
        assert!(check_allowed(Role::Payout, Subtype::Equity));
        assert!(!check_allowed(Role::TillCash, Subtype::Bank));
    }
}
