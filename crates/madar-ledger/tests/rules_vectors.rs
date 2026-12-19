//! Runs every hand-computed vector of `vectors/rules_vectors.json` through the
//! rule of its `rule` field: the lines must equal the expected ones and must
//! balance (Σ debit = Σ credit).
//!
//! Lines are compared ORDER-INSENSITIVELY: both sides are sorted by
//! (role, ref, side, branch, supplier, label, amount) first, because a rule's
//! line order is not part of its contract.

use madar_ledger::rules::{self, vectors};
use madar_ledger::{PostError, RoleLine, Side};
use serde::de::DeserializeOwned;
use serde_json::Value;

type Out = Result<Vec<RoleLine>, PostError>;

fn run<I: DeserializeOwned>(f: fn(&I) -> Out, v: &Value) -> Out {
    let name = v["name"].as_str().unwrap_or("?");
    let inputs: I = serde_json::from_value(v["inputs"].clone())
        .unwrap_or_else(|e| panic!("{name}: inputs do not parse: {e}"));
    f(&inputs)
}

fn dispatch(v: &Value) -> Out {
    match v["rule"].as_str().expect("rule") {
        "pos_day" => run::<rules::pos_day::Inputs>(rules::pos_day::lines, v),
        "stock_day" => run::<rules::stock_day::Inputs>(rules::stock_day::lines, v),
        "purchase" => run::<rules::purchase::Inputs>(rules::purchase::lines, v),
        "purchase_return" => {
            run::<rules::purchase_return::Inputs>(rules::purchase_return::lines, v)
        }
        "stocktake" => run::<rules::stocktake::Inputs>(rules::stocktake::lines, v),
        "transfer" => run::<rules::transfer::Inputs>(rules::transfer::lines, v),
        "production" => run::<rules::production::Inputs>(rules::production::lines, v),
        "supplier_doc" => run::<rules::supplier_doc::Inputs>(rules::supplier_doc::lines, v),
        "supplier_payment" => {
            run::<rules::supplier_payment::Inputs>(rules::supplier_payment::lines, v)
        }
        "till_cash_day" => run::<rules::till_cash_day::Inputs>(rules::till_cash_day::lines, v),
        "till_close" => run::<rules::till_close::Inputs>(rules::till_close::lines, v),
        "stock_valuation" => {
            run::<rules::stock_valuation::Inputs>(rules::stock_valuation::lines, v)
        }
        other => panic!("unknown rule {other}"),
    }
}

fn sorted(mut v: Vec<RoleLine>) -> Vec<RoleLine> {
    v.sort_by(|a, b| {
        (
            a.role,
            &a.ref_,
            a.side,
            a.branch_id,
            a.supplier_id,
            &a.label,
            a.amount,
        )
            .cmp(&(
                b.role,
                &b.ref_,
                b.side,
                b.branch_id,
                b.supplier_id,
                &b.label,
                b.amount,
            ))
    });
    v
}

fn balanced(lines: &[RoleLine]) -> bool {
    let (mut dr, mut cr) = (0i128, 0i128);
    for l in lines {
        match l.side {
            Side::Debit => dr += i128::from(l.amount),
            Side::Credit => cr += i128::from(l.amount),
        }
    }
    dr == cr
}

#[test]
fn every_rule_vector_matches_and_balances() {
    let file = vectors::parse();
    let all = file["vectors"].as_array().expect("vectors array");
    assert!(
        all.len() >= 45,
        "expected at least 45 vectors, got {}",
        all.len()
    );
    let mut per_rule = std::collections::BTreeMap::<String, usize>::new();
    for v in all {
        let name = format!(
            "{}/{}",
            v["rule"].as_str().unwrap(),
            v["name"].as_str().unwrap()
        );
        *per_rule
            .entry(v["rule"].as_str().unwrap().to_string())
            .or_default() += 1;
        let got = dispatch(v);
        if let Some(err) = v.get("error") {
            let want: PostError = serde_json::from_value(err.clone()).expect("error parses");
            assert_eq!(got, Err(want), "{name}");
            continue;
        }
        let want: Vec<RoleLine> = serde_json::from_value(v["lines"].clone())
            .unwrap_or_else(|e| panic!("{name}: lines do not parse: {e}"));
        assert!(balanced(&want), "{name}: the expected lines do not balance");
        let got = got.unwrap_or_else(|e| panic!("{name}: refused with {e:?}"));
        assert!(
            got.iter().all(|l| l.amount > 0),
            "{name}: a non-positive line"
        );
        assert!(balanced(&got), "{name}: the produced lines do not balance");
        assert_eq!(sorted(got), sorted(want), "{name}");
    }
    assert_eq!(per_rule.len(), 12, "every rule has vectors: {per_rule:?}");
    for (rule, n) in &per_rule {
        assert!(*n >= 3, "{rule} has only {n} vectors");
    }
}
