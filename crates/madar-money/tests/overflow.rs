//! Sweep M2: the shared integer kernels never wrap, and give exactly what
//! they always gave wherever the old arithmetic stayed inside its type.
//!
//! 1. `vectors/overflow_vectors.json` (hand-computed): the kernels at and past
//!    the i64/i128 bounds, including the three cases found while scoping the
//!    anneal pilot (`split`, `average_ticket`, `covered_minor`).
//! 2. An oracle sweep: each kernel's pre-M2 body, written with checked
//!    arithmetic (debug semantics: `None` where the old code overflowed at any
//!    step). Wherever the oracle answers, the new body must give the same
//!    answer; wherever it does not, the new body must still keep its promise.

#![allow(
    clippy::unwrap_used,
    reason = "a test: a malformed vector file should fail loudly"
)]

use madar_money::bill::{change_due, legs_cover, Leg};
use madar_money::line::{
    cart_subtotal, charged_subtotal, checked_cart_subtotal, checked_charged_subtotal,
    checked_line_total, line_total, Addon, CartLineShape, ComboShape, LineShape, PickShape,
};
use madar_money::{alloc, loyalty, metrics, tax, Minor};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(madar_money::vectors::OVERFLOW).unwrap()
}

fn i128_of(v: &Value) -> i128 {
    v.as_str().unwrap().parse().unwrap()
}

#[derive(Deserialize)]
struct SplitCase {
    name: String,
    total: i64,
    weights: Vec<i64>,
    expected: Vec<i64>,
}

#[test]
fn every_hand_computed_edge_holds() {
    let v = vectors();
    for c in v["round_half_away"].as_array().unwrap() {
        let got = alloc::round_half_away(i128_of(&c["num"]), i128_of(&c["den"]));
        assert_eq!(
            got,
            i128_of(&c["expected"]),
            "round_half_away {}",
            c["name"]
        );
    }
    let splits: Vec<SplitCase> = serde_json::from_value(v["split"].clone()).unwrap();
    for c in &splits {
        assert_eq!(
            alloc::split(c.total, &c.weights),
            c.expected,
            "split {}",
            c.name
        );
    }
    for c in v["average_ticket"].as_array().unwrap() {
        let got = metrics::average_ticket(
            c["net_sales"].as_i64().unwrap(),
            c["order_count"].as_i64().unwrap(),
        );
        assert_eq!(
            got,
            c["expected"].as_i64().unwrap(),
            "average_ticket {}",
            c["name"]
        );
    }
    for c in v["covered_minor"].as_array().unwrap() {
        let got = loyalty::covered_minor(
            Minor::new(c["charged_per_unit"].as_i64().unwrap()),
            Minor::new(c["line_subtotal"].as_i64().unwrap()),
            c["units"].as_i64().unwrap(),
        );
        assert_eq!(
            got.get(),
            c["expected"].as_i64().unwrap(),
            "covered_minor {}",
            c["name"]
        );
    }
    for c in v["charged_subtotal"].as_array().unwrap() {
        let (p, q) = (
            Minor::new(c["charged_per_unit"].as_i64().unwrap()),
            c["quantity"].as_i64().unwrap(),
        );
        assert_eq!(
            charged_subtotal(p, q).get(),
            c["expected"].as_i64().unwrap(),
            "{}",
            c["name"]
        );
        assert_eq!(
            checked_charged_subtotal(p, q).map(Minor::get),
            c["checked"].as_i64(),
            "{}",
            c["name"]
        );
    }
    for c in v["change_due"].as_array().unwrap() {
        let got = change_due(
            c["tendered"].as_i64().map(Minor::new),
            Minor::new(c["total"].as_i64().unwrap()),
            Minor::new(c["cash_tip"].as_i64().unwrap()),
        );
        assert_eq!(
            got.get(),
            c["expected"].as_i64().unwrap(),
            "change_due {}",
            c["name"]
        );
    }
    for c in v["compute"].as_array().unwrap() {
        let policy = tax::TaxPolicy {
            tax_rate: c["tax_rate"].as_str().unwrap().parse::<Decimal>().unwrap(),
            ..tax::TaxPolicy::default()
        };
        let b = tax::compute(
            Minor::new(c["subtotal"].as_i64().unwrap()),
            Minor::new(c["discount"].as_i64().unwrap()),
            &policy,
        );
        let n = |k: &str| c[k].as_i64().unwrap();
        assert_eq!(
            (
                b.subtotal.get(),
                b.discount.get(),
                b.service_charge.get(),
                b.tax.get(),
                b.total.get(),
                b.net.get()
            ),
            (
                n("subtotal_out"),
                n("discount_out"),
                n("service_charge"),
                n("tax"),
                n("total"),
                n("net")
            ),
            "compute {}",
            c["name"]
        );
    }
    // Legs past i64 never cover a bill, and say so with a saturated sum.
    let legs = [
        Leg {
            amount: Minor::MAX,
            is_cash: true,
        },
        Leg {
            amount: Minor::new(1),
            is_cash: false,
        },
    ];
    assert_eq!(legs_cover(&legs, Minor::ZERO), Err(Minor::MAX));
}

