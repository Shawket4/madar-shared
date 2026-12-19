//! Factory production math (Release D, `d-factory.md` C4.2): what a production
//! order's inputs, costs, yield, plan and stock age come to. Pure functions, no
//! IO; the backend (MadarRust `production/`) calls them and nothing else
//! computes these figures.
//!
//! Quantities travel as `f64` in the item's base stock unit and are compared
//! and computed in whole thousandths ([`crate::milli`]). Money is piastres:
//! a total is whole piastres, a unit cost is an exact [`Decimal`] (6 dp).
//! Every rounding is half away from zero and happens ONCE, at the end.
//!
//! Pinned by `vectors/production_vectors.json` ([`PRODUCTION`]).

use std::collections::BTreeMap;
use std::fmt;

use madar_time::{Date, Duration};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{from_milli, milli};

/// The file, for consumer tests (hand-computed).
pub const PRODUCTION: &str = include_str!("../vectors/production_vectors.json");

/// A BOM may chain through producible inputs (a prep item with its own BOM) at
/// most this many levels deep. A BOM of raw inputs only is depth 1.
pub const MAX_BOM_DEPTH: u32 = 5;

/// Decimal places of a unit cost (piastres per base unit).
pub const UNIT_COST_DP: u32 = 6;

/// Why the server refuses a production figure (a 400, or a 400 `PRODUCTION_ZERO_OUTPUT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionError {
    /// Good output is 0 (or less) in thousandths: nothing to cost.
    ZeroOutput,
    /// The BOM's output quantity is 0 (or less) in thousandths.
    BadBomOutput,
    /// A negative or out-of-range quantity.
    BadQty,
}

impl fmt::Display for ProductionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ProductionError::ZeroOutput => "good quantity must be more than 0",
            ProductionError::BadBomOutput => "the BOM output quantity must be more than 0",
            ProductionError::BadQty => "quantity is negative or out of range",
        })
    }
}

impl std::error::Error for ProductionError {}

/// Whole thousandths as an exact decimal (`1500` is `1.500`).
fn dec_milli(m: i64) -> Decimal {
    Decimal::new(m, 3)
}

fn round0(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

/// Fractional piastres to whole piastres, half away from zero. What the API
/// shows for `consumed_cost` and `total_cost`. Beyond `i64` it is 0.
#[must_use]
pub fn minor(d: Decimal) -> i64 {
    round0(d).to_i64().unwrap_or(0)
}

/// One BOM line scaled to a batch size: `line_qty × qty ÷ bom_output`, exact in
/// `Decimal` on thousandths and rounded ONLY at the end to whole thousandths,
/// half away from zero (leaf rounding: never round an intermediate step).
///
/// Used for the draft prefill (`qty` = planned) and for "expected at
/// completion" (`qty` = good + scrap). `bom_output` ≤ 0 is
/// [`ProductionError::BadBomOutput`]; a negative `line_qty` or `qty` is
/// [`ProductionError::BadQty`].
pub fn scale(line_qty: f64, bom_output: f64, qty: f64) -> Result<f64, ProductionError> {
    let (line, out, q) = (milli(line_qty), milli(bom_output), milli(qty));
    if out <= 0 {
        return Err(ProductionError::BadBomOutput);
    }
    if line < 0 || q < 0 {
        return Err(ProductionError::BadQty);
    }
    // thousandths × thousandths ÷ thousandths = thousandths
    let m = Decimal::from(line)
        .checked_mul(Decimal::from(q))
        .ok_or(ProductionError::BadQty)?
        / Decimal::from(out);
    let m = round0(m).to_i64().ok_or(ProductionError::BadQty)?;
    Ok(from_milli(m))
}

/// The extra cost of a batch size: `extra_per_batch × planned ÷ bom_output`,
/// whole piastres, half away from zero. `bom_output` ≤ 0 is
/// [`ProductionError::BadBomOutput`]; a negative `planned` is
/// [`ProductionError::BadQty`].
pub fn extra_cost(
    extra_per_batch: i64,
    planned: f64,
    bom_output: f64,
) -> Result<i64, ProductionError> {
    let (p, out) = (milli(planned), milli(bom_output));
    if out <= 0 {
        return Err(ProductionError::BadBomOutput);
    }
    if p < 0 {
        return Err(ProductionError::BadQty);
    }
    let d = Decimal::from(extra_per_batch)
        .checked_mul(Decimal::from(p))
        .ok_or(ProductionError::BadQty)?
        / Decimal::from(out);
    round0(d).to_i64().ok_or(ProductionError::BadQty)
}

/// One consumed input: quantity (base unit) and its cost at the location at
/// completion, piastres per base unit; `None` = unknown (never 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputCost {
    pub qty: f64,
    pub unit_cost: Option<Decimal>,
}

