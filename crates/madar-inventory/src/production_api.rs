//! The request and response bodies of the factory production endpoints
//! (Release D, `d-factory.md` C4.1). Quantities are in the item's base stock
//! unit; whole money figures are integer piastres (`i64`); a unit cost is
//! piastres per base unit as an `f64` (6 dp) and `None` = unknown, never 0.
//! Dates are `YYYY-MM-DD` on the shop's clock, instants RFC 3339.
//!
//! In an update request, `x?: T | null` is `Option<Option<T>>`: absent = leave
//! it, `null` = clear it, a value = set it.
//!
//! With the `utoipa` feature each type is also the backend's OpenAPI schema.

use madar_time::{Date, OffsetDateTime};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::api::BranchKind;
use crate::production::AgeState;

/// `Some(None)` for a present `null`, `Some(Some(v))` for a value; with
/// `#[serde(default)]` an absent field stays `None`.
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// [`double_option`] for a `YYYY-MM-DD` date, and its writer.
mod double_date {
    use madar_time::Date;
    use serde::{Deserialize, Deserializer, Serializer};

    #[allow(
        clippy::option_option,
        reason = "absent / null / value are three different requests"
    )]
    pub fn serialize<S: Serializer>(v: &Option<Option<Date>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(Some(d)) => s.serialize_some(&madar_time::wire::date(*d)),
            Some(None) | None => s.serialize_none(),
        }
    }

    #[allow(
        clippy::option_option,
        reason = "absent / null / value are three different requests"
    )]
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

/// Who did a step and when.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionStamp {
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub at: OffsetDateTime,
    pub by: Uuid,
    pub by_name: String,
}

/// A warehouse and whether it makes goods.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionLocation {
    pub branch_id: Uuid,
    pub name: String,
    pub kind: BranchKind,
    pub produces: bool,
    /// Draft + in-progress orders.
    pub open_orders: i64,
}

/// `PUT /production/branches/{branch_id}/produces`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SetProducesRequest {
    pub produces: bool,
}

/// The active BOM at a glance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BomSummary {
    pub id: Uuid,
    pub version: i32,
    pub output_qty: f64,
    pub extra_cost_per_batch: i64,
    pub ingredients_cost: Option<i64>,
    pub batch_cost: Option<i64>,
    pub cost_missing: bool,
}

/// A producible item (or a candidate for one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionProduct {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub category_name: Option<String>,
    pub is_producible: bool,
    pub shelf_life_days: Option<i32>,
    pub active_bom: Option<BomSummary>,
    pub versions: i32,
}

/// `PATCH /production/items/{org_ingredient_id}`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateProductionItemRequest {
    #[serde(default)]
    pub is_producible: Option<bool>,
    /// `null` clears the shelf life; absent leaves it.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable, value_type = Option<i32>))]
    pub shelf_life_days: Option<Option<i32>>,
}

/// One BOM line as sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BomLineInput {
    pub org_ingredient_id: Uuid,
    pub quantity: f64,
    /// Any unit of the item's family; normalised and yield-grossed server-side.
    pub unit: String,
}

/// `POST /production/orgs/{org_id}/boms` (version 1, active).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateBomRequest {
    pub output_item_id: Uuid,
    pub output_qty: f64,
    /// Piastres per batch; absent = 0.
    #[serde(default)]
    pub extra_cost_per_batch: Option<i64>,
    /// `null` clears the item's shelf life; absent leaves it.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable, value_type = Option<i32>))]
    pub shelf_life_days: Option<Option<i32>>,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<BomLineInput>,
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// `POST /production/boms/{id}/versions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateBomVersionRequest {
    pub output_qty: f64,
    #[serde(default)]
    pub extra_cost_per_batch: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<BomLineInput>,
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// `PATCH /production/boms/{id}`. `is_active: true` activates this version
/// and deactivates the others.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateBomRequest {
    #[serde(default)]
    pub is_active: Option<bool>,
    /// `null` clears the note; absent leaves it.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable, value_type = Option<String>))]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionBomLine {
    pub id: Uuid,
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub quantity: f64,
    pub position: i32,
    /// The input is itself a made item (a prep item).
    pub is_producible: bool,
    pub unit_cost: Option<f64>,
    pub line_cost: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionBom {
    pub id: Uuid,
    pub org_id: Uuid,
    pub output_item_id: Uuid,
    pub output_name: String,
    pub unit: String,
    pub version: i32,
    pub is_active: bool,
    pub output_qty: f64,
    pub extra_cost_per_batch: i64,
    pub note: Option<String>,
    pub shelf_life_days: Option<i32>,
    pub lines: Vec<ProductionBomLine>,
    pub ingredients_cost: Option<i64>,
    pub batch_cost: Option<i64>,
    pub cost_missing: bool,
    pub created: ProductionStamp,
}

