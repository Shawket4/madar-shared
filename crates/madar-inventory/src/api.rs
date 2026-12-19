//! The request and response bodies of the warehouse and transfer endpoints
//! (WAREHOUSE_DESIGN.md §7). Quantities are in the ingredient's base stock
//! unit; costs are piastres per base unit — fractional, as a gram of coffee
//! costs less than a piastre — and `None` = unknown (never 0).
//!
//! With the `utoipa` feature each type is also the backend's OpenAPI schema.

use madar_time::OffsetDateTime;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::transfer::{
    ChargedTo, DifferenceResolution, DifferenceState, Side, TransferPricing, TransferStatus,
};

/// What a `branches` row is. Only a branch sells. A warehouse holds stock; a
/// factory (Release D, owner 2026-12-19: its own kind, not a warehouse with a
/// switch) holds stock and makes goods with production orders. Neither sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum BranchKind {
    #[default]
    Branch,
    Warehouse,
    Factory,
}

impl BranchKind {
    /// The Postgres `branch_kind` label.
    pub fn as_str(self) -> &'static str {
        match self {
            BranchKind::Branch => "branch",
            BranchKind::Warehouse => "warehouse",
            BranchKind::Factory => "factory",
        }
    }

    /// Whether this location sells (tills, orders, devices, tables, menus).
    /// Only a branch does: test this, never `!= Warehouse`.
    pub fn sells(self) -> bool {
        matches!(self, BranchKind::Branch)
    }

    /// Whether this location makes goods (production orders, BOM costs, plan).
    pub fn produces(self) -> bool {
        matches!(self, BranchKind::Factory)
    }
}

impl std::str::FromStr for BranchKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "branch" => Ok(BranchKind::Branch),
            "warehouse" => Ok(BranchKind::Warehouse),
            "factory" => Ok(BranchKind::Factory),
            other => Err(format!("unknown branch kind '{other}'")),
        }
    }
}

/// So a backend can read the `branch_kind` column as text.
impl TryFrom<String> for BranchKind {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

/// One ingredient and how much of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferLineInput {
    pub org_ingredient_id: Uuid,
    /// Greater than 0.
    pub quantity: f64,
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /inventory/transfers`. With `request: true` the DESTINATION asks
/// (status `requested`); otherwise the SOURCE starts a `draft`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateTransferRequest {
    pub source_branch_id: Uuid,
    pub destination_branch_id: Uuid,
    #[serde(default)]
    pub request: bool,
    /// The SOURCE proposes (status `requested`, answered by the destination).
    /// Not together with `request`.
    #[serde(default)]
    pub propose: bool,
    /// At least one; each ingredient once.
    pub lines: Vec<TransferLineInput>,
    #[serde(default)]
    pub note: Option<String>,
    /// When the stock is expected to arrive.
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub expected_at: Option<OffsetDateTime>,
}

/// `PATCH /inventory/transfers/{id}`. `lines`, when given, replaces every
/// line (only while `requested` or `draft`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateTransferRequest {
    #[serde(default)]
    pub lines: Option<Vec<TransferLineInput>>,
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /inventory/transfers/{id}/accept`: a request becomes the source's
/// draft, optionally with its lines changed.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AcceptTransferRequest {
    #[serde(default)]
    pub lines: Option<Vec<TransferLineInput>>,
}

/// `POST /inventory/transfers/{id}/decline` (note required) and
/// `POST /inventory/transfers/{id}/cancel` (note optional).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CloseTransferRequest {
    #[serde(default)]
    pub note: Option<String>,
}

