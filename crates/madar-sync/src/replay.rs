//! The `/sync/replay` envelopes: one queued op from a device, carrying its
//! ORIGINAL actor (`teller_id`), in the shape the server accepts (MadarRust
//! `sync::handlers::ReplayOp`, a `#[serde(tag = "op")]` enum with permanent
//! aliases for older tills). The till builds each envelope in
//! `MadarCore::replay_envelope`.
//!
//! The `request` bodies stay [`serde_json::Value`] here: they are the SAME
//! bodies the live routes accept, and each side types them against its own
//! request structs. What this pins is the envelope: the op names, the aliases
//! the server still reads, and every field beside `request`.
//!
//! An envelope may also carry a manager's `approval` (read separately by the
//! server, see [`approval_of`]).
//!
//! `vectors/replay_current.json` is what the CURRENT release of the till
//! writes, one envelope per op (madar-core `replay_fixture` test,
//! `MADAR_WRITE_REPLAY_FIXTURE=1`); this crate and the backend both
//! deserialize it, so a till and a server that stop agreeing on an envelope
//! fail CI before a queued sale dead-letters.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Every op name the current server accepts, in its declaration order.
pub const OPS: &[&str] = &[
    "open_till",
    "close_till",
    "create_order",
    "void_order",
    "refund_order",
    "award_loyalty_points",
    "cash_movement",
    "spot_report_view",
    "fire_open_ticket",
    "add_ticket_round",
    "settle_open_ticket",
    "void_open_ticket",
    "void_ticket_line",
    "bump_kitchen_item",
    "send_cart_to_kitchen",
    "unbump_kitchen_item",
    "swap_tables",
    "create_table_transfer",
    "cancel_table_transfer",
    "fulfill_table_transfer",
    "clear_table",
    "hold_table",
    "release_table",
    "seat_booking",
    "no_show_booking",
    "create_customer",
    "update_customer",
    "attach_customer",
    "set_ticket_customer",
    "record_waste",
    "record_staff_drink",
    "order_flow_event",
    "drawer_opened",
    "record_discard",
];

/// Permanent aliases: `(old name, the op it means)` (POS v0.5.1 / v0.6.0).
pub const ALIASES: &[(&str, &str)] = &[("open_shift", "open_till"), ("close_shift", "close_till")];