/// What a completed order cost. Every `Decimal` is at 6 dp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostOutcome {
    /// Σ qty × unit cost; `None` when any consumed input's cost is unknown.
    pub consumed: Option<Decimal>,
    /// The batch extra, whole piastres (passed through).
    pub extra: i64,
    /// `consumed + extra`; `None` when `consumed` is.
    pub total: Option<Decimal>,
    /// `total ÷ good`, 6 dp; `None` when `total` is.
    pub unit_cost: Option<Decimal>,
    /// An input's cost was unknown: the output is posted with no cost and its
    /// WAC is not blended.
    pub cost_missing: bool,
}

/// Cost a completed order. `good` ≤ 0 (in thousandths) is
/// [`ProductionError::ZeroOutput`], checked first. An input with 0 quantity
/// costs nothing whether or not its cost is known. Unit cost =
/// `(consumed + extra) ÷ good`, half away from zero at 6 dp. Show
/// `consumed`/`total` to the API with [`minor`].
pub fn cost(inputs: &[InputCost], extra: i64, good: f64) -> Result<CostOutcome, ProductionError> {
    let good_m = milli(good);
    if good_m <= 0 {
        return Err(ProductionError::ZeroOutput);
    }
    let mut consumed = Decimal::ZERO;
    let mut missing = false;
    for i in inputs {
        let q = milli(i.qty);
        if q == 0 {
            continue;
        }
        match i.unit_cost {
            Some(c) => {
                consumed = c
                    .checked_mul(dec_milli(q))
                    .and_then(|line| consumed.checked_add(line))
                    .ok_or(ProductionError::BadQty)?;
            }
            None => missing = true,
        }
    }
    if missing {
        return Ok(CostOutcome {
            consumed: None,
            extra,
            total: None,
            unit_cost: None,
            cost_missing: true,
        });
    }
    let total = consumed
        .checked_add(Decimal::from(extra))
        .ok_or(ProductionError::BadQty)?;
    let unit = (total / dec_milli(good_m))
        .round_dp_with_strategy(UNIT_COST_DP, RoundingStrategy::MidpointAwayFromZero);
    let at6 =
        |d: Decimal| d.round_dp_with_strategy(UNIT_COST_DP, RoundingStrategy::MidpointAwayFromZero);
    Ok(CostOutcome {
        consumed: Some(at6(consumed)),
        extra,
        total: Some(at6(total)),
        unit_cost: Some(unit),
        cost_missing: false,
    })
}

fn ratio4(num_m: i64, den_m: i64) -> f64 {
    if den_m <= 0 {
        return 0.0;
    }
    (Decimal::from(num_m) / Decimal::from(den_m))
        .round_dp_with_strategy(4, RoundingStrategy::MidpointAwayFromZero)
        .to_f64()
        .unwrap_or(0.0)
}

/// Yield = good ÷ planned, 4 dp (0.9 = 90 %). 0 when `planned` is 0.
#[must_use]
pub fn yield_ratio(good: f64, planned: f64) -> f64 {
    ratio4(milli(good), milli(planned))
}

/// Scrap rate = scrap ÷ (good + scrap), 4 dp. 0 when both are 0.
#[must_use]
pub fn scrap_rate(good: f64, scrap: f64) -> f64 {
    let (g, s) = (milli(good), milli(scrap));
    ratio4(s, g.saturating_add(s))
}

/// Variance = actual − expected, to the thousandth (positive = overuse).
#[must_use]
pub fn variance(expected: f64, actual: f64) -> f64 {
    from_milli(milli(actual) - milli(expected))
}

/// What a factory still has to make of a finished good:
/// `open_requests + max(par_max, par_min) − on_hand − planned`, floored at 0.
/// `par_max` `None` = the par minimum is the target. `planned` is the open
/// (draft + in-progress) orders' quantity; `open_requests` the lines of
/// requested/draft transfers with this location as source.
#[must_use]
pub fn factory_need(
    open_requests: f64,
    par_min: f64,
    par_max: Option<f64>,
    on_hand: f64,
    planned: f64,
) -> f64 {
    let target = milli(par_min).max(par_max.map_or(0, milli));
    let need = milli(open_requests) + target - milli(on_hand) - milli(planned);
    from_milli(need.max(0))
}

