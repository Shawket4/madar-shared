//! A supplier's price list: which line prices an order line, what the line
//! costs, and when the goods are due (RELEASE-D-DESIGN.md §4.4, §4.7).
//!
//! The rule is **priority picks the supplier, price decides only within one
//! supplier**: the order's best line by priority fixes the supplier, then that
//! supplier's cheapest valid line prices the order (Delta Mills at priority 1
//! beats the cheaper Cairo Mills at priority 2). A typed price is never
//! overwritten and an item with no line falls back to its last price; those
//! two are the server's business, this module only picks and costs.
//!
//! Money is exact: a line holds piastres per PURCHASE unit (`price_exact`, 8
//! dp); [`Picked::price_per_stock_unit`] divides it by the units per purchase
//! unit, half away from zero at 8 dp. Minimum quantities are compared in
//! stock units (`min_qty × units_per_purchase_unit`, no division), so a line
//! whose minimum is 8 sacks of 50 kg qualifies at exactly 400 kg.
//!
//! The API bodies carry plain JSON numbers (`f64`) for quantities and prices,
//! as the rest of the purchasing API does; the rule types use [`Decimal`].
//!
//! Pinned by `vectors/price_list_vectors.json` (hand-computed).

use madar_time::{Date, Duration, OffsetDateTime};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

/// The file, for consumer tests.
pub const PRICE_LIST_VECTORS: &str = include_str!("../vectors/price_list_vectors.json");

/// Decimals of an exact price.
pub const PRICE_DP: u32 = 8;

/// One supplier price line, as the rule reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceLineCandidate {
    pub id: Uuid,
    pub supplier_id: Uuid,
    pub purchase_unit: String,
    /// Stock units per purchase unit; above 0.
    pub units_per_purchase_unit: Decimal,
    /// The smallest order this price holds for, in the purchase unit.
    pub min_qty: Decimal,
    /// Piastres per purchase unit (8 dp).
    pub price_exact: Decimal,
    pub valid_from: Option<Date>,
    pub valid_to: Option<Date>,
    pub lead_days: Option<i32>,
    /// 1 is the first choice; lower wins.
    pub priority: i32,
    pub is_active: bool,
}

/// What an order line asks of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceAsk {
    /// The order line's quantity in STOCK units.
    pub qty_stock: Decimal,
    pub date: Date,
    /// Only this supplier's lines (the order already has a supplier).
    pub supplier_id: Option<Uuid>,
}

/// The line that won, with what a caller needs to price and date the order.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub line_id: Uuid,
    pub supplier_id: Uuid,
    pub purchase_unit: String,
    pub units_per_purchase_unit: Decimal,
    pub min_qty: Decimal,
    pub price_exact: Decimal,
    /// `price_exact / units_per_purchase_unit`, 8 dp half away from zero.
    pub price_per_stock_unit: Decimal,
    pub lead_days: Option<i32>,
}

/// Piastres per stock unit of one line.
fn per_stock_unit(line: &PriceLineCandidate) -> Decimal {
    (line.price_exact / line.units_per_purchase_unit)
        .round_dp_with_strategy(PRICE_DP, RoundingStrategy::MidpointAwayFromZero)
}

/// A line's minimum in stock units.
fn min_stock(line: &PriceLineCandidate) -> Decimal {
    line.min_qty * line.units_per_purchase_unit
}

fn qualifies(line: &PriceLineCandidate, ask: &PriceAsk) -> bool {
    line.is_active
        && line.units_per_purchase_unit > Decimal::ZERO
        && line.valid_from.is_none_or(|f| f <= ask.date)
        && line.valid_to.is_none_or(|t| ask.date <= t)
        && min_stock(line) <= ask.qty_stock
        && ask.supplier_id.is_none_or(|s| s == line.supplier_id)
}