/// Where a production order stands. Cancelled and voided are final, as is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ProductionOrderStatus {
    /// Planned; inputs prefilled from the BOM, still editable.
    Draft,
    /// Started; inputs frozen, good and scrap may be saved.
    InProgress,
    /// Completed: stock posted.
    Done,
    Cancelled,
    /// A done order reversed within 24 hours.
    Voided,
}

impl ProductionOrderStatus {
    /// The Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            ProductionOrderStatus::Draft => "draft",
            ProductionOrderStatus::InProgress => "in_progress",
            ProductionOrderStatus::Done => "done",
            ProductionOrderStatus::Cancelled => "cancelled",
            ProductionOrderStatus::Voided => "voided",
        }
    }
}

impl std::str::FromStr for ProductionOrderStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(ProductionOrderStatus::Draft),
            "in_progress" => Ok(ProductionOrderStatus::InProgress),
            "done" => Ok(ProductionOrderStatus::Done),
            "cancelled" => Ok(ProductionOrderStatus::Cancelled),
            "voided" => Ok(ProductionOrderStatus::Voided),
            other => Err(format!("unknown production order status '{other}'")),
        }
    }
}

/// So a backend can read the status column as text.
impl TryFrom<String> for ProductionOrderStatus {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

/// `POST /production/branches/{branch_id}/orders` (draft).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateProductionOrderRequest {
    pub output_item_id: Uuid,
    pub planned_qty: f64,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// An input quantity set by hand. An id not on the order adds it
/// (`from_bom = false`); 0 on an added one removes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionInputEdit {
    pub org_ingredient_id: Uuid,
    pub actual_qty: f64,
}

/// `PATCH /production/orders/{id}`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateProductionOrderRequest {
    /// Draft only; re-scales the inputs.
    #[serde(default)]
    pub planned_qty: Option<f64>,
    /// `null` clears the due date; absent leaves it.
    #[serde(default, with = "double_date", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "utoipa", schema(nullable, value_type = Option<String>, format = Date))]
    pub due_date: Option<Option<Date>>,
    /// `null` clears the note; absent leaves it.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable, value_type = Option<String>))]
    pub note: Option<Option<String>>,
    /// In progress only.
    #[serde(default)]
    pub inputs: Option<Vec<ProductionInputEdit>>,
    /// In progress only; saved, not posted.
    #[serde(default)]
    pub good_qty: Option<f64>,
    /// In progress only; saved, not posted.
    #[serde(default)]
    pub scrap_qty: Option<f64>,
}