/// Whole batches to cover `need` (rounded up) and the quantity they make:
/// `(batches, batches × batch_qty)`. A need of 0 or less is `(0, 0)`.
/// `batch_qty` ≤ 0 is [`ProductionError::BadBomOutput`] (checked first).
pub fn batches(need: f64, batch_qty: f64) -> Result<(i32, f64), ProductionError> {
    let b = milli(batch_qty);
    if b <= 0 {
        return Err(ProductionError::BadBomOutput);
    }
    let n = milli(need);
    if n <= 0 {
        return Ok((0, 0.0));
    }
    let whole = n.checked_add(b - 1).ok_or(ProductionError::BadQty)? / b;
    let count = i32::try_from(whole).map_err(|_| ProductionError::BadQty)?;
    let made = whole.checked_mul(b).ok_or(ProductionError::BadQty)?;
    Ok((count, from_milli(made)))
}

/// Why a BOM may not be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BomGraphError {
    /// The output item is one of its own lines (400 `BOM_SELF`).
    SelfLine,
    /// Walking active BOMs from the output reaches it again (409 `BOM_CYCLE`).
    Cycle,
    /// More than [`MAX_BOM_DEPTH`] levels (409 `BOM_TOO_DEEP`).
    TooDeep,
}

impl fmt::Display for BomGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BomGraphError::SelfLine => "an item cannot be its own ingredient",
            BomGraphError::Cycle => "the recipe chain loops back on itself",
            BomGraphError::TooDeep => "the recipe chain is too deep",
        })
    }
}

impl std::error::Error for BomGraphError {}

/// Check the BOM chain below `root`. `lines_of(item)` is the item ids on the
/// lines of that item's ACTIVE BOM (empty for a raw item or one with no
/// active BOM); for `root` it is the BOM being saved. Returns the depth: 1 for
/// a BOM of raw inputs, +1 per producible level below.
///
/// [`BomGraphError::SelfLine`] when `root` is one of its own lines;
/// [`BomGraphError::Cycle`] when the walk reaches `root` again deeper down (or
/// loops elsewhere); [`BomGraphError::TooDeep`] past [`MAX_BOM_DEPTH`].
/// Deterministic: each level is walked in sorted id order.
pub fn check_bom_graph(
    root: Uuid,
    lines_of: &impl Fn(Uuid) -> Vec<Uuid>,
) -> Result<u32, BomGraphError> {
    let mut first = lines_of(root);
    first.sort_unstable();
    first.dedup();
    if first.contains(&root) {
        return Err(BomGraphError::SelfLine);
    }
    let mut path = vec![root];
    let mut heights: BTreeMap<Uuid, u32> = BTreeMap::new();
    let depth = walk(first, lines_of, &mut path, &mut heights)?;
    if depth > MAX_BOM_DEPTH {
        return Err(BomGraphError::TooDeep);
    }
    Ok(depth)
}

/// [`check_bom_graph`] over a map of each producible item to the item ids of
/// its active BOM's lines (an item missing from the map has none).
pub fn check_bom_graph_map(
    root: Uuid,
    graph: &BTreeMap<Uuid, Vec<Uuid>>,
) -> Result<u32, BomGraphError> {
    check_bom_graph(root, &|id| graph.get(&id).cloned().unwrap_or_default())
}

/// Depth of the BOM whose sorted, de-duplicated lines are `lines` (the last
/// entry of `path` owns them): 1 + the deepest producible line.
fn walk(
    lines: Vec<Uuid>,
    lines_of: &impl Fn(Uuid) -> Vec<Uuid>,
    path: &mut Vec<Uuid>,
    heights: &mut BTreeMap<Uuid, u32>,
) -> Result<u32, BomGraphError> {
    // The chain is already past the limit: stop before recursing further.
    if path.len() > MAX_BOM_DEPTH as usize + 1 {
        return Err(BomGraphError::TooDeep);
    }
    let mut deepest = 0;
    for child in lines {
        if path.contains(&child) {
            return Err(BomGraphError::Cycle);
        }
        let h = if let Some(&h) = heights.get(&child) {
            h
        } else {
            let mut sub = lines_of(child);
            sub.sort_unstable();
            sub.dedup();
            let h = if sub.is_empty() {
                0
            } else {
                path.push(child);
                let h = walk(child, sub, lines_of, path, heights);
                path.pop();
                h?
            };
            heights.insert(child, h);
            h
        };
        deepest = deepest.max(h);
    }
    Ok(1 + deepest)
}

