//! Runs `vectors/ledger_vectors.json` against the crate.

use madar_ledger::api::PlSectionKey;
use madar_ledger::delta::{check_balanced, delta, gross, net};
use madar_ledger::digest::{canonical_json, fingerprint, fnv1a64};
use madar_ledger::ids::{source_id_for_day, ACC_NS};
use madar_ledger::mapping::{check_allowed, resolve};
use madar_ledger::report::{balance_sheet, earnings, profit_loss, signed_balance, AccountTotal};
use madar_ledger::template::{
    account_by_key, seed_tender_key, DEFAULT_MAPPING, TEMPLATE_EG_FNB_V1,
};
use madar_ledger::vectors::load;
use madar_ledger::{MappedAccount, Mapping, Role};
use uuid::Uuid;

#[test]
fn mapping_vectors() {
    for c in load().mapping {
        let mut m = Mapping::default();
        for r in &c.rows {
            m.rows.insert(
                (r.role, r.ref_.clone()),
                MappedAccount {
                    account_id: r.account_id,
                    subtype: r.subtype,
                    is_active: r.active,
                },
            );
        }
        m.cash_methods = c.cash_methods.iter().cloned().collect();
        let got = resolve(&c.lines, &m);
        match (&c.ok, &c.err) {
            (Some(ok), None) => assert_eq!(got.as_ref(), Ok(ok), "{}", c.name),
            (None, Some(err)) => assert_eq!(got.as_ref().err(), Some(err), "{}", c.name),
            _ => panic!("{}: a case has exactly one of ok / err", c.name),
        }
    }
}

#[test]
fn delta_vectors() {
    for c in load().delta {
        let got = delta(&c.target, &c.posted);
        match (&c.expect, &c.err) {
            (Some(ok), None) => {
                assert_eq!(got.as_ref(), Ok(ok), "{}", c.name);
                // A delta of balanced books is balanced, and netting twice
                // changes nothing.
                assert_eq!(check_balanced(ok), Ok(()), "{}", c.name);
                assert_eq!(net(ok).as_ref(), Ok(ok), "{}", c.name);
            }
            (None, Some(err)) => assert_eq!(got.as_ref().err(), Some(err), "{}", c.name),
            _ => panic!("{}: a case has exactly one of expect / err", c.name),
        }
    }
}

#[test]
fn gross_vectors() {
    for c in load().gross {
        assert_eq!(gross(&c.lines).as_ref(), Ok(&c.expect), "{}", c.name);
    }
}

#[test]
fn fingerprint_vectors() {
    let v = load();
    for c in &v.fingerprint {
        assert_eq!(fingerprint(&c.a) == fingerprint(&c.b), c.same, "{}", c.name);
        assert_eq!(fingerprint(&c.a).len(), 16, "{}", c.name);
        assert!(
            fingerprint(&c.a)
                .chars()
                .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)),
            "{}",
            c.name
        );
    }
    for c in &v.canonical {
        assert_eq!(canonical_json(&c.input), c.expect);
    }
    for c in &v.fnv {
        assert_eq!(
            format!("{:016x}", fnv1a64(c.text.as_bytes())),
            c.hex,
            "{:?}",
            c.text
        );
    }
}

#[test]
fn id_vectors() {
    let v = load().ids;
    assert_eq!(ACC_NS, v.namespace);
    for c in &v.cases {
        let a = source_id_for_day(c.a.stream, c.a.branch, &c.a.date);
        let b = source_id_for_day(c.b.stream, c.b.branch, &c.b.date);
        assert_eq!(a == b, c.same, "{}", c.name);
        assert_eq!(a.get_version_num(), 5, "{}", c.name);
    }
}

fn company() -> Vec<AccountTotal> {
    load()
        .report
        .company
        .iter()
        .enumerate()
        .map(|(i, r)| AccountTotal {
            account_id: Uuid::from_u128(i as u128 + 1),
            code: r.code.clone(),
            name: r.name.clone(),
            subtype: r.subtype,
            debit: r.debit,
            credit: r.credit,
        })
        .collect()
}

#[test]
fn the_worked_company_balances() {
    let rows = company();
    let d: i64 = rows.iter().map(|r| r.debit).sum();
    let c: i64 = rows.iter().map(|r| r.credit).sum();
    assert_eq!(d, c);
    assert_eq!(d, 2_305_700);
}