/// One line as it arrived.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiveTransferLine {
    pub line_id: Uuid,
    /// 0 or more. More than sent needs `note`.
    pub qty_received: f64,
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /inventory/transfers/{id}/receive`: every line, once; closes it.
/// That holds while partial receipts are off. With them on, `lines` may be a
/// subset (a missing line is 0 now) and `qty_received` is what arrived NOW;
/// the line's running sum is checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiveTransferRequest {
    pub lines: Vec<ReceiveTransferLine>,
    #[serde(default)]
    pub note: Option<String>,
    /// `None` = `true` = today: this receipt closes the transfer. `false`
    /// leaves it open for another receipt (needs partial receipts on).
    #[serde(default)]
    pub close: Option<bool>,
    /// The client's id for this receipt, so a retry is not counted twice.
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// One line of a dispatch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DispatchTransferLine {
    pub line_id: Uuid,
    /// What actually leaves; at most the planned quantity.
    pub qty: f64,
    /// Why less than planned (required when `qty` is below the plan).
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /inventory/transfers/{id}/dispatch`. The body is optional; without
/// it every line leaves as planned.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DispatchTransferRequest {
    /// What really leaves, per line. `None` = all as planned.
    #[serde(default)]
    pub lines: Option<Vec<DispatchTransferLine>>,
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub expected_at: Option<OffsetDateTime>,
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /inventory/transfer-lines/{line_id}/resolve`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ResolveDifferenceRequest {
    pub resolution: DifferenceResolution,
    /// Who bears the loss; for `loss` only, and then required.
    #[serde(default)]
    pub charged_to: Option<ChargedTo>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockTransferLine {
    pub id: Uuid,
    pub org_ingredient_id: Uuid,
    pub ingredient_name: String,
    pub unit: String,
    /// Asked for while `requested`, planned while `draft`, sent from dispatch on.
    pub qty_sent: f64,
    /// `None` until received.
    pub qty_received: Option<f64>,
    /// Frozen at dispatch from the source's cost; `None` before dispatch or unknown.
    pub unit_cost: Option<f64>,
    pub note: Option<String>,
    /// What was first asked for, once the source has changed `qty_sent`.
    #[serde(default)]
    pub qty_requested: Option<f64>,
    /// Piastres per unit between locations (`cost_plus`), frozen at dispatch.
    #[serde(default)]
    pub transfer_price: Option<f64>,
    /// The source's stock, filled only while `requested` / `draft`.
    #[serde(default)]
    pub source_on_hand: Option<f64>,
}

/// One receipt of (part of) a transfer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferReceipt {
    pub id: Uuid,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub at: OffsetDateTime,
    pub by: Uuid,
    pub by_name: String,
    pub note: Option<String>,
    pub lines: Vec<TransferReceiptLine>,
}

/// What one receipt took of one line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferReceiptLine {
    pub line_id: Uuid,
    pub qty: f64,
}

/// A line of a closed transfer whose received quantity differs from what was
/// sent, waiting for (or past) a review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferDifference {
    pub id: Uuid,
    pub transfer_id: Uuid,
    pub reference: String,
    pub line_id: Uuid,
    pub org_ingredient_id: Uuid,
    pub ingredient_name: String,
    pub unit: String,
    pub source_branch_id: Uuid,
    pub source_branch_name: String,
    pub destination_branch_id: Uuid,
    pub destination_branch_name: String,
    /// When the transfer was closed.
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub closed_at: OffsetDateTime,
    /// Who closed the transfer (the early close, else the final receive).
    #[serde(default)]
    pub closed_by_name: Option<String>,
    pub qty_sent: f64,
    pub qty_received: f64,
    /// received − sent; negative = short.
    pub difference: f64,
    pub unit_cost: Option<f64>,
    /// `difference × unit_cost`, piastres; `None` when the cost is unknown.
    pub value: Option<i64>,
    pub state: DifferenceState,
    #[serde(default)]
    pub resolution: Option<DifferenceResolution>,
    #[serde(default)]
    pub charged_to: Option<ChargedTo>,
    #[serde(default)]
    pub resolved: Option<TransferStamp>,
    #[serde(default)]
    pub note: Option<String>,
    /// The draft a `resend` made.
    #[serde(default)]
    pub follow_up_transfer_id: Option<Uuid>,
    #[serde(default)]
    pub follow_up_reference: Option<String>,
}

/// One line still on the way, in `GET /inventory/orgs/{org_id}/in-transit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InTransitRow {
    pub transfer_id: Uuid,
    pub reference: String,
    pub source_branch_id: Uuid,
    pub source_branch_name: String,
    pub destination_branch_id: Uuid,
    pub destination_branch_name: String,
    pub line_id: Uuid,
    pub org_ingredient_id: Uuid,
    pub ingredient_name: String,
    pub unit: String,
    pub qty_sent: f64,
    pub qty_received: f64,
    /// Sent − received so far, 0 or more.
    pub qty_open: f64,
    pub unit_cost: Option<f64>,
    /// `qty_open × unit_cost`, piastres; `None` when the cost is unknown.
    pub value: Option<i64>,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub dispatched_at: OffsetDateTime,
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub expected_at: Option<OffsetDateTime>,
    pub age_minutes: i64,
    /// Older than the org's overdue hours, or past `expected_at`.
    pub overdue: bool,
}