/// Stock age with no lots: walk the item's positive inbound movements at the
/// location (`production_output`, `transfer_in`, `purchase_in`), NEWEST first,
/// until `on_hand` is covered; the date of the last one used is the oldest
/// stock still on the shelf. If the inbound total never covers `on_hand`, it
/// is the oldest date seen. `None` when `on_hand` ≤ 0 (in thousandths) or no
/// positive inbound exists. Zero and negative quantities are skipped.
#[must_use]
pub fn oldest_covering(inbound_newest_first: &[(Date, f64)], on_hand: f64) -> Option<Date> {
    let mut remaining = milli(on_hand);
    if remaining <= 0 {
        return None;
    }
    let mut oldest = None;
    for (date, qty) in inbound_newest_first {
        let q = milli(*qty);
        if q <= 0 {
            continue;
        }
        oldest = Some(*date);
        remaining -= q;
        if remaining <= 0 {
            break;
        }
    }
    oldest
}

/// The day the oldest stock must be used by: `oldest + shelf_life_days`.
#[must_use]
pub fn expires_on(oldest: Date, shelf_life_days: i32) -> Date {
    oldest
        .checked_add(Duration::days(i64::from(shelf_life_days)))
        .unwrap_or(Date::MAX)
}

/// Where a finished good stands against its shelf life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AgeState {
    Fresh,
    /// `expires_on` is today (on the shop's clock).
    ExpiringToday,
    /// `expires_on` is before today.
    Expired,
}

/// `expires_on` against `today` (both on the shop's clock).
#[must_use]
pub fn age_state(expires_on: Date, today: Date) -> AgeState {
    match expires_on.cmp(&today) {
        std::cmp::Ordering::Equal => AgeState::ExpiringToday,
        std::cmp::Ordering::Less => AgeState::Expired,
        std::cmp::Ordering::Greater => AgeState::Fresh,
    }
}

#[cfg(test)]
mod tests {
    use core::str::FromStr;

    use super::*;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn date(s: &str) -> Date {
        madar_time::wire::parse_date(s).unwrap()
    }

    fn file() -> serde_json::Value {
        serde_json::from_str(PRODUCTION).unwrap()
    }

    fn cases(key: &str) -> Vec<serde_json::Value> {
        file()[key].as_array().unwrap().clone()
    }

    fn f(v: &serde_json::Value, k: &str) -> f64 {
        v[k].as_f64().unwrap()
    }

    fn name(v: &serde_json::Value) -> String {
        v["name"].as_str().unwrap_or("").to_string()
    }

    fn err(v: &serde_json::Value) -> Option<ProductionError> {
        v["error"]
            .as_str()
            .map(|e| serde_json::from_value(serde_json::json!(e)).unwrap())
    }

    #[test]
    fn scale_vectors() {
        let all = cases("scale");
        assert!(all.len() >= 15);
        for c in all {
            let got = scale(f(&c, "line"), f(&c, "output"), f(&c, "qty"));
            match err(&c) {
                Some(e) => assert_eq!(got, Err(e), "{}", name(&c)),
                None => assert_eq!(got, Ok(f(&c, "expected")), "{}", name(&c)),
            }
        }
    }

    #[test]
    fn extra_cost_vectors() {
        for c in cases("extra_cost") {
            let got = extra_cost(
                c["extra"].as_i64().unwrap(),
                f(&c, "planned"),
                f(&c, "output"),
            );
            match err(&c) {
                Some(e) => assert_eq!(got, Err(e), "{}", name(&c)),
                None => assert_eq!(got, Ok(c["expected"].as_i64().unwrap()), "{}", name(&c)),
            }
        }
    }