/// `POST /production/orders/{id}/preview` and `/complete`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CompleteProductionRequest {
    pub good_qty: f64,
    #[serde(default)]
    pub scrap_qty: f64,
    #[serde(default)]
    pub inputs: Option<Vec<ProductionInputEdit>>,
    /// Also open a draft order for what is still missing.
    #[serde(default)]
    pub plan_shortfall: bool,
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// `POST /production/orders/{id}/cancel`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CancelProductionRequest {
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /production/orders/{id}/void`. The note is required and non-blank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VoidProductionRequest {
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionOrderInput {
    pub id: Uuid,
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    /// The BOM line per batch, frozen on the order; `None` on an added input.
    pub bom_qty: Option<f64>,
    pub expected_qty: f64,
    pub actual_qty: f64,
    pub from_bom: bool,
    /// At the location, while the order is open.
    pub on_hand: Option<f64>,
    /// `max(0, actual − on_hand)`, while open.
    pub short: Option<f64>,
    /// Current while open; frozen once done.
    pub unit_cost: Option<f64>,
    /// `actual × unit_cost`, piastres.
    pub value: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionOrder {
    pub id: Uuid,
    pub org_id: Uuid,
    pub branch_id: Uuid,
    pub branch_name: String,
    pub number: i32,
    /// `PR-14`.
    pub reference: String,
    pub status: ProductionOrderStatus,
    pub output_item_id: Uuid,
    pub output_name: String,
    pub unit: String,
    pub bom_id: Uuid,
    pub bom_version: i32,
    pub bom_output_qty: f64,
    pub extra_cost_per_batch: i64,
    pub planned_qty: f64,
    pub good_qty: Option<f64>,
    pub scrap_qty: Option<f64>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    pub note: Option<String>,
    pub consumed_cost: Option<i64>,
    pub extra_cost: Option<i64>,
    pub total_cost: Option<i64>,
    pub unit_cost: Option<f64>,
    pub cost_missing: bool,
    /// good ÷ planned.
    pub yield_ratio: Option<f64>,
    /// scrap ÷ (good + scrap).
    pub scrap_rate: Option<f64>,
    /// Open orders: Σ expected × current cost + extra × planned ÷ output;
    /// frozen once done.
    pub planned_batch_cost: Option<i64>,
    /// Empty in lists.
    pub inputs: Vec<ProductionOrderInput>,
    pub created: ProductionStamp,
    pub started: Option<ProductionStamp>,
    pub completed: Option<ProductionStamp>,
    pub cancelled: Option<ProductionStamp>,
    pub voided: Option<ProductionStamp>,
    pub void_note: Option<String>,
    /// Completed + 24 h (done orders only).
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub void_until: Option<OffsetDateTime>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub made_on: Option<Date>,
    /// `made_on + shelf_life_days`.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub expires_on: Option<Date>,
    /// The order this one was opened for after a short completion.
    pub shortfall_of: Option<Uuid>,
}

/// One input in a preview: what the BOM expects against what is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionVarianceRow {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    /// BOM × (good + scrap) ÷ output.
    pub expected_qty: f64,
    pub actual_qty: f64,
    /// actual − expected.
    pub variance: f64,
    pub variance_value: Option<i64>,
    pub on_hand: f64,
    pub short: f64,
    pub unit_cost: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProductionWarningCode {
    InputShort,
    BelowZero,
    CostMissing,
    Overuse,
    Underuse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionWarning {
    pub code: ProductionWarningCode,
    pub org_ingredient_id: Option<Uuid>,
    pub name: Option<String>,
    pub qty: Option<f64>,
}

/// What completing would do; writes nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionPreview {
    pub planned_qty: f64,
    pub good_qty: f64,
    pub scrap_qty: f64,
    pub consumed_cost: Option<i64>,
    pub extra_cost: i64,
    pub total_cost: Option<i64>,
    pub unit_cost: Option<f64>,
    pub cost_missing: bool,
    /// Planned batch cost ÷ planned.
    pub planned_unit_cost: Option<f64>,
    pub yield_ratio: f64,
    pub scrap_rate: f64,
    pub inputs: Vec<ProductionVarianceRow>,
    pub warnings: Vec<ProductionWarning>,
    /// `max(0, planned − good − scrap)`.
    pub shortfall_qty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionCompleted {
    pub order: ProductionOrder,
    pub warnings: Vec<ProductionWarning>,
    pub shortfall_order: Option<ProductionOrder>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MadeTodayRow {
    pub output_item_id: Uuid,
    pub name: String,
    pub unit: String,
    pub good_qty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FinishedGoodRow {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub on_hand: f64,
    pub par_min: f64,
    pub par_max: Option<f64>,
    pub low: bool,
    pub unit_cost: Option<f64>,
    pub shelf_life_days: Option<i32>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub oldest_in_on: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub expires_on: Option<Date>,
    pub age_state: Option<AgeState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ShortageRow {
    pub order_id: Option<Uuid>,
    pub reference: Option<String>,
    pub output_item_id: Uuid,
    pub output_name: String,
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub need: f64,
    pub on_hand: f64,
    pub short: f64,
}

/// `GET /production/branches/{branch_id}/today`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FactoryToday {
    pub branch_id: Uuid,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// Draft + in-progress due today, overdue or undated; no inputs.
    pub due: Vec<ProductionOrder>,
    pub in_progress: i64,
    pub made_today: Vec<MadeTodayRow>,
    pub made_today_total: f64,
    pub finished_goods: Vec<FinishedGoodRow>,
    /// Inputs short for open orders, else for one batch of each low good.
    pub shortages: Vec<ShortageRow>,
    /// Transfers `requested` with this location as source.
    pub requests_waiting: i64,
    /// Transfers `draft` with this location as source.
    pub dispatch_queue: i64,
    /// `expiring_today` or `expired`.
    pub expiring: Vec<FinishedGoodRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PlanShort {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub need: f64,
    pub available: f64,
    pub short: f64,
}

/// One row of `GET /production/branches/{branch_id}/plan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductionPlanRow {
    pub output_item_id: Uuid,
    pub name: String,
    pub unit: String,
    pub bom_id: Uuid,
    pub bom_version: i32,
    pub batch_qty: f64,
    pub on_hand: f64,
    pub par_min: f64,
    pub par_max: Option<f64>,
    pub open_requests: f64,
    pub planned: f64,
    pub need: f64,
    pub batches: i32,
    pub suggested: f64,
    pub shortages: Vec<PlanShort>,
}

