//! Every vector file, decoded into its typed structs and encoded again, is the
//! same JSON value as the file: the typed money (`Minor`) is the same number
//! on the wire as the `i64` it replaced, so no vector byte can have moved.

#![allow(
    clippy::unwrap_used,
    reason = "a test: a malformed vector file should fail loudly"
)]

use madar_money::line::{CartLineShape, PickShape};
use madar_money::{bill, discount, line, loyalty, tax, vectors, waste};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// Decode `file` as `T`, encode it again, and compare as JSON values.
fn round_trips<T: DeserializeOwned + Serialize>(name: &str, file: &str) {
    let raw: Value = serde_json::from_str(file).unwrap();
    let typed: T = serde_json::from_str(file).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(
        serde_json::to_value(&typed).unwrap(),
        raw,
        "{name}: the typed structs do not re-encode to the file"
    );
}

#[test]
fn line_total() {
    round_trips::<Vec<line::vectors::LineVector>>("line_total", vectors::LINE_TOTAL);
}

#[test]
fn bill() {
    round_trips::<bill::vectors::Vectors>("bill", vectors::BILL);
}

#[test]
fn tax() {
    round_trips::<Vec<tax::vectors::Vector>>("tax", vectors::TAX);
}

#[test]
fn refund_split() {
    round_trips::<Vec<tax::refund_vectors::RefundVector>>("refund_split", vectors::REFUND_SPLIT);
}

#[test]
fn negative_part() {
    round_trips::<Vec<tax::negative_vectors::NegativeVector>>(
        "negative_part",
        vectors::NEGATIVE_PART,
    );
}

#[test]
fn loyalty_reward() {
    round_trips::<Vec<loyalty::vectors::Vector>>("loyalty_reward", vectors::LOYALTY_REWARD);
}

#[test]
fn discount() {
    round_trips::<discount::vectors::Vectors>("discount", vectors::DISCOUNT);
}

#[test]
fn waste() {
    round_trips::<waste::vectors::Vectors>("waste", vectors::WASTE);
}

/// `PickShape::extras_unit` is `#[serde(default)]`: a pick that leaves it out
/// decodes as 0 and encodes with `extras_unit: 0`, so that one key is put back
/// into the file's pick before comparing. Nothing else is touched.
fn pick_as_encoded(pick: &Value) -> Value {
    let mut want = pick.clone();
    if let Some(obj) = want.as_object_mut() {
        obj.entry("extras_unit").or_insert(Value::from(0));
    }
    want
}

/// A cart line as it encodes: a combo line's picks with their default put back.
fn line_as_encoded(line: &Value) -> Value {
    let mut want = line.clone();
    if let Some(picks) = want
        .get_mut("combo")
        .and_then(|c| c.get_mut("picks"))
        .and_then(Value::as_array_mut)
    {
        for p in picks.iter_mut() {
            *p = pick_as_encoded(p);
        }
    }
    want
}

/// `cart_vectors.json` has no public typed root (its case structs are private
/// to the crate's tests, and carry `name`/`why` notes), so the round trip is
/// done on the typed parts it holds: every cart line and every combo pick.
#[test]
fn cart_lines_and_picks() {
    let raw: Value = serde_json::from_str(vectors::CART).unwrap();
    let encode = |s: &CartLineShape| serde_json::to_value(s).unwrap();
    let mut lines = 0;
    for case in raw["lines"].as_array().unwrap() {
        let typed: CartLineShape = serde_json::from_value(case["line"].clone()).unwrap();
        assert_eq!(
            encode(&typed),
            line_as_encoded(&case["line"]),
            "{}",
            case["name"]
        );
        lines += 1;
    }
    for case in raw["carts"].as_array().unwrap() {
        for l in case["lines"].as_array().unwrap() {
            let typed: CartLineShape = serde_json::from_value(l.clone()).unwrap();
            assert_eq!(encode(&typed), line_as_encoded(l), "{}", case["name"]);
            lines += 1;
        }
    }
    assert!(lines >= 10);
    for case in raw["combo_extras"].as_array().unwrap() {
        for p in case["picks"].as_array().unwrap() {
            let typed: PickShape = serde_json::from_value(p.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(typed).unwrap(),
                pick_as_encoded(p),
                "{}",
                case["name"]
            );
        }
    }
}