/// One queued op.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ReplayOp {
    #[serde(alias = "open_shift")]
    OpenTill {
        teller_id: Uuid,
        branch_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        #[serde(default)]
        device_code: Option<String>,
        #[serde(default)]
        verification: Option<String>,
        request: Value,
    },
    #[serde(alias = "close_shift")]
    CloseTill {
        teller_id: Uuid,
        #[serde(alias = "shift_id")]
        till_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    CreateOrder {
        teller_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        #[serde(default)]
        device_code: Option<String>,
        request: Value,
    },
    VoidOrder {
        teller_id: Uuid,
        order_id: Uuid,
        /// The till that rang it (MadarRust review round 3, R3-S3): a LAN
        /// peer relaying the op keeps it, so the approval that till took
        /// still holds.
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    RefundOrder {
        teller_id: Uuid,
        request: Value,
    },
    AwardLoyaltyPoints {
        teller_id: Uuid,
        request: Value,
    },
    CashMovement {
        teller_id: Uuid,
        #[serde(alias = "shift_id")]
        till_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    SpotReportView {
        teller_id: Uuid,
        till_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    FireOpenTicket {
        teller_id: Uuid,
        request: Value,
        #[serde(default)]
        origin_device_id: Option<String>,
    },
    AddTicketRound {
        teller_id: Uuid,
        ticket_id: Uuid,
        request: Value,
        #[serde(default)]
        origin_device_id: Option<String>,
    },
    SettleOpenTicket {
        teller_id: Uuid,
        ticket_id: Uuid,
        /// The till that rang it (MadarRust review round 3, R3-S3): a LAN
        /// peer relaying the op keeps it, so the approval that till took
        /// still holds.
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    VoidOpenTicket {
        teller_id: Uuid,
        ticket_id: Uuid,
        /// The till that rang it (MadarRust review round 3, R3-S3): a LAN
        /// peer relaying the op keeps it, so the approval that till took
        /// still holds.
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    VoidTicketLine {
        teller_id: Uuid,
        ticket_id: Uuid,
        item_id: Uuid,
        /// The till that rang it (MadarRust review round 3, R3-S3): a LAN
        /// peer relaying the op keeps it, so the approval that till took
        /// still holds.
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    BumpKitchenItem {
        teller_id: Uuid,
        item_id: Uuid,
    },
    /// A counter cart sent to the kitchen before it is paid
    /// ([`crate::kitchen::SendCartRequest`]).
    SendCartToKitchen {
        teller_id: Uuid,
        request: Value,
    },
    UnbumpKitchenItem {
        teller_id: Uuid,
        item_id: Uuid,
    },
    SwapTables {
        teller_id: Uuid,
        request: Value,
    },
    CreateTableTransfer {
        teller_id: Uuid,
        request: Value,
    },
    CancelTableTransfer {
        teller_id: Uuid,
        transfer_id: Uuid,
    },
    FulfillTableTransfer {
        teller_id: Uuid,
        transfer_id: Uuid,
        request: Value,
    },
    ClearTable {
        teller_id: Uuid,
        table_id: Uuid,
        #[serde(default)]
        request: Value,
    },
    HoldTable {
        teller_id: Uuid,
        table_id: Uuid,
        #[serde(default)]
        request: Value,
    },
    ReleaseTable {
        teller_id: Uuid,
        table_id: Uuid,
        #[serde(default)]
        request: Value,
    },
    SeatBooking {
        teller_id: Uuid,
        booking_id: Uuid,
        #[serde(default)]
        request: Value,
    },
    NoShowBooking {
        teller_id: Uuid,
        booking_id: Uuid,
    },
    CreateCustomer {
        teller_id: Uuid,
        /// When the till made the customer (its corrected clock), for a LAN
        /// peer that stamps the copy with it. The server ignores it, so it
        /// is optional and an older till's envelope has none.
        #[serde(default)]
        created_at: Option<String>,
        request: Value,
    },
    /// A customer's name or phone edited at the till (the Customers tab,
    /// 2026-12-12). The server never refuses it over its data and applies it
    /// as of `edited_at`, field by field, so a re-flush is the same edit.
    UpdateCustomer {
        teller_id: Uuid,
        customer_id: Uuid,
        /// Client-minted: names the edit for approvals, flags and the LAN log.
        #[serde(default)]
        edit_id: Option<Uuid>,
        /// The till's branch, where the edit was made.
        #[serde(default)]
        branch_id: Option<Uuid>,
        /// When the edit was made (the till's clock, corrected by the skew).
        #[serde(default)]
        edited_at: Option<String>,
        request: Value,
    },
    AttachCustomer {
        teller_id: Uuid,
        order_id: Uuid,
        #[serde(default)]
        customer_id: Option<Uuid>,
    },
    SetTicketCustomer {
        teller_id: Uuid,
        ticket_id: Uuid,
        #[serde(default)]
        customer_id: Option<Uuid>,
    },
    RecordWaste {
        teller_id: Uuid,
        request: Value,
    },
    RecordStaffDrink {
        teller_id: Uuid,
        request: Value,
    },
    /// One tap of the order flow (madar-flow): a hand over, an undo, or a
    /// bill's "close all". `request` names the unit (or the bill), the action,
    /// the event's own id and when it HAPPENED; the server stores it and folds,
    /// and never refuses it for arriving late or out of order.
    OrderFlowEvent {
        teller_id: Uuid,
        branch_id: Uuid,
        request: Value,
    },
    /// The till's own "Open drawer" button (sweep 2026-12-11): who opened the
    /// cash drawer, when, on which till and device. A fact the server never
    /// refuses; the id inside `request` is client-minted, so a re-flush is
    /// one row.
    DrawerOpened {
        teller_id: Uuid,
        till_id: Uuid,
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
    /// The record of a refused (dead) op thrown away on the till (sweep
    /// 2026-12-11, CORE-W2-3): what it was, its amount, who threw it away,
    /// and the manager's `approval` they had. The server keeps it for the
    /// owner's review queue and never refuses it.
    RecordDiscard {
        teller_id: Uuid,
        branch_id: Uuid,
        /// The till that rang it (MadarRust review round 3, R3-S3): a LAN
        /// peer relaying the op keeps it, so the approval that till took
        /// still holds.
        #[serde(default)]
        device_id: Option<Uuid>,
        request: Value,
    },
}

impl ReplayOp {
    /// The wire name of this op (the current one, never an alias).
    pub fn op(&self) -> &'static str {
        match self {
            ReplayOp::OpenTill { .. } => "open_till",
            ReplayOp::CloseTill { .. } => "close_till",
            ReplayOp::CreateOrder { .. } => "create_order",
            ReplayOp::VoidOrder { .. } => "void_order",
            ReplayOp::RefundOrder { .. } => "refund_order",
            ReplayOp::AwardLoyaltyPoints { .. } => "award_loyalty_points",
            ReplayOp::CashMovement { .. } => "cash_movement",
            ReplayOp::SpotReportView { .. } => "spot_report_view",
            ReplayOp::FireOpenTicket { .. } => "fire_open_ticket",
            ReplayOp::AddTicketRound { .. } => "add_ticket_round",
            ReplayOp::SettleOpenTicket { .. } => "settle_open_ticket",
            ReplayOp::VoidOpenTicket { .. } => "void_open_ticket",
            ReplayOp::VoidTicketLine { .. } => "void_ticket_line",
            ReplayOp::BumpKitchenItem { .. } => "bump_kitchen_item",
            ReplayOp::SendCartToKitchen { .. } => "send_cart_to_kitchen",
            ReplayOp::UnbumpKitchenItem { .. } => "unbump_kitchen_item",
            ReplayOp::SwapTables { .. } => "swap_tables",
            ReplayOp::CreateTableTransfer { .. } => "create_table_transfer",
            ReplayOp::CancelTableTransfer { .. } => "cancel_table_transfer",
            ReplayOp::FulfillTableTransfer { .. } => "fulfill_table_transfer",
            ReplayOp::ClearTable { .. } => "clear_table",
            ReplayOp::HoldTable { .. } => "hold_table",
            ReplayOp::ReleaseTable { .. } => "release_table",
            ReplayOp::SeatBooking { .. } => "seat_booking",
            ReplayOp::NoShowBooking { .. } => "no_show_booking",
            ReplayOp::CreateCustomer { .. } => "create_customer",
            ReplayOp::UpdateCustomer { .. } => "update_customer",
            ReplayOp::AttachCustomer { .. } => "attach_customer",
            ReplayOp::SetTicketCustomer { .. } => "set_ticket_customer",
            ReplayOp::RecordWaste { .. } => "record_waste",
            ReplayOp::RecordStaffDrink { .. } => "record_staff_drink",
            ReplayOp::OrderFlowEvent { .. } => "order_flow_event",
            ReplayOp::DrawerOpened { .. } => "drawer_opened",
            ReplayOp::RecordDiscard { .. } => "record_discard",
        }
    }
}

/// The manager's approval an envelope carries, if any (the server reads it
/// beside the op: `void_order`, `refund_order`, `spot_report_view`,
/// `settle_open_ticket`, `void_open_ticket`, `void_ticket_line`,
/// `record_waste`, `record_staff_drink`, `record_discard`).
#[must_use]
pub fn approval_of(envelope: &Value) -> Option<&Value> {
    envelope.get("approval").filter(|a| !a.is_null())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_op_name_round_trips_through_its_variant() {
        let doc: Value = serde_json::from_str(crate::vectors::REPLAY_CURRENT).unwrap();
        let envelopes = doc["envelopes"].as_array().expect("envelopes");
        let mut seen = std::collections::BTreeSet::new();
        for env in envelopes {
            let op = env["op"].as_str().unwrap();
            let parsed: ReplayOp = serde_json::from_value(env.clone()).unwrap_or_else(|e| {
                panic!("{op}: the current till's envelope does not decode: {e}")
            });
            assert_eq!(parsed.op(), op, "{op} landed on another variant");
            seen.insert(op.to_string());
        }
        let missing: Vec<&&str> = OPS.iter().filter(|o| !seen.contains(**o)).collect();
        assert!(missing.is_empty(), "the fixture lacks {missing:?}");
    }

    /// The till's "Open drawer" record and the record of a refused op it
    /// threw away (sweep 2026-12-11, till trust), as madar-core's
    /// `replay_envelope` builds them: the server has read both since that
    /// sweep, so they are ops of the current server like any other.
    #[test]
    fn the_drawer_and_discard_records_are_current_ops() {
        let t = "00000000-0000-4000-8000-000000000001";
        let drawer = serde_json::json!({
            "op": "drawer_opened", "teller_id": t, "till_id": t, "device_id": t,
            "request": { "id": t, "opened_at": "2026-09-24T09:00:00Z" }
        });
        let discard = serde_json::json!({
            "op": "record_discard", "teller_id": t, "branch_id": t, "device_id": t,
            "request": { "id": t, "op_type": "create_order", "amount_minor": 1000 },
            "approval": { "token": "x" }
        });
        for (env, op) in [(drawer, "drawer_opened"), (discard, "record_discard")] {
            let parsed: ReplayOp =
                serde_json::from_value(env).unwrap_or_else(|e| panic!("{op}: {e}"));
            assert_eq!(parsed.op(), op);
            assert!(OPS.contains(&op), "{op} is not in OPS");
        }
    }

    /// A customer edited at the till (`update_customer`) and a customer
    /// created with the time it was made, as `replay_envelope` builds them.
    /// Every field beyond the ids is optional, so an older till's envelope
    /// (no `created_at`, no `edit_id`) still reads.
    #[test]
    fn the_customer_edit_is_a_current_op_and_its_extras_are_optional() {
        let t = "00000000-0000-4000-8000-000000000001";
        let edit = serde_json::json!({
            "op": "update_customer", "teller_id": t, "customer_id": t, "edit_id": t,
            "branch_id": t, "edited_at": "2026-09-24T09:00:00Z",
            "request": { "name": "Mona Adel", "phone": "" }
        });
        match serde_json::from_value::<ReplayOp>(edit).unwrap() {
            ReplayOp::UpdateCustomer {
                edit_id,
                branch_id,
                edited_at,
                ..
            } => {
                assert!(edit_id.is_some() && branch_id.is_some());
                assert_eq!(edited_at.as_deref(), Some("2026-09-24T09:00:00Z"));
            }
            other => panic!("landed on {}", other.op()),
        }
        let bare = serde_json::json!({
            "op": "update_customer", "teller_id": t, "customer_id": t, "request": {}
        });
        assert_eq!(
            serde_json::from_value::<ReplayOp>(bare).unwrap().op(),
            "update_customer"
        );
        assert!(OPS.contains(&"update_customer"));

        let created = serde_json::json!({
            "op": "create_customer", "teller_id": t, "created_at": "2026-09-24T09:00:00Z",
            "request": { "id": t, "name": "Mona" }
        });
        match serde_json::from_value::<ReplayOp>(created).unwrap() {
            ReplayOp::CreateCustomer { created_at, .. } => {
                assert_eq!(created_at.as_deref(), Some("2026-09-24T09:00:00Z"));
            }
            other => panic!("landed on {}", other.op()),
        }
        // An older till sends no `created_at`.
        let old = serde_json::json!({
            "op": "create_customer", "teller_id": t, "request": { "id": t, "name": "Mona" }
        });
        assert_eq!(
            serde_json::from_value::<ReplayOp>(old).unwrap().op(),
            "create_customer"
        );
    }

    #[test]
    fn the_aliases_land_on_the_current_ops() {
        let t = "00000000-0000-4000-8000-000000000001";
        for (old, new) in ALIASES {
            let env = serde_json::json!({
                "op": old, "teller_id": t, "branch_id": t, "till_id": t, "request": {}
            });
            let parsed: ReplayOp = serde_json::from_value(env).unwrap();
            assert_eq!(parsed.op(), *new);
        }
    }
}
