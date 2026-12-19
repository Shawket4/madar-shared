//! The purchase-order lifecycle (RELEASE-D-DESIGN.md §4.3): which action each
//! status allows, when an order needs a second pair of eyes, the status a
//! delivery leaves behind, and the quantities a receipt or a return may move.
//! Also the bodies of the D2 order endpoints.
//!
//! ```text
//! draft ──submit──► ordered ──receive──► partially_received ──► received
//!   │  ▲                                        │                  │
//!   │  └─reject─ to_approve ──approve──► ordered │          return_goods
//!   └─submit (over the approval line)──► to_approve
//! ```
//!
//! The server still checks what a status table cannot see: that nothing was
//! received and no live bill exists before a cancel, and that the caller holds
//! the capability. Quantities are compared in whole thousandths
//! ([`crate::purchase::milli`]), the `numeric(12,3)` grain.
//!
//! Pinned by `vectors/po_vectors.json`.

use core::str::FromStr;

use madar_time::OffsetDateTime;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::price_list::{double_option, instant_double_option, LinePriceSource};
use crate::{from_milli, purchase};

/// The file, for consumer tests.
pub const PO_VECTORS: &str = include_str!("../vectors/po_vectors.json");

/// A purchase order's status (the `purchase_order_status` enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PoStatus {
    Draft,
    /// Over the approval line and waiting for someone who may approve.
    ToApprove,
    Ordered,
    PartiallyReceived,
    Received,
    Cancelled,
}

impl PoStatus {
    pub const ALL: [PoStatus; 6] = [
        PoStatus::Draft,
        PoStatus::ToApprove,
        PoStatus::Ordered,
        PoStatus::PartiallyReceived,
        PoStatus::Received,
        PoStatus::Cancelled,
    ];

    /// The Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            PoStatus::Draft => "draft",
            PoStatus::ToApprove => "to_approve",
            PoStatus::Ordered => "ordered",
            PoStatus::PartiallyReceived => "partially_received",
            PoStatus::Received => "received",
            PoStatus::Cancelled => "cancelled",
        }
    }
}

impl FromStr for PoStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        PoStatus::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| format!("unknown purchase order status '{s}'"))
    }
}

/// Something done to an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PoAction {
    Edit,
    Submit,
    Approve,
    Reject,
    Send,
    CloseShort,
    Cancel,
    Receive,
    ReturnGoods,
}

impl PoAction {
    pub const ALL: [PoAction; 9] = [
        PoAction::Edit,
        PoAction::Submit,
        PoAction::Approve,
        PoAction::Reject,
        PoAction::Send,
        PoAction::CloseShort,
        PoAction::Cancel,
        PoAction::Receive,
        PoAction::ReturnGoods,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PoAction::Edit => "edit",
            PoAction::Submit => "submit",
            PoAction::Approve => "approve",
            PoAction::Reject => "reject",
            PoAction::Send => "send",
            PoAction::CloseShort => "close_short",
            PoAction::Cancel => "cancel",
            PoAction::Receive => "receive",
            PoAction::ReturnGoods => "return_goods",
        }
    }
}

impl FromStr for PoAction {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        PoAction::ALL
            .into_iter()
            .find(|a| a.as_str() == s)
            .ok_or_else(|| format!("unknown purchase order action '{s}'"))
    }
}

/// May `action` be taken on an order in `status`? Statuses only: a cancel is
/// also refused once anything was received or a live bill exists, a receive
/// of a `to_approve` order needs an approver, and every action needs its
/// capability (the server checks those).
pub fn allowed(status: PoStatus, action: PoAction) -> bool {
    use PoAction as A;
    use PoStatus as S;
    match action {
        A::Edit => matches!(status, S::Draft | S::ToApprove),
        A::Submit => status == S::Draft,
        A::Approve | A::Reject => status == S::ToApprove,
        A::Send => matches!(
            status,
            S::Draft | S::ToApprove | S::Ordered | S::PartiallyReceived
        ),
        A::CloseShort => status == S::PartiallyReceived,
        A::Cancel => matches!(status, S::Draft | S::ToApprove | S::Ordered),
        A::Receive => matches!(
            status,
            S::Draft | S::ToApprove | S::Ordered | S::PartiallyReceived
        ),
        A::ReturnGoods => matches!(status, S::PartiallyReceived | S::Received),
    }
}

/// Does this total need someone who can approve? Only when the organisation
/// set an approval line, the total is strictly ABOVE it ("orders above this
/// total need approval") and the caller cannot approve.
pub fn needs_approval(total: i64, threshold: Option<i64>, can_approve: bool) -> bool {
    threshold.is_some_and(|t| total > t) && !can_approve
}