/// `GET /inventory/orgs/{org_id}/in-transit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InTransitReport {
    pub overdue_hours: i32,
    pub rows: Vec<InTransitRow>,
    /// Piastres, over the rows that have a cost.
    pub total_value: i64,
    pub transfers: i64,
    pub lines: i64,
    pub missing_cost_lines: i64,
}

/// One source → destination pair of `cost_plus` transfers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InternalChargeRow {
    pub source_branch_id: Uuid,
    pub source_branch_name: String,
    pub destination_branch_id: Uuid,
    pub destination_branch_name: String,
    pub lines: i64,
    /// Piastres at cost.
    pub value_at_cost: i64,
    /// Piastres at the transfer price.
    pub charge: i64,
    /// `charge − value_at_cost`.
    pub margin: i64,
}

/// A location's own markup (basis points); `None` = the org's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LocationMarkup {
    pub branch_id: Uuid,
    pub branch_name: String,
    pub kind: BranchKind,
    pub markup_bp: Option<i32>,
}

/// One entry of the settings update; `None` clears the location's markup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LocationMarkupInput {
    pub branch_id: Uuid,
    #[serde(default)]
    pub markup_bp: Option<i32>,
}

/// Who did a step and when.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferStamp {
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub at: OffsetDateTime,
    pub by: Uuid,
    pub by_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockTransfer {
    pub id: Uuid,
    pub org_id: Uuid,
    /// `TR-1043`, per org.
    pub reference: String,
    pub status: TransferStatus,
    pub source_branch_id: Uuid,
    pub source_branch_name: String,
    pub source_kind: BranchKind,
    pub destination_branch_id: Uuid,
    pub destination_branch_name: String,
    pub destination_kind: BranchKind,
    pub note: Option<String>,
    pub lines: Vec<StockTransferLine>,
    pub created: TransferStamp,
    pub requested: Option<TransferStamp>,
    pub dispatched: Option<TransferStamp>,
    pub received: Option<TransferStamp>,
    pub cancelled: Option<TransferStamp>,
    /// Which SIDE started it (not a user): `destination` = a request,
    /// `source` = a draft or a proposal.
    #[serde(default)]
    pub initiated_by: Side,
    /// Who accepted the request or proposal.
    #[serde(default)]
    pub accepted: Option<TransferStamp>,
    /// Who closed it (a part-received transfer ended).
    #[serde(default)]
    pub closed: Option<TransferStamp>,
    #[serde(default)]
    pub close_note: Option<String>,
    /// When the stock is expected to arrive.
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub expected_at: Option<OffsetDateTime>,
    /// The transfer this one re-sends a shortfall of.
    #[serde(default)]
    pub backorder_of: Option<Uuid>,
    #[serde(default)]
    pub backorder_of_reference: Option<String>,
    /// How it was priced, frozen at dispatch.
    #[serde(default)]
    pub pricing: Option<TransferPricing>,
    /// The markup (basis points) frozen at dispatch for `cost_plus`.
    #[serde(default)]
    pub markup_bp: Option<i32>,
    /// Piastres: Σ qty_sent × (frozen unit cost, else the source's current
    /// cost); `None` when no line has a cost.
    #[serde(default)]
    pub value: Option<i64>,
    /// Accepting it needs `inventory.transfers.approve` (value over the limit).
    #[serde(default)]
    pub approval_needed: bool,
    /// Every receipt so far, oldest first.
    #[serde(default)]
    pub receipts: Vec<TransferReceipt>,
    /// The differences it closed with.
    #[serde(default)]
    pub differences: Vec<TransferDifference>,
}

/// `GET /inventory/warehouses/{id}/replenishment?branch_id=`: one row per
/// ingredient the branch is at or under its low-stock level on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReplenishmentRow {
    pub org_ingredient_id: Uuid,
    pub ingredient_name: String,
    pub unit: String,
    pub category_name: String,
    pub on_hand: f64,
    pub par_min: f64,
    pub par_max: Option<f64>,
    pub in_transit: f64,
    pub open_inbound: f64,
    pub warehouse_on_hand: f64,
    /// See [`crate::replenish::Suggestion`].
    pub need: f64,
    pub available: f64,
    pub suggested: f64,
}

