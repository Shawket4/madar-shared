//! # madar-inventory
//!
//! Warehouse and stock-transfer rules the backend (MadarRust `inventory/`)
//! and any client that drives transfers must agree on, in ONE copy
//! (`WAREHOUSE_DESIGN.md` in MadarRust):
//!
//! - [`transfer`]: the transfer lifecycle — which side may take which action
//!   in which status, the capability it needs, and the status it leads to;
//!   and the receive check for one line (short, exact, over; an over-receive
//!   needs a note);
//!   Transfers v2 adds, all additive: an org-wide rule ([`transfer::TransferRule`],
//!   `request_accept` = nothing is prepared until asked for or proposed and
//!   accepted) and [`transfer::step_for`], where a proposal from the source is
//!   answered by the destination; partial receipts (`check_receipt_line`
//!   checks the running sum, `Close` ends a part-received transfer); differences
//!   (received − sent) settled by [`transfer::resolve`] (loss, resend, never
//!   sent, sender correction, keep) so company stock value nets to zero; and
//!   internal pricing ([`transfer::transfer_price`], cost or cost plus a
//!   markup in basis points). Pinned by `vectors/transfer_vectors.json`;
//! - [`replenish`]: how much a warehouse should send a branch;
//! - [`purchase`]: purchase-order money — a line's cost and unit cost, what a
//!   delivery cost (pro rata), the order dialog's estimate;
//! - [`count`]: which stock-count row needs a variance reason;
//! - [`price_list`]: which supplier price line prices an order line (priority
//!   picks the supplier, price decides within it), its cost, the due date, and
//!   the price-list API bodies;
//! - [`po`]: the purchase-order lifecycle (what each status allows, the
//!   approval line, receipt status, returns) and its API bodies;
//! - [`api`]: the request and response bodies of the transfer and
//!   replenishment endpoints (OpenAPI schemas behind the `utoipa` feature);
//! - [`production`]: the factory's math (scaling a BOM, order cost, yield, the
//!   plan, the BOM graph check, stock age), pinned by
//!   `vectors/production_vectors.json`;
//! - [`production_api`]: the request and response bodies of the production
//!   endpoints.
//!
//! Quantities travel as JSON numbers in the ingredient's base stock unit and
//! are stored `numeric(12,3)`. Every comparison here is made in whole
//! thousandths ([`milli`]) so float noise never decides a refusal.
//! Pinned by `vectors/inventory_vectors.json`; purchases by
//! `vectors/purchase_vectors.json`, counts by `vectors/count_vectors.json`.

pub mod api;
pub mod count;
pub mod po;
pub mod price_list;
pub mod production;
pub mod production_api;
pub mod purchase;
pub mod replenish;
pub mod transfer;
pub mod vectors;

/// A quantity in whole thousandths of its unit (the `numeric(12,3)` grain).
#[allow(
    clippy::cast_possible_truncation,
    reason = "`as` saturates (NaN reads 0); a numeric(12,3) quantity is far inside i64 in thousandths"
)]
pub fn milli(q: f64) -> i64 {
    (q * 1000.0).round() as i64
}

/// Back from thousandths to a quantity.
pub fn from_milli(m: i64) -> f64 {
    m as f64 / 1000.0
}