/// The status a submit leads to.
pub fn submit_target(total: i64, threshold: Option<i64>, can_approve: bool) -> PoStatus {
    if needs_approval(total, threshold, can_approve) {
        PoStatus::ToApprove
    } else {
        PoStatus::Ordered
    }
}

/// The status after a delivery, from every line's
/// `(ordered, received, to_replace)` in thousandths: `received` when every
/// line has received at least what was ordered and owes no replacement,
/// otherwise `partially_received`.
pub fn status_after_receive(lines: &[(i64, i64, i64)]) -> PoStatus {
    if lines
        .iter()
        .all(|&(ordered, received, to_replace)| received >= ordered && to_replace == 0)
    {
        PoStatus::Received
    } else {
        PoStatus::PartiallyReceived
    }
}

/// What a line still waits for: `max(ordered - received, 0) + to_replace`,
/// in thousandths. An accepted over-delivery never makes it negative, and a
/// return for replacement after one is still owed in full.
pub fn open_qty(ordered: f64, received: f64, to_replace: f64) -> f64 {
    from_milli(
        (purchase::milli(ordered) - purchase::milli(received)).max(0)
            + purchase::milli(to_replace).max(0),
    )
}

/// What may still be returned against one receipt line:
/// `max(received - returned_earlier, 0)`.
pub fn returnable(received_on_receipt_line: f64, returned_earlier: f64) -> f64 {
    from_milli(
        (purchase::milli(received_on_receipt_line) - purchase::milli(returned_earlier)).max(0),
    )
}

/// How much `receiving` exceeds what the line still waits for (0 when within).
pub fn over_receipt(ordered: f64, received_before: f64, receiving: f64, to_replace: f64) -> f64 {
    let open = purchase::milli(open_qty(ordered, received_before, to_replace));
    from_milli((purchase::milli(receiving) - open).max(0))
}

// --------------------------------------------------------------------------
// API bodies
// --------------------------------------------------------------------------

/// One line of a replaced line set (`PATCH /orders/{id}`). Costs as a
/// purchase line carries them: the invoice total (`line_cost`) wins over an
/// older client's per-unit `unit_cost`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PoLineEdit {
    /// The line being kept; absent for a new one.
    #[serde(default)]
    pub id: Option<Uuid>,
    pub org_ingredient_id: Uuid,
    pub purchase_unit: String,
    pub quantity_ordered: f64,
    #[serde(default)]
    pub line_cost: Option<i64>,
    #[serde(default)]
    pub unit_cost: Option<i64>,
    /// Default `typed`.
    #[serde(default)]
    pub price_source: Option<LinePriceSource>,
    #[serde(default)]
    pub price_line_id: Option<Uuid>,
}

/// `PATCH /purchasing/orders/{id}`: a field left out is unchanged, a nullable
/// one sent as `null` is cleared; `lines`, when given, replaces every line.
/// Editing a `to_approve` order returns it to `draft`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdatePurchaseOrderRequest {
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub supplier_id: Option<Option<Uuid>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub reference: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub supplier_ref: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub note: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "instant_double_option::deserialize",
        serialize_with = "instant_double_option::serialize",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub expected_at: Option<Option<OffsetDateTime>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub payment_term_id: Option<Option<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<PoLineEdit>>,
}

/// `POST /purchasing/orders/{id}/submit`'s optional body.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SubmitPurchaseOrderRequest {
    /// Why the group's other draft alternatives are cancelled on confirming.
    #[serde(default)]
    pub cancel_alternatives_note: Option<String>,
}