/// `GET /reports/orgs/{org}/transfer-differences`: one received line whose
/// received quantity differs from what was sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TransferDifferenceRow {
    pub transfer_id: Uuid,
    pub reference: String,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub received_at: OffsetDateTime,
    pub source_branch_name: String,
    pub destination_branch_name: String,
    pub org_ingredient_id: Uuid,
    pub ingredient_name: String,
    pub unit: String,
    pub qty_sent: f64,
    pub qty_received: f64,
    /// received − sent; negative = transit loss.
    pub difference: f64,
    pub unit_cost: Option<f64>,
    /// `difference × unit_cost`, piastres; `None` when the cost is unknown.
    pub value_difference: Option<i64>,
    pub note: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_kind_round_trips_its_label() {
        for k in [
            BranchKind::Branch,
            BranchKind::Warehouse,
            BranchKind::Factory,
        ] {
            assert_eq!(BranchKind::try_from(k.as_str().to_string()), Ok(k));
            assert_eq!(serde_json::to_value(k).unwrap(), k.as_str());
        }
        // Only a branch sells; only a factory makes goods.
        assert!(BranchKind::Branch.sells());
        assert!(!BranchKind::Warehouse.sells());
        assert!(!BranchKind::Factory.sells());
        assert!(BranchKind::Factory.produces());
        assert!(!BranchKind::Warehouse.produces());
        assert!(!BranchKind::Branch.produces());
        assert!("shop".parse::<BranchKind>().is_err());
    }

    #[test]
    fn an_old_transfer_still_reads() {
        let old = serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "org_id": "00000000-0000-0000-0000-000000000002",
            "reference": "TR-1",
            "status": "draft",
            "source_branch_id": "00000000-0000-0000-0000-000000000003",
            "source_branch_name": "Warehouse",
            "source_kind": "warehouse",
            "destination_branch_id": "00000000-0000-0000-0000-000000000004",
            "destination_branch_name": "Shop",
            "destination_kind": "branch",
            "note": null,
            "lines": [{
                "id": "00000000-0000-0000-0000-000000000005",
                "org_ingredient_id": "00000000-0000-0000-0000-000000000006",
                "ingredient_name": "Beans",
                "unit": "kg",
                "qty_sent": 2.0,
                "qty_received": null,
                "unit_cost": null,
                "note": null
            }],
            "created": {
                "at": "2026-12-19T08:00:00.000Z",
                "by": "00000000-0000-0000-0000-000000000007",
                "by_name": "Sara"
            },
            "requested": null,
            "dispatched": null,
            "received": null,
            "cancelled": null
        });
        let t: StockTransfer = serde_json::from_value(old).unwrap();
        assert_eq!(t.initiated_by, Side::Destination);
        assert!(t.accepted.is_none() && t.closed.is_none() && t.expected_at.is_none());
        assert!(t.receipts.is_empty() && t.differences.is_empty());
        assert!(!t.approval_needed);
        assert_eq!(t.lines[0].qty_requested, None);
        assert_eq!(t.lines[0].source_on_hand, None);
    }

    #[test]
    fn old_requests_still_read() {
        let c: CreateTransferRequest = serde_json::from_value(serde_json::json!({
            "source_branch_id": "00000000-0000-0000-0000-000000000003",
            "destination_branch_id": "00000000-0000-0000-0000-000000000004",
            "lines": []
        }))
        .unwrap();
        assert!(!c.propose && !c.request && c.expected_at.is_none());
        let r: ReceiveTransferRequest =
            serde_json::from_value(serde_json::json!({ "lines": [] })).unwrap();
        assert_eq!((r.close, r.client_ref), (None, None));
        let d: DispatchTransferRequest = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(d, DispatchTransferRequest::default());
    }

    #[test]
    fn the_new_labels_are_the_wire_words() {
        let r: ResolveDifferenceRequest = serde_json::from_value(serde_json::json!({
            "resolution": "sender_correction",
            "charged_to": null
        }))
        .unwrap();
        assert_eq!(r.resolution, DifferenceResolution::SenderCorrection);
        assert_eq!(serde_json::to_value(Side::Source).unwrap(), "source");
        assert_eq!(
            serde_json::to_value(TransferPricing::CostPlus).unwrap(),
            "cost_plus"
        );
        assert_eq!(serde_json::to_value(DifferenceState::Open).unwrap(), "open");
        assert_eq!(serde_json::to_value(ChargedTo::Carrier).unwrap(), "carrier");
    }
}