/// The line that prices an order line, or `None` when no line applies.
///
/// Keeps active lines valid on `ask.date` (both bounds inclusive, each
/// optional) whose minimum is met, and, when `ask.supplier_id` is given, only
/// that supplier's. They are ranked by priority (lowest first), then the
/// larger minimum (in stock units), then the lower price per stock unit, then
/// the line id, so the answer never depends on input order. The first line's
/// supplier is locked, and that supplier's line with the lowest price per
/// stock unit wins (ties: the larger minimum, then the id).
pub fn pick(lines: &[PriceLineCandidate], ask: &PriceAsk) -> Option<Picked> {
    let ok: Vec<(&PriceLineCandidate, Decimal)> = lines
        .iter()
        .filter(|l| qualifies(l, ask))
        .map(|l| (l, per_stock_unit(l)))
        .collect();
    let first = ok.iter().min_by(|a, b| {
        a.0.priority
            .cmp(&b.0.priority)
            .then_with(|| min_stock(b.0).cmp(&min_stock(a.0)))
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.0.id.cmp(&b.0.id))
    })?;
    let supplier = first.0.supplier_id;
    let (line, pps) = ok
        .iter()
        .filter(|(l, _)| l.supplier_id == supplier)
        .min_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| min_stock(b.0).cmp(&min_stock(a.0)))
                .then_with(|| a.0.id.cmp(&b.0.id))
        })?;
    Some(Picked {
        line_id: line.id,
        supplier_id: line.supplier_id,
        purchase_unit: line.purchase_unit.clone(),
        units_per_purchase_unit: line.units_per_purchase_unit,
        min_qty: line.min_qty,
        price_exact: line.price_exact,
        price_per_stock_unit: *pps,
        lead_days: line.lead_days,
    })
}

/// Whole piastres for an order line of `qty` PO units, each PO unit holding
/// `units_per_po_unit` stock units: `price_per_stock_unit × qty ×
/// units_per_po_unit`, rounded ONCE, half away from zero. 0 on overflow.
pub fn line_cost(picked: &Picked, qty: Decimal, units_per_po_unit: Decimal) -> i64 {
    use rust_decimal::prelude::ToPrimitive;
    picked
        .price_per_stock_unit
        .checked_mul(qty)
        .and_then(|v| v.checked_mul(units_per_po_unit))
        .and_then(|v| {
            v.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
                .to_i64()
        })
        .unwrap_or(0)
}

/// When an order is due: the order date plus the longest lead time among its
/// lines, else plus the supplier's own lead time, else `None`. Negative lead
/// times are ignored (a line with one counts as having none).
pub fn expected_date(
    order_date: Date,
    line_lead_days: &[i32],
    supplier_lead_days: Option<i32>,
) -> Option<Date> {
    let days = line_lead_days
        .iter()
        .copied()
        .filter(|d| *d >= 0)
        .max()
        .or(supplier_lead_days.filter(|d| *d >= 0))?;
    order_date.checked_add(Duration::days(i64::from(days)))
}

// --------------------------------------------------------------------------
// API bodies
// --------------------------------------------------------------------------

/// A PATCH field that can be set, cleared (`null`) or left out: `Some(None)`
/// is an explicit null. Use as
/// `#[serde(default, deserialize_with = "double_option")]`.
pub fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// [`double_option`] for a date written `YYYY-MM-DD`.
pub mod date_double_option {
    use madar_time::Date;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<Option<Date>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(Some(d)) => s.serialize_some(&madar_time::wire::date(*d)),
            _ => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Date>>, D::Error> {
        match Option::<std::borrow::Cow<'de, str>>::deserialize(d)? {
            None => Ok(Some(None)),
            Some(s) => madar_time::wire::parse_date(&s)
                .map(|d| Some(Some(d)))
                .ok_or_else(|| {
                    serde::de::Error::custom(format_args!("not a YYYY-MM-DD date: {s:?}"))
                }),
        }
    }
}

/// [`double_option`] for an instant written RFC 3339 (UTC, `Z`).
pub mod instant_double_option {
    use madar_time::OffsetDateTime;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        v: &Option<Option<OffsetDateTime>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match v {
            Some(Some(d)) => s.serialize_some(&madar_time::wire::rfc3339_z(*d)),
            _ => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<OffsetDateTime>>, D::Error> {
        match Option::<std::borrow::Cow<'de, str>>::deserialize(d)? {
            None => Ok(Some(None)),
            Some(s) => madar_time::wire::parse_instant(&s)
                .map(|d| Some(Some(d)))
                .ok_or_else(|| {
                    serde::de::Error::custom(format_args!("not an RFC 3339 instant: {s:?}"))
                }),
        }
    }
}