#[test]
fn signed_balance_vectors() {
    for c in load().report.signed {
        assert_eq!(
            signed_balance(c.subtype, c.debit, c.credit),
            c.expect,
            "{:?}",
            c.subtype
        );
    }
}

#[test]
fn profit_loss_vectors() {
    let want = load().report.profit_loss;
    let rows = company();
    let got = profit_loss(&rows);
    assert_eq!(got.sections.len(), want.sections.len());
    for (g, w) in got.sections.iter().zip(&want.sections) {
        assert_eq!(g.key, w.key);
        assert_eq!(g.total, w.total, "{:?}", w.key);
        let rows: Vec<(String, i64)> = g.rows.iter().map(|r| (r.code.clone(), r.amount)).collect();
        assert_eq!(rows, w.rows, "{:?}", w.key);
        assert!(g
            .rows
            .iter()
            .all(|r| r.compare_amount.is_none() && r.by_branch.is_none()));
        assert_eq!(g.rows.iter().map(|r| r.amount).sum::<i64>(), g.total);
    }
    assert_eq!(got.net_sales, want.net_sales);
    assert_eq!(got.gross_profit, want.gross_profit);
    assert_eq!(got.operating_profit, want.operating_profit);
    assert_eq!(got.net_profit, want.net_profit);
    assert_eq!(earnings(&rows), want.earnings);
    assert_eq!(earnings(&rows), got.net_profit);
    assert_eq!(got.sections[0].key, PlSectionKey::Revenue);
}

#[test]
fn balance_sheet_vectors() {
    let rows = company();
    for w in load().report.balance_sheets {
        let got = balance_sheet(&rows, w.current_year, w.prior_years);
        let pair = |v: &[madar_ledger::api::BsRow]| -> Vec<(String, i64)> {
            v.iter().map(|r| (r.name.clone(), r.amount)).collect()
        };
        assert_eq!(pair(&got.assets), w.assets, "{}", w.name);
        assert_eq!(got.total_assets, w.total_assets, "{}", w.name);
        assert_eq!(pair(&got.liabilities), w.liabilities, "{}", w.name);
        assert_eq!(got.total_liabilities, w.total_liabilities, "{}", w.name);
        assert_eq!(pair(&got.equity), w.equity, "{}", w.name);
        assert_eq!(got.total_equity, w.total_equity, "{}", w.name);
        assert_eq!(
            got.total_liabilities_and_equity, w.total_liabilities_and_equity,
            "{}",
            w.name
        );
        assert_eq!(got.balanced, w.balanced, "{}", w.name);
        // The two earnings lines carry no account.
        assert!(got
            .equity
            .iter()
            .rev()
            .take(2)
            .all(|r| r.account_id.is_none()));
    }
}

#[test]
fn template_vectors() {
    let t = load().template;
    assert_eq!(TEMPLATE_EG_FNB_V1.len(), t.account_count);
    assert_eq!(DEFAULT_MAPPING.len(), t.default_count);
    for a in TEMPLATE_EG_FNB_V1 {
        let digit = &a.code[..1];
        let want = t
            .first_digit_type
            .get(digit)
            .unwrap_or_else(|| panic!("digit {digit}"));
        assert_eq!(a.subtype.account_type(), *want, "{} {}", a.code, a.key);
    }
    for s in &t.tender_seeds {
        assert_eq!(
            seed_tender_key(&s.method, s.is_cash),
            s.key.as_deref(),
            "{}",
            s.method
        );
    }
    for d in &t.defaults {
        assert!(
            DEFAULT_MAPPING
                .iter()
                .any(|m| m.role == d.role && m.ref_ == d.ref_ && m.key == d.key),
            "{:?}/{}",
            d.role,
            d.ref_
        );
        assert!(account_by_key(&d.key).is_some());
    }
    for a in &t.allowed {
        assert_eq!(Role::allowed(a.role), a.subtypes.as_slice(), "{:?}", a.role);
    }
    for r in &t.any_subtype_roles {
        assert_eq!(r.allowed().len(), madar_ledger::Subtype::ALL.len(), "{r:?}");
    }
    for c in &t.allowed_checks {
        assert_eq!(
            check_allowed(c.role, c.subtype),
            c.ok,
            "{:?} {:?}",
            c.role,
            c.subtype
        );
    }
}