// ── The pre-M2 bodies, with checked arithmetic ──────────────────────────────

fn old_round_half_away(num: i128, den: i128) -> Option<i128> {
    if den <= 0 {
        return Some(0);
    }
    let num = num.max(0);
    num.checked_mul(2)?
        .checked_add(den)?
        .checked_div(den.checked_mul(2)?)
}

fn old_split(total: i64, weights: &[i64]) -> Option<Vec<i64>> {
    if weights.is_empty() {
        return Some(Vec::new());
    }
    let total = i128::from(total.max(0));
    let mut w: Vec<i128> = weights.iter().map(|&x| i128::from(x.max(0))).collect();
    if w.iter().all(|&x| x == 0) {
        w.iter_mut().for_each(|x| *x = 1);
    }
    let big_w: i128 = w.iter().sum();
    let (mut cum, mut prev) = (0i128, 0i128);
    let mut out = Vec::new();
    for wi in w {
        cum += wi;
        let upto = old_round_half_away(total.checked_mul(cum)?, big_w)?;
        out.push(i64::try_from(upto - prev).ok()?);
        prev = upto;
    }
    Some(out)
}

fn old_average_ticket(net: i64, count: i64) -> Option<i64> {
    if count <= 0 {
        return Some(0);
    }
    Some(
        net.checked_mul(2)?
            .checked_add(count)?
            .div_euclid(count.checked_mul(2)?),
    )
}

fn old_covered_minor(per_unit: i64, subtotal: i64, units: i64) -> Option<i64> {
    Some(
        per_unit
            .max(0)
            .checked_mul(units.max(0))?
            .min(subtotal.max(0)),
    )
}

fn old_change_due(tendered: Option<i64>, total: i64, cash_tip: i64) -> Option<i64> {
    match tendered {
        None => Some(0),
        Some(t) => Some(
            t.checked_sub(total)?
                .checked_sub(cash_tip)?
                .clamp(0, 999_999),
        ),
    }
}

// ── A deterministic sweep (no randomness in this crate) ─────────────────────

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Any magnitude: a random bit width, then a value of that width, either
    /// sign; one draw in eight is a bound or next to one.
    fn i64(&mut self) -> i64 {
        let r = self.next();
        if r.is_multiple_of(8) {
            let edges = [
                0,
                1,
                -1,
                2,
                i64::MAX,
                i64::MIN,
                i64::MAX - 1,
                i64::MIN + 1,
                i64::MAX / 2,
                i64::MAX / 2 + 1,
            ];
            return edges[(r >> 8) as usize % edges.len()];
        }
        let bits = (r >> 3) % 64;
        let v = (self.next() >> (64 - bits.max(1))).cast_signed();
        if r & 4 == 0 {
            v
        } else {
            v.wrapping_neg()
        }
    }

    fn i128(&mut self) -> i128 {
        (i128::from(self.i64()) << 64) | i128::from(self.next())
    }
}