/// One supplier price line (`GET /orgs/{org}/price-lines`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierPriceLine {
    pub id: Uuid,
    pub org_id: Uuid,
    pub supplier_id: Uuid,
    #[serde(default)]
    pub supplier_name: Option<String>,
    pub org_ingredient_id: Uuid,
    #[serde(default)]
    pub ingredient_name: Option<String>,
    /// The item's stock unit.
    #[serde(default)]
    pub unit: Option<String>,
    pub purchase_unit: String,
    /// Stock units per purchase unit.
    pub units_per_purchase_unit: f64,
    /// In the purchase unit.
    pub min_qty: f64,
    /// Piastres per purchase unit (8 dp).
    pub price_exact: f64,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_from: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_to: Option<Date>,
    #[serde(default)]
    pub lead_days: Option<i32>,
    pub priority: i32,
    #[serde(default)]
    pub supplier_code: Option<String>,
    pub is_active: bool,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub updated_at: OffsetDateTime,
}

/// `POST /orgs/{org}/price-lines`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreatePriceLineRequest {
    pub supplier_id: Uuid,
    pub org_ingredient_id: Uuid,
    pub purchase_unit: String,
    /// The server derives it for a known unit, or from the item's pack, as a
    /// PO line does.
    #[serde(default)]
    pub units_per_purchase_unit: Option<f64>,
    /// Default 0.
    #[serde(default)]
    pub min_qty: Option<f64>,
    /// Piastres per purchase unit.
    pub price_exact: f64,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_from: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_to: Option<Date>,
    #[serde(default)]
    pub lead_days: Option<i32>,
    /// Default 1.
    #[serde(default)]
    pub priority: Option<i32>,
    #[serde(default)]
    pub supplier_code: Option<String>,
    /// Makes a retried create idempotent.
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// `PATCH /price-lines/{id}`: a field left out is unchanged; a nullable field
/// sent as `null` is cleared.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdatePriceLineRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchase_unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units_per_purchase_unit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_qty: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_exact: Option<f64>,
    #[serde(
        default,
        deserialize_with = "date_double_option::deserialize",
        serialize_with = "date_double_option::serialize",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_from: Option<Option<Date>>,
    #[serde(
        default,
        deserialize_with = "date_double_option::deserialize",
        serialize_with = "date_double_option::serialize",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub valid_to: Option<Option<Date>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<i32>))]
    pub lead_days: Option<Option<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub supplier_code: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

/// `GET /orgs/{org}/price-lines?supplier_id&org_ingredient_id&include_inactive`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct PriceLinesQuery {
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default)]
    pub org_ingredient_id: Option<Uuid>,
    /// Default false: switched-off lines are hidden.
    #[serde(default)]
    pub include_inactive: Option<bool>,
}

/// `GET /orgs/{org}/price?org_ingredient_id&qty&purchase_unit&supplier_id&date`.
/// `qty` is in `purchase_unit`; `date` defaults to today in the org's zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct PriceQuery {
    pub org_ingredient_id: Uuid,
    pub qty: f64,
    pub purchase_unit: String,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    pub date: Option<Date>,
}

/// Where a quoted price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    /// A supplier price line.
    PriceList,
    /// The item's last purchase price (no line applies).
    LastPrice,
    /// No price known.
    None,
}

/// The answer to [`PriceQuery`]. Everything but `source` is absent when it
/// does not apply (`none` carries nothing else).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PriceQuote {
    pub source: PriceSource,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default)]
    pub supplier_name: Option<String>,
    #[serde(default)]
    pub price_line_id: Option<Uuid>,
    #[serde(default)]
    pub purchase_unit: Option<String>,
    #[serde(default)]
    pub units_per_purchase_unit: Option<f64>,
    #[serde(default)]
    pub min_qty: Option<f64>,
    /// Piastres per purchase unit.
    #[serde(default)]
    pub price_exact: Option<f64>,
    /// Piastres per stock unit.
    #[serde(default)]
    pub price_per_stock_unit: Option<f64>,
    #[serde(default)]
    pub lead_days: Option<i32>,
    #[serde(default)]
    pub supplier_code: Option<String>,
}