/// `POST /purchasing/orders/{id}/approve`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ApprovePurchaseOrderRequest {
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /purchasing/orders/{id}/reject`: the note is required.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RejectPurchaseOrderRequest {
    pub note: String,
}

/// How an order was sent to the supplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SendChannel {
    Pdf,
    Whatsapp,
    Other,
}

/// `POST /purchasing/orders/{id}/send`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SendPurchaseOrderRequest {
    #[serde(default)]
    pub channel: Option<SendChannel>,
}

/// `POST /purchasing/orders/{id}/close-short`: the reason is required.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ClosePurchaseOrderShortRequest {
    pub reason: String,
}

/// `GET /purchasing/branches/{b}/returns?supplier_id&from&to`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ReturnsQuery {
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = DateTime))]
    pub from: Option<OffsetDateTime>,
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = DateTime))]
    pub to: Option<OffsetDateTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct AllowedCase {
        status: PoStatus,
        action: PoAction,
        allowed: bool,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct ApprovalCase {
        name: String,
        total: i64,
        threshold: Option<i64>,
        can_approve: bool,
        needs_approval: bool,
        submit_target: PoStatus,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct ReceiveCase {
        name: String,
        /// `[ordered, received, to_replace]` in thousandths.
        lines: Vec<(i64, i64, i64)>,
        expected: PoStatus,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct OpenCase {
        name: String,
        ordered: f64,
        received: f64,
        to_replace: f64,
        expected: f64,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct ReturnableCase {
        name: String,
        received: f64,
        returned_earlier: f64,
        expected: f64,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct OverCase {
        name: String,
        ordered: f64,
        received_before: f64,
        receiving: f64,
        to_replace: f64,
        expected: f64,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Vectors {
        about: String,
        allowed: Vec<AllowedCase>,
        approval: Vec<ApprovalCase>,
        status_after_receive: Vec<ReceiveCase>,
        open_qty: Vec<OpenCase>,
        returnable: Vec<ReturnableCase>,
        over_receipt: Vec<OverCase>,
    }

    fn fixture_path() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/po_vectors.json")
    }

    /// The step table is generated from [`allowed`]; the rest is the file's
    /// hand-written cases, checked against the functions.
    #[test]
    fn po_vectors() {
        let mut v: Vectors = serde_json::from_str(PO_VECTORS).unwrap();
        let mut table = Vec::new();
        for status in PoStatus::ALL {
            for action in PoAction::ALL {
                table.push(AllowedCase {
                    status,
                    action,
                    allowed: allowed(status, action),
                });
            }
        }
        if std::env::var("MADAR_REGENERATE_PO_VECTORS").is_ok() {
            v.allowed = table;
            std::fs::write(
                fixture_path(),
                serde_json::to_string_pretty(&v).unwrap() + "\n",
            )
            .unwrap();
            return;
        }
        assert_eq!(table, v.allowed, "the purchase-order step table drifted");
        for c in &v.approval {
            assert_eq!(
                needs_approval(c.total, c.threshold, c.can_approve),
                c.needs_approval,
                "{}",
                c.name
            );
            assert_eq!(
                submit_target(c.total, c.threshold, c.can_approve),
                c.submit_target,
                "{}",
                c.name
            );
        }
        for c in &v.status_after_receive {
            assert_eq!(status_after_receive(&c.lines), c.expected, "{}", c.name);
        }
        for c in &v.open_qty {
            assert_eq!(
                open_qty(c.ordered, c.received, c.to_replace),
                c.expected,
                "{}",
                c.name
            );
        }
        for c in &v.returnable {
            assert_eq!(
                returnable(c.received, c.returned_earlier),
                c.expected,
                "{}",
                c.name
            );
        }
        for c in &v.over_receipt {
            assert_eq!(
                over_receipt(c.ordered, c.received_before, c.receiving, c.to_replace),
                c.expected,
                "{}",
                c.name
            );
        }
    }

    #[test]
    fn names_round_trip() {
        for s in PoStatus::ALL {
            assert_eq!(s.as_str().parse::<PoStatus>(), Ok(s));
            assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
        }
        for a in PoAction::ALL {
            assert_eq!(a.as_str().parse::<PoAction>(), Ok(a));
            assert_eq!(serde_json::to_value(a).unwrap(), a.as_str());
        }
        assert!("shipped".parse::<PoStatus>().is_err());
    }

    #[test]
    fn only_draft_can_be_submitted_and_nothing_leaves_cancelled() {
        for s in PoStatus::ALL {
            assert_eq!(allowed(s, PoAction::Submit), s == PoStatus::Draft);
        }
        for a in PoAction::ALL {
            assert!(!allowed(PoStatus::Cancelled, a), "{a:?}");
        }
    }

    #[test]
    fn update_body_tells_null_from_absent() {
        let r: UpdatePurchaseOrderRequest = serde_json::from_str(
            r#"{"note":null,"expected_at":"2026-12-22T09:00:00Z","reference":"PO-7"}"#,
        )
        .unwrap();
        assert_eq!(r.note, Some(None));
        assert_eq!(r.reference, Some(Some("PO-7".to_string())));
        assert_eq!(r.supplier_ref, None);
        assert!(matches!(r.expected_at, Some(Some(_))));
        assert_eq!(r.lines, None);
        let r: UpdatePurchaseOrderRequest =
            serde_json::from_str(r#"{"expected_at":null,"payment_term_id":null}"#).unwrap();
        assert_eq!(r.expected_at, Some(None));
        assert_eq!(r.payment_term_id, Some(None));
        // Absent fields are not written back.
        assert_eq!(
            serde_json::to_value(UpdatePurchaseOrderRequest::default()).unwrap(),
            serde_json::json!({})
        );
    }

    #[test]
    fn send_channel_wire_names() {
        let r: SendPurchaseOrderRequest =
            serde_json::from_str(r#"{"channel":"whatsapp"}"#).unwrap();
        assert_eq!(r.channel, Some(SendChannel::Whatsapp));
        let r: SendPurchaseOrderRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(r.channel, None);
    }
}
