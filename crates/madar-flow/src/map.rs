//! What the kitchen and an online order's own steps mean in the flow's words.
//!
//! ## The kitchen
//!
//! A kitchen ticket that turns `ready` (its last line bumped) sends
//! [`Action::Ready`] to the unit it was fired for; one that goes back to
//! `firing` (a recall) sends [`Action::Unready`]. A `voided` kitchen ticket
//! says nothing: whether the sale or round is gone is the bill's to say
//! ([`crate::flow::round_is_gone`], a void, a refund).
//!
//! ## Online orders
//!
//! They keep their own steps and their own screens; nothing here moves them.
//! They are READ in the flow's words so they sit in the same queue and the
//! same speed report:
//!
//! | online step | flow step |
//! |---|---|
//! | `received` | not in the flow yet (nobody accepted it) |
//! | `confirmed`, `preparing` | preparing |
//! | `ready` | ready |
//! | `out_for_delivery` | ready, marked "on the way" (the flow has no such step: it has left the counter but the customer does not have it) |
//! | `delivered` | handed over (picked up, or delivered) |
//! | `cancelled` | cancelled |
//! | `rejected` | never in the flow (it was never accepted) |
//!
//! The wait starts when the order was ACCEPTED (the first time it left
//! `received`).

use serde::{Deserialize, Serialize};

use crate::flow::{Action, State, Step};

/// What a kitchen ticket's status says to the unit it was fired for.
/// `status` is `kitchen_tickets.status`: `firing`, `ready` or `voided`.
#[must_use]
pub fn from_kitchen(status: &str) -> Option<Action> {
    match status {
        "ready" => Some(Action::Ready),
        "firing" => Some(Action::Unready),
        _ => None,
    }
}

/// An online order, as its own row has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct OnlineOrder {
    /// `delivery_orders.status`.
    pub status: String,
    /// When it was placed. Epoch milliseconds, like every instant here.
    pub created_at: i64,
    /// When it first left `received`. Rows from before this was recorded have
    /// none: the wait is then counted from the oldest step time they carry.
    pub accepted_at: Option<i64>,
    pub confirmed_at: Option<i64>,
    pub preparing_at: Option<i64>,
    pub ready_at: Option<i64>,
    pub out_for_delivery_at: Option<i64>,
    pub delivered_at: Option<i64>,
    pub cancelled_at: Option<i64>,
    /// Who charged it at the door (the picked person, else the till's).
    pub delivered_by: Option<String>,
}

/// An online order in the flow's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct OnlineView {
    pub state: State,
    /// It is `out_for_delivery`: shown as ready, with "on the way" beside it.
    pub on_the_way: bool,
}

/// The flow step of an online status, or `None` for one that is not in the
/// flow (`received`, `rejected`, or a word this build does not know).
#[must_use]
pub fn online_step(status: &str) -> Option<Step> {
    match status {
        "confirmed" | "preparing" => Some(Step::Preparing),
        "ready" | "out_for_delivery" => Some(Step::Ready),
        "delivered" => Some(Step::HandedOver),
        "cancelled" => Some(Step::Cancelled),
        _ => None,
    }
}

/// An online order read as a flow unit, or `None` when it is not in the flow.
#[must_use]
pub fn from_online(o: &OnlineOrder) -> Option<OnlineView> {
    let step = online_step(&o.status)?;
    // Accepted: recorded, or (older rows) the oldest step time left on the
    // row; a row with no time at all began when it was placed.
    let started_at = o.accepted_at.unwrap_or_else(|| {
        [
            o.confirmed_at,
            o.preparing_at,
            o.ready_at,
            o.out_for_delivery_at,
            o.delivered_at,
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(o.created_at)
    });
    let at = |t: Option<i64>| t.map(|t| t.max(started_at));
    let (ready_at, done_at, done_by) = match step {
        Step::Preparing => (None, None, None),
        Step::Ready => (at(o.ready_at.or(o.out_for_delivery_at)), None, None),
        Step::HandedOver => (
            at(o.ready_at),
            at(o.delivered_at).or(Some(started_at)),
            o.delivered_by.clone(),
        ),
        Step::Cancelled | Step::ClosedAtTillClose => {
            (None, at(o.cancelled_at).or(Some(started_at)), None)
        }
    };
    Some(OnlineView {
        state: State {
            step,
            started_at,
            ready_at,
            done_at,
            done_by,
        },
        on_the_way: o.status == "out_for_delivery",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(status: &str) -> OnlineOrder {
        OnlineOrder {
            status: status.into(),
            created_at: 1_000,
            accepted_at: None,
            confirmed_at: None,
            preparing_at: None,
            ready_at: None,
            out_for_delivery_at: None,
            delivered_at: None,
            cancelled_at: None,
            delivered_by: None,
        }
    }

    #[test]
    fn an_order_nobody_accepted_is_not_in_the_flow() {
        assert_eq!(from_online(&order("received")), None);
        assert_eq!(from_online(&order("rejected")), None);
        assert_eq!(from_online(&order("something_new")), None);
    }

    #[test]
    fn out_for_delivery_reads_as_ready_and_on_the_way() {
        let mut o = order("out_for_delivery");
        o.accepted_at = Some(5_000);
        o.out_for_delivery_at = Some(9_000);
        let v = from_online(&o).unwrap();
        assert_eq!(v.state.step, Step::Ready);
        assert!(v.on_the_way);
        assert_eq!(v.state.started_at, 5_000);
        assert_eq!(v.state.ready_at, Some(9_000));
        assert_eq!(v.state.done_at, None);
    }

    #[test]
    fn delivered_is_handed_over_by_whoever_charged_it() {
        let mut o = order("delivered");
        o.accepted_at = Some(5_000);
        o.delivered_at = Some(65_000);
        o.delivered_by = Some("u9".into());
        let v = from_online(&o).unwrap();
        assert_eq!(v.state.step, Step::HandedOver);
        assert_eq!(v.state.done_at, Some(65_000));
        assert_eq!(v.state.done_by.as_deref(), Some("u9"));
        assert!(!v.on_the_way);
    }

    #[test]
    fn an_older_row_counts_from_the_oldest_step_time_it_kept() {
        let mut o = order("ready");
        o.ready_at = Some(7_000);
        assert_eq!(from_online(&o).unwrap().state.started_at, 7_000);
        let bare = order("preparing");
        assert_eq!(from_online(&bare).unwrap().state.started_at, 1_000);
    }

    #[test]
    fn the_kitchen_says_ready_and_recall_and_nothing_else() {
        assert_eq!(from_kitchen("ready"), Some(Action::Ready));
        assert_eq!(from_kitchen("firing"), Some(Action::Unready));
        assert_eq!(from_kitchen("voided"), None);
    }
}