/// A PO line's `price_source`: `auto` follows the price list (re-priced when
/// the quantity changes), `typed` is the user's own price and is never
/// overwritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LinePriceSource {
    Auto,
    #[default]
    Typed,
}

impl LinePriceSource {
    /// The column's text.
    pub fn as_str(self) -> &'static str {
        match self {
            LinePriceSource::Auto => "auto",
            LinePriceSource::Typed => "typed",
        }
    }
}

impl core::str::FromStr for LinePriceSource {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "auto" => Ok(LinePriceSource::Auto),
            "typed" => Ok(LinePriceSource::Typed),
            other => Err(format!("unknown price source '{other}'")),
        }
    }
}

#[cfg(test)]
mod tests {
    use core::str::FromStr;
    use std::collections::HashMap;

    use super::*;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn day(s: &str) -> Date {
        madar_time::wire::parse_date(s).unwrap()
    }

    fn uid(s: &str) -> Uuid {
        Uuid::parse_str(s).unwrap()
    }

    #[derive(Deserialize)]
    struct LineJson {
        id: String,
        supplier_id: String,
        purchase_unit: String,
        units_per_purchase_unit: String,
        min_qty: String,
        price_exact: String,
        valid_from: Option<String>,
        valid_to: Option<String>,
        lead_days: Option<i32>,
        priority: i32,
        is_active: bool,
    }

    impl LineJson {
        fn candidate(&self) -> PriceLineCandidate {
            PriceLineCandidate {
                id: uid(&self.id),
                supplier_id: uid(&self.supplier_id),
                purchase_unit: self.purchase_unit.clone(),
                units_per_purchase_unit: dec(&self.units_per_purchase_unit),
                min_qty: dec(&self.min_qty),
                price_exact: dec(&self.price_exact),
                valid_from: self.valid_from.as_deref().map(day),
                valid_to: self.valid_to.as_deref().map(day),
                lead_days: self.lead_days,
                priority: self.priority,
                is_active: self.is_active,
            }
        }
    }

    #[derive(Deserialize)]
    struct PickCase {
        name: String,
        set: String,
        qty_stock: String,
        date: String,
        supplier_id: Option<String>,
        /// The winning line's id; `None` = no line applies.
        expected_line: Option<String>,
        expected_price_per_stock_unit: Option<String>,
    }

    #[derive(Deserialize)]
    struct CostCase {
        name: String,
        price_exact: String,
        units_per_purchase_unit: String,
        qty: String,
        units_per_po_unit: String,
        expected_price_per_stock_unit: String,
        expected: i64,
    }

    #[derive(Deserialize)]
    struct DateCase {
        name: String,
        order_date: String,
        line_lead_days: Vec<i32>,
        supplier_lead_days: Option<i32>,
        expected: Option<String>,
    }

    #[derive(Deserialize)]
    struct Vectors {
        sets: HashMap<String, Vec<LineJson>>,
        pick: Vec<PickCase>,
        line_cost: Vec<CostCase>,
        expected_date: Vec<DateCase>,
    }