/// One row of `GET /production/branches/{branch_id}/stock-age`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockAgeRow {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub on_hand: f64,
    pub shelf_life_days: i32,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub oldest_in_on: Date,
    pub age_days: i32,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub expires_on: Date,
    pub age_state: AgeState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct YieldReportRow {
    pub output_item_id: Uuid,
    pub name: String,
    pub unit: String,
    pub orders: i64,
    pub planned: f64,
    pub good: f64,
    pub scrap: f64,
    pub yield_ratio: f64,
    pub scrap_rate: f64,
    pub total_cost: Option<i64>,
    pub avg_unit_cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VarianceReportRow {
    pub output_item_id: Uuid,
    pub output_name: String,
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub orders: i64,
    pub expected: f64,
    pub actual: f64,
    pub variance: f64,
    pub variance_value: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CostTrendReportRow {
    pub order_id: Uuid,
    pub reference: String,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub completed_on: Date,
    pub output_item_id: Uuid,
    pub name: String,
    pub unit: String,
    pub good_qty: f64,
    pub unit_cost: Option<f64>,
    pub cost_missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ConsumptionReportRow {
    pub org_ingredient_id: Uuid,
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub value: Option<i64>,
}

/// Output by product and day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct OutputReportRow {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub day: Date,
    pub output_item_id: Uuid,
    pub name: String,
    pub unit: String,
    pub good_qty: f64,
    pub value: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_distinguishes_absent_null_and_value() {
        let absent: UpdateProductionOrderRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.due_date, None);
        assert_eq!(absent.note, None);
        let null: UpdateProductionOrderRequest =
            serde_json::from_str(r#"{"due_date":null,"note":null}"#).unwrap();
        assert_eq!(null.due_date, Some(None));
        assert_eq!(null.note, Some(None));
        let set: UpdateProductionOrderRequest =
            serde_json::from_str(r#"{"due_date":"2026-12-20","note":"x","planned_qty":30}"#)
                .unwrap();
        assert_eq!(
            set.due_date,
            Some(Some(madar_time::wire::parse_date("2026-12-20").unwrap()))
        );
        assert_eq!(set.note, Some(Some("x".to_string())));
        assert_eq!(set.planned_qty, Some(30.0));
        // absent stays absent on the way out
        assert!(!serde_json::to_string(&absent).unwrap().contains("due_date"));
        let item: UpdateProductionItemRequest =
            serde_json::from_str(r#"{"shelf_life_days":null}"#).unwrap();
        assert_eq!(item.shelf_life_days, Some(None));
        assert_eq!(item.is_producible, None);
    }

    #[test]
    fn complete_defaults_and_status_labels() {
        let c: CompleteProductionRequest = serde_json::from_str(r#"{"good_qty":18}"#).unwrap();
        assert_eq!(c.scrap_qty, 0.0);
        assert!(!c.plan_shortfall);
        assert_eq!(c.inputs, None);
        for s in ["draft", "in_progress", "done", "cancelled", "voided"] {
            let st: ProductionOrderStatus = s.parse().unwrap();
            assert_eq!(st.as_str(), s);
            assert_eq!(serde_json::to_string(&st).unwrap(), format!("\"{s}\""));
        }
        assert!("nope".parse::<ProductionOrderStatus>().is_err());
        let w: ProductionWarningCode = serde_json::from_str("\"INPUT_SHORT\"").unwrap();
        assert_eq!(w, ProductionWarningCode::InputShort);
    }
}