#[test]
fn every_kernel_agrees_with_its_old_body_wherever_that_did_not_overflow() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut agreed, mut overflowed) = (0u32, 0u32);
    for _ in 0..100_000 {
        // round_half_away over the whole i128 range.
        let (num, den) = if rng.next().is_multiple_of(2) {
            (rng.i128(), rng.i128())
        } else {
            (i128::from(rng.i64()), i128::from(rng.i64()))
        };
        let new = alloc::round_half_away(num, den);
        match old_round_half_away(num, den) {
            Some(old) => {
                assert_eq!(new, old, "round_half_away({num}, {den})");
                agreed += 1;
            }
            None => {
                // Still exact: |num − new·den| ≤ den/2, ties up, never negative.
                let num = num.max(0);
                assert!(den > 0 && new >= 0, "round_half_away({num}, {den}) = {new}");
                let (q, r) = (num / den, num % den);
                assert!(new == q || new == q + 1);
                assert_eq!(new == q + 1, r >= den - r, "round_half_away({num}, {den})");
                overflowed += 1;
            }
        }

        // split.
        let n = (rng.next() % 5) as usize + 1;
        let total = rng.i64();
        let weights: Vec<i64> = (0..n).map(|_| rng.i64()).collect();
        let new = alloc::split(total, &weights);
        assert_eq!(new.len(), n);
        assert_eq!(
            new.iter().map(|&s| i128::from(s)).sum::<i128>(),
            i128::from(total.max(0)),
            "split({total}, {weights:?}) = {new:?}"
        );
        assert!(
            new.iter().all(|&s| s >= 0),
            "split({total}, {weights:?}) = {new:?}"
        );
        if let Some(old) = old_split(total, &weights) {
            assert_eq!(new, old, "split({total}, {weights:?})");
        }

        // average_ticket.
        let (net, count) = (rng.i64(), rng.i64());
        let new = metrics::average_ticket(net, count);
        match old_average_ticket(net, count) {
            Some(old) => assert_eq!(new, old, "average_ticket({net}, {count})"),
            None => {
                let exact =
                    (2 * i128::from(net) + i128::from(count)).div_euclid(2 * i128::from(count));
                assert_eq!(i128::from(new), exact, "average_ticket({net}, {count})");
            }
        }

        // covered_minor: exact for every input.
        let (p, s, u) = (rng.i64(), rng.i64(), rng.i64());
        let (pm, sm) = (Minor::new(p), Minor::new(s));
        let exact = (i128::from(p.max(0)) * i128::from(u.max(0))).min(i128::from(s.max(0)));
        assert_eq!(
            i128::from(loyalty::covered_minor(pm, sm, u).get()),
            exact,
            "covered_minor({p}, {s}, {u})"
        );
        if let Some(old) = old_covered_minor(p, s, u) {
            assert_eq!(loyalty::covered_minor(pm, sm, u).get(), old);
        }

        // change_due: exact for every input.
        let (t, total, tip) = (rng.i64(), rng.i64(), rng.i64());
        let exact = (i128::from(t) - i128::from(total) - i128::from(tip)).clamp(0, 999_999);
        let (tm, totalm, tipm) = (Minor::new(t), Minor::new(total), Minor::new(tip));
        assert_eq!(i128::from(change_due(Some(tm), totalm, tipm).get()), exact);
        if let Some(old) = old_change_due(Some(t), total, tip) {
            assert_eq!(change_due(Some(tm), totalm, tipm).get(), old);
        }

        // A sale line and a cart: saturating equals checked wherever checked
        // answers (checked is the old arithmetic, step by step).
        let addon = || Addon {
            price_modifier: Minor::ZERO,
            quantity: 0,
        };
        let mut addons = vec![addon(), addon()];
        for a in &mut addons {
            a.price_modifier = Minor::new(rng.i64());
            a.quantity = rng.i64();
        }
        let line = LineShape {
            quantity: rng.i64(),
            unit_price: Minor::new(rng.i64()),
            addons,
            optionals: vec![Minor::new(rng.i64()), Minor::new(rng.i64())],
        };
        if let Some(c) = checked_line_total(&line) {
            assert_eq!(line_total(&line), c, "{line:?}");
        }
        let combo = ComboShape {
            quantity: rng.i64(),
            price: Minor::new(rng.i64()),
            picks: vec![PickShape {
                quantity: rng.i64(),
                surcharge_unit: Minor::new(rng.i64()),
                extras_unit: Minor::new(rng.i64()),
            }],
        };
        let cart = [CartLineShape::Item(line), CartLineShape::Combo(combo)];
        if let Some(c) = checked_cart_subtotal(&cart) {
            assert_eq!(cart_subtotal(&cart), c);
        }
    }
    // The sweep reached both sides of the line it tests.
    assert!(
        agreed > 10_000 && overflowed > 1_000,
        "{agreed} agreed, {overflowed} overflowed"
    );
}

#[test]
fn realistic_lines_are_unchanged_and_never_near_a_bound() {
    // Within the caps (1,000,000 EGP a unit, 10,000 a line, 99 add-ons a
    // unit) a line stays far inside i64: checked and saturating agree.
    use madar_money::caps::{ADDON_QTY_MAX, LINE_QTY_MAX, UNIT_PRICE_MAX};
    let line = LineShape {
        quantity: LINE_QTY_MAX,
        unit_price: Minor::new(UNIT_PRICE_MAX),
        addons: vec![
            Addon {
                price_modifier: Minor::new(UNIT_PRICE_MAX),
                quantity: ADDON_QTY_MAX
            };
            10
        ],
        optionals: vec![Minor::new(UNIT_PRICE_MAX); 10],
    };
    let total = checked_line_total(&line).unwrap();
    assert_eq!(line_total(&line), total);
    assert!(total.get() < i64::MAX / 1_000);
}