    #[test]
    fn price_list_vectors() {
        let v: Vectors = serde_json::from_str(PRICE_LIST_VECTORS).unwrap();
        for c in &v.pick {
            let lines: Vec<PriceLineCandidate> =
                v.sets[&c.set].iter().map(LineJson::candidate).collect();
            let ask = PriceAsk {
                qty_stock: dec(&c.qty_stock),
                date: day(&c.date),
                supplier_id: c.supplier_id.as_deref().map(uid),
            };
            let got = pick(&lines, &ask);
            assert_eq!(
                got.as_ref().map(|p| p.line_id),
                c.expected_line.as_deref().map(uid),
                "{}",
                c.name
            );
            assert_eq!(
                got.as_ref().map(|p| p.price_per_stock_unit),
                c.expected_price_per_stock_unit.as_deref().map(dec),
                "{}",
                c.name
            );
            // The supplier is the winning line's, never another's.
            if let Some(p) = &got {
                let line = lines.iter().find(|l| l.id == p.line_id).unwrap();
                assert_eq!(p.supplier_id, line.supplier_id, "{}", c.name);
                assert_eq!(p.lead_days, line.lead_days, "{}", c.name);
            }
        }
        for c in &v.line_cost {
            let picked = Picked {
                line_id: Uuid::nil(),
                supplier_id: Uuid::nil(),
                purchase_unit: String::new(),
                units_per_purchase_unit: dec(&c.units_per_purchase_unit),
                min_qty: Decimal::ZERO,
                price_exact: dec(&c.price_exact),
                price_per_stock_unit: (dec(&c.price_exact) / dec(&c.units_per_purchase_unit))
                    .round_dp_with_strategy(PRICE_DP, RoundingStrategy::MidpointAwayFromZero),
                lead_days: None,
            };
            assert_eq!(
                picked.price_per_stock_unit,
                dec(&c.expected_price_per_stock_unit),
                "{}",
                c.name
            );
            assert_eq!(
                line_cost(&picked, dec(&c.qty), dec(&c.units_per_po_unit)),
                c.expected,
                "{}",
                c.name
            );
        }
        for c in &v.expected_date {
            assert_eq!(
                expected_date(day(&c.order_date), &c.line_lead_days, c.supplier_lead_days),
                c.expected.as_deref().map(day),
                "{}",
                c.name
            );
        }
    }

    #[test]
    fn input_order_never_decides() {
        let v: Vectors = serde_json::from_str(PRICE_LIST_VECTORS).unwrap();
        for c in &v.pick {
            let mut lines: Vec<PriceLineCandidate> =
                v.sets[&c.set].iter().map(LineJson::candidate).collect();
            let ask = PriceAsk {
                qty_stock: dec(&c.qty_stock),
                date: day(&c.date),
                supplier_id: c.supplier_id.as_deref().map(uid),
            };
            let forward = pick(&lines, &ask).map(|p| p.line_id);
            lines.reverse();
            assert_eq!(pick(&lines, &ask).map(|p| p.line_id), forward, "{}", c.name);
        }
    }

    #[test]
    fn update_body_tells_null_from_absent() {
        let r: UpdatePriceLineRequest =
            serde_json::from_str(r#"{"valid_to":null,"lead_days":3,"min_qty":2}"#).unwrap();
        assert_eq!(r.valid_to, Some(None));
        assert_eq!(r.valid_from, None);
        assert_eq!(r.lead_days, Some(Some(3)));
        assert_eq!(r.supplier_code, None);
        let r: UpdatePriceLineRequest =
            serde_json::from_str(r#"{"valid_from":"2026-12-01","supplier_code":null}"#).unwrap();
        assert_eq!(r.valid_from, Some(Some(day("2026-12-01"))));
        assert_eq!(r.supplier_code, Some(None));
    }

    #[test]
    fn quote_and_source_wire_names() {
        let q = PriceQuote {
            source: PriceSource::LastPrice,
            supplier_id: None,
            supplier_name: None,
            price_line_id: None,
            purchase_unit: None,
            units_per_purchase_unit: None,
            min_qty: None,
            price_exact: Some(150000.0),
            price_per_stock_unit: None,
            lead_days: None,
            supplier_code: None,
        };
        let j = serde_json::to_value(&q).unwrap();
        assert_eq!(j["source"], "last_price");
        assert_eq!(j["price_exact"], 150000.0);
        assert_eq!(
            serde_json::to_value(PriceSource::PriceList).unwrap(),
            "price_list"
        );
        assert_eq!(serde_json::to_value(LinePriceSource::Auto).unwrap(), "auto");
        assert_eq!(
            "typed".parse::<LinePriceSource>(),
            Ok(LinePriceSource::Typed)
        );
    }
}