    #[test]
    fn cost_vectors() {
        let opt = |v: &serde_json::Value| v.as_str().map(dec);
        for c in cases("cost") {
            let inputs: Vec<InputCost> = c["inputs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| InputCost {
                    qty: f(i, "qty"),
                    unit_cost: opt(&i["unit_cost"]),
                })
                .collect();
            let got = cost(&inputs, c["extra"].as_i64().unwrap(), f(&c, "good"));
            match err(&c) {
                Some(e) => assert_eq!(got, Err(e), "{}", name(&c)),
                None => {
                    let ok = &c["ok"];
                    let want = CostOutcome {
                        consumed: opt(&ok["consumed"]),
                        extra: ok["extra"].as_i64().unwrap(),
                        total: opt(&ok["total"]),
                        unit_cost: opt(&ok["unit_cost"]),
                        cost_missing: ok["cost_missing"].as_bool().unwrap(),
                    };
                    assert_eq!(got, Ok(want), "{}", name(&c));
                }
            }
        }
    }

    #[test]
    fn minor_vectors() {
        for c in cases("minor") {
            let d = c["d"].as_str().unwrap();
            assert_eq!(minor(dec(d)), c["expected"].as_i64().unwrap(), "{d}");
        }
    }

    #[test]
    fn ratio_and_variance_vectors() {
        for c in cases("ratios") {
            let (g, p, s) = (f(&c, "good"), f(&c, "planned"), f(&c, "scrap"));
            assert_eq!(
                yield_ratio(g, p),
                f(&c, "yield_ratio"),
                "yield: {}",
                name(&c)
            );
            assert_eq!(scrap_rate(g, s), f(&c, "scrap_rate"), "scrap: {}", name(&c));
        }
        for c in cases("variance") {
            assert_eq!(
                variance(f(&c, "expected"), f(&c, "actual")),
                f(&c, "variance"),
                "{}",
                name(&c)
            );
        }
    }

    #[test]
    fn factory_need_vectors() {
        for c in cases("factory_need") {
            let got = factory_need(
                f(&c, "open_requests"),
                f(&c, "par_min"),
                c["par_max"].as_f64(),
                f(&c, "on_hand"),
                f(&c, "planned"),
            );
            assert_eq!(got, f(&c, "expected"), "{}", name(&c));
        }
    }

    #[test]
    fn batches_vectors() {
        for c in cases("batches") {
            let got = batches(f(&c, "need"), f(&c, "batch_qty"));
            match err(&c) {
                Some(e) => assert_eq!(got, Err(e), "{}", name(&c)),
                None => {
                    let ok = c["ok"].as_array().unwrap();
                    let want = (
                        i32::try_from(ok[0].as_i64().unwrap()).unwrap(),
                        ok[1].as_f64().unwrap(),
                    );
                    assert_eq!(got, Ok(want), "{}", name(&c));
                }
            }
        }
    }

    #[test]
    fn bom_graph_vectors() {
        for c in cases("bom_graph") {
            let uid = |s: &str| Uuid::parse_str(s).unwrap();
            let graph: BTreeMap<Uuid, Vec<Uuid>> = c["graph"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    (
                        uid(k),
                        v.as_array()
                            .unwrap()
                            .iter()
                            .map(|x| uid(x.as_str().unwrap()))
                            .collect(),
                    )
                })
                .collect();
            let root = uid(c["root"].as_str().unwrap());
            let got = check_bom_graph_map(root, &graph);
            match c["error"].as_str() {
                Some(e) => {
                    let want: BomGraphError = serde_json::from_value(serde_json::json!(e)).unwrap();
                    assert_eq!(got, Err(want), "{}", name(&c));
                }
                None => assert_eq!(
                    got,
                    Ok(u32::try_from(c["depth"].as_u64().unwrap()).unwrap()),
                    "{}",
                    name(&c)
                ),
            }
        }
    }

    #[test]
    fn stock_age_vectors() {
        for c in cases("oldest_covering") {
            let inbound: Vec<(Date, f64)> = c["inbound"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| (date(i["date"].as_str().unwrap()), f(i, "qty")))
                .collect();
            let got = oldest_covering(&inbound, f(&c, "on_hand"));
            assert_eq!(got, c["expected"].as_str().map(date), "{}", name(&c));
        }
        for c in cases("expires_on") {
            let got = expires_on(
                date(c["oldest"].as_str().unwrap()),
                i32::try_from(c["shelf_life_days"].as_i64().unwrap()).unwrap(),
            );
            assert_eq!(got, date(c["expected"].as_str().unwrap()));
        }
        for c in cases("age_state") {
            let got = age_state(
                date(c["expires_on"].as_str().unwrap()),
                date(c["today"].as_str().unwrap()),
            );
            let want: AgeState = serde_json::from_value(c["expected"].clone()).unwrap();
            assert_eq!(got, want);
        }
    }
}
