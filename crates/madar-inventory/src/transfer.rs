//! The stock-transfer lifecycle (WAREHOUSE_DESIGN.md §5).
//!
//! ```text
//! requested ──accept──▶ draft ──dispatch──▶ dispatched ──receive──▶ received
//!     │                   │                     │
//!     └─decline/cancel──▶ cancelled ◀──cancel───┴ (a dispatched cancel returns the stock)
//! ```
//!
//! A transfer starts as a `requested` draft (the destination asks) or as a
//! plain `draft` (the source sends without being asked). Stock moves twice:
//! out of the source at dispatch, into the destination at receive. A received
//! transfer is final; a mistake is fixed by a transfer the other way.

use madar_authz::Cap;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

use crate::milli;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    /// The destination asked for stock; the source has not answered.
    Requested,
    /// The source is preparing it. Nothing has moved.
    Draft,
    /// Left the source; in transit. Not on hand anywhere.
    Dispatched,
    /// Landed at the destination. Final.
    Received,
    /// Stopped. Final.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Change lines or quantities (the side that owns the current step).
    Edit,
    /// The source turns a request into its draft.
    Accept,
    /// The source refuses a request.
    Decline,
    /// Stock leaves the source.
    Dispatch,
    /// Stock lands at the destination.
    Receive,
    /// Stop it. After dispatch this returns the stock to the source.
    Cancel,
    /// The receiving side ends a part-received transfer (what has not
    /// arrived becomes a difference).
    Close,
    /// The sending side settles a difference on a received transfer.
    Resolve,
}

/// Implements `as_str`, `FromStr` and `TryFrom<String>` for an enum whose
/// Postgres text column holds the snake_case label.
macro_rules! labels {
    ($t:ident, $what:literal, { $($v:ident => $s:literal),+ $(,)? }) => {
        impl $t {
            /// The label the Postgres text column holds.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $($t::$v => $s),+ }
            }
        }
        impl core::str::FromStr for $t {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($s => Ok($t::$v),)+
                    other => Err(format!(concat!("unknown ", $what, " '{}'"), other)),
                }
            }
        }
        /// So a backend can read the text column directly.
        impl TryFrom<String> for $t {
            type Error = String;
            fn try_from(s: String) -> Result<Self, Self::Error> {
                s.parse()
            }
        }
    };
}

/// How an organisation lets stock move between its locations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TransferRule {
    /// Today: the source may send without being asked.
    #[default]
    Open,
    /// The receiving side must ask (or the source must propose and the other
    /// side accept) before anything is prepared.
    RequestAccept,
}
labels!(TransferRule, "transfer rule", { Open => "open", RequestAccept => "request_accept" });

/// What a transfer is priced at between two locations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TransferPricing {
    /// At the source's cost.
    #[default]
    Cost,
    /// At the source's cost plus a markup in basis points.
    CostPlus,
}
labels!(TransferPricing, "transfer pricing", { Cost => "cost", CostPlus => "cost_plus" });

/// Whose location the caller must work at to take an action. Also "who
/// started the transfer" (`StockTransfer::initiated_by`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Source,
    #[default]
    Destination,
}
labels!(Side, "side", { Source => "source", Destination => "destination" });

impl Side {
    /// The other end of the transfer.
    #[must_use]
    pub fn other(self) -> Side {
        match self {
            Side::Source => Side::Destination,
            Side::Destination => Side::Source,
        }
    }
}

/// What an allowed action needs and leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub side: Side,
    pub cap: Cap,
    pub next: TransferStatus,
}

/// The one table. `None` = the action is not open in this status (409).
///
/// Capabilities: everything that moves nothing or answers a request is
/// `inventory.transfers.create` (a branch manager holds it); receiving is
/// `.edit` ("Receive or edit stock transfers"); only cancelling stock that is
/// already in transit is `.delete` (owner by default), because it moves stock.
#[must_use]
pub fn step(status: TransferStatus, action: Action) -> Option<Step> {
    use Action as A;
    use Side::*;
    use TransferStatus as S;
    let (side, cap, next) = match (status, action) {
        (S::Requested, A::Edit) => (Destination, Cap::InventoryTransfersCreate, S::Requested),
        (S::Requested, A::Cancel) => (Destination, Cap::InventoryTransfersCreate, S::Cancelled),
        (S::Requested, A::Accept) => (Source, Cap::InventoryTransfersCreate, S::Draft),
        (S::Requested, A::Decline) => (Source, Cap::InventoryTransfersCreate, S::Cancelled),
        (S::Draft, A::Edit) => (Source, Cap::InventoryTransfersCreate, S::Draft),
        (S::Draft, A::Dispatch) => (Source, Cap::InventoryTransfersCreate, S::Dispatched),
        (S::Draft, A::Cancel) => (Source, Cap::InventoryTransfersCreate, S::Cancelled),
        (S::Dispatched, A::Receive) => (Destination, Cap::InventoryTransfersEdit, S::Received),
        (S::Dispatched, A::Cancel) => (Source, Cap::InventoryTransfersDelete, S::Cancelled),
        _ => return None,
    };
    Some(Step { side, cap, next })
}

/// [`step`] for a transfer started by `initiated`: the swap. In `requested`,
/// `Edit`/`Cancel` belong to the side that started it and `Accept`/`Decline`
/// to the OTHER side (a proposal from the source is answered by the
/// destination). Every other cell is [`step`]'s, plus the two new actions:
/// the destination closes a dispatched transfer, the source resolves a
/// difference on a received one.
#[must_use]
pub fn step_for(initiated: Side, status: TransferStatus, action: Action) -> Option<Step> {
    use Action as A;
    use TransferStatus as S;
    let create = Cap::InventoryTransfersCreate;
    match (status, action) {
        (S::Requested, A::Edit) => Some(Step {
            side: initiated,
            cap: create,
            next: S::Requested,
        }),
        (S::Requested, A::Cancel) => Some(Step {
            side: initiated,
            cap: create,
            next: S::Cancelled,
        }),
        (S::Requested, A::Accept) => Some(Step {
            side: initiated.other(),
            cap: create,
            next: S::Draft,
        }),
        (S::Requested, A::Decline) => Some(Step {
            side: initiated.other(),
            cap: create,
            next: S::Cancelled,
        }),
        (S::Dispatched, A::Close) => Some(Step {
            side: Side::Destination,
            cap: Cap::InventoryTransfersEdit,
            next: S::Received,
        }),
        (S::Received, A::Resolve) => Some(Step {
            side: Side::Source,
            cap: Cap::InventoryTransfersApprove,
            next: S::Received,
        }),
        _ => step(status, action),
    }
}

/// Under `request_accept` a draft's lines are fixed (only notes change).
#[must_use]
pub fn lines_fixed(rule: TransferRule, status: TransferStatus) -> bool {
    rule == TransferRule::RequestAccept && status == TransferStatus::Draft
}

/// Under `request_accept` a plain draft is refused: the transfer must be a
/// request or a proposal.
#[must_use]
pub fn needs_acceptance(rule: TransferRule, request: bool, propose: bool) -> bool {
    rule == TransferRule::RequestAccept && !request && !propose
}

/// Accepting a transfer worth `value_piastres` or more needs an approver.
#[must_use]
pub fn needs_approver(value_piastres: i64, approve_over: Option<i64>) -> bool {
    approve_over.is_some_and(|t| value_piastres >= t)
}

/// One dispatch line, judged. `short` = planned − sent, 0 or more.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DispatchLine {
    pub short: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DispatchRefusal {
    /// Sending below zero.
    Negative,
    /// Sending more than was accepted.
    MoreThanPlanned,
    /// Sending less than planned with no note saying why.
    LessNeedsNote,
}

/// Judge one line at dispatch. A note of only whitespace is no note; sending
/// 0 is allowed with a note (the line is not sent).
pub fn check_dispatch_line(
    planned: f64,
    sent: f64,
    note: Option<&str>,
) -> Result<DispatchLine, DispatchRefusal> {
    let (plan, got) = (milli(planned), milli(sent));
    if got < 0 {
        return Err(DispatchRefusal::Negative);
    }
    if got > plan {
        return Err(DispatchRefusal::MoreThanPlanned);
    }
    if got < plan && note.is_none_or(|n| n.trim().is_empty()) {
        return Err(DispatchRefusal::LessNeedsNote);
    }
    Ok(DispatchLine {
        short: crate::from_milli(plan - got),
    })
}

/// How one line arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[serde(rename_all = "snake_case")]
pub enum Arrival {
    Exact,
    /// Less than sent: the gap is a transit loss.
    Short,
    /// More than sent: allowed only with a note.
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[serde(rename_all = "snake_case")]
pub enum ReceiveRefusal {
    /// `qty_received` below zero.
    Negative,
    /// More than sent with no note saying why.
    OverNeedsNote,
}

/// A received line, judged. `difference` = received − sent (negative when
/// short), in the unit, to the thousandth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct LineCheck {
    pub arrival: Arrival,
    pub difference: f64,
}

/// Judge one line at receive. A note of only whitespace is no note.
pub fn check_receive_line(
    qty_sent: f64,
    qty_received: f64,
    note: Option<&str>,
) -> Result<LineCheck, ReceiveRefusal> {
    let (sent, got) = (milli(qty_sent), milli(qty_received));
    if got < 0 {
        return Err(ReceiveRefusal::Negative);
    }
    let arrival = match got.cmp(&sent) {
        std::cmp::Ordering::Equal => Arrival::Exact,
        std::cmp::Ordering::Less => Arrival::Short,
        std::cmp::Ordering::Greater => {
            if note.is_none_or(|n| n.trim().is_empty()) {
                return Err(ReceiveRefusal::OverNeedsNote);
            }
            Arrival::Over
        }
    };
    Ok(LineCheck {
        arrival,
        difference: crate::from_milli(got - sent),
    })
}

/// Judge one line at a (possibly partial) receipt: `now` is what arrived in
/// this receipt, `received_so_far` what earlier receipts took. The running
/// sum is checked as [`check_receive_line`] checks a whole receive.
pub fn check_receipt_line(
    sent: f64,
    received_so_far: f64,
    now: f64,
    note: Option<&str>,
) -> Result<LineCheck, ReceiveRefusal> {
    let now_m = milli(now);
    if now_m < 0 {
        return Err(ReceiveRefusal::Negative);
    }
    let total = crate::from_milli(milli(received_so_far) + now_m);
    check_receive_line(sent, total, note)
}

/// The price between locations: cost × (10000 + markup) / 10000, 6 decimals,
/// half away from zero.
#[must_use]
pub fn transfer_price(unit_cost: Decimal, markup_bp: u32) -> Decimal {
    let factor = Decimal::from(10_000u64 + u64::from(markup_bp));
    (unit_cost * factor / Decimal::from(10_000u64))
        .round_dp_with_strategy(6, RoundingStrategy::MidpointAwayFromZero)
}

/// How a difference (received − sent) on a closed transfer is settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DifferenceResolution {
    /// Short: it was lost in transit; someone is charged ([`ChargedTo`]).
    Loss,
    /// Short: send the shortfall again (a linked draft).
    Resend,
    /// Short: it never left the source.
    NotSent,
    /// Over: the source sent more than it recorded; correct the source.
    SenderCorrection,
    /// Over: the destination keeps the extra.
    Keep,
}
labels!(DifferenceResolution, "difference resolution", {
    Loss => "loss",
    Resend => "resend",
    NotSent => "not_sent",
    SenderCorrection => "sender_correction",
    Keep => "keep",
});

/// Who bears a transit loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ChargedTo {
    Source,
    Destination,
    Carrier,
}
labels!(ChargedTo, "charged to", { Source => "source", Destination => "destination", Carrier => "carrier" });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DifferenceState {
    Open,
    Resolved,
}
labels!(DifferenceState, "difference state", { Open => "open", Resolved => "resolved" });

/// What settling a difference does to stock.
///
/// `source_qty` > 0 is a `transfer_in` back at the SOURCE at the frozen cost
/// ("it never left"); `source_qty` < 0 is a `transfer_out` of the extra at the
/// source. Either way the company's value nets to zero: `−sent + received +
/// source_qty = 0`. `resend_qty` is the quantity of the follow-up draft.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub source_qty: f64,
    pub resend_qty: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolveRefusal {
    /// Received equals sent.
    NoDifference,
    /// A short-only resolution on an over, or the reverse.
    DoesntFit,
    /// `loss` needs `charged_to`.
    ChargedToNeeded,
    /// `charged_to` is for `loss` only.
    ChargedToOnlyForLoss,
}

/// Settle a difference. `difference` = received − sent (negative = short).
pub fn resolve(
    difference: f64,
    resolution: DifferenceResolution,
    charged_to: Option<ChargedTo>,
) -> Result<Outcome, ResolveRefusal> {
    use DifferenceResolution as R;
    let d = milli(difference);
    if d == 0 {
        return Err(ResolveRefusal::NoDifference);
    }
    if charged_to.is_some() && resolution != R::Loss {
        return Err(ResolveRefusal::ChargedToOnlyForLoss);
    }
    let nothing = Outcome {
        source_qty: 0.0,
        resend_qty: 0.0,
    };
    if d < 0 {
        let gap = crate::from_milli(-d);
        match resolution {
            R::Loss => {
                if charged_to.is_none() {
                    return Err(ResolveRefusal::ChargedToNeeded);
                }
                Ok(nothing)
            }
            R::Resend => Ok(Outcome {
                source_qty: 0.0,
                resend_qty: gap,
            }),
            R::NotSent => Ok(Outcome {
                source_qty: gap,
                resend_qty: 0.0,
            }),
            R::SenderCorrection | R::Keep => Err(ResolveRefusal::DoesntFit),
        }
    } else {
        match resolution {
            R::SenderCorrection => Ok(Outcome {
                source_qty: crate::from_milli(-d),
                resend_qty: 0.0,
            }),
            R::Keep => Ok(nothing),
            R::Loss | R::Resend | R::NotSent => Err(ResolveRefusal::DoesntFit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dispatched_transfer_can_be_received() {
        for s in [
            TransferStatus::Requested,
            TransferStatus::Draft,
            TransferStatus::Received,
            TransferStatus::Cancelled,
        ] {
            assert_eq!(step(s, Action::Receive), None, "{s:?}");
        }
        let r = step(TransferStatus::Dispatched, Action::Receive).unwrap();
        assert_eq!(
            (r.side, r.next),
            (Side::Destination, TransferStatus::Received)
        );
    }

    #[test]
    fn finals_are_final() {
        for a in [
            Action::Edit,
            Action::Accept,
            Action::Decline,
            Action::Dispatch,
            Action::Receive,
            Action::Cancel,
        ] {
            assert_eq!(step(TransferStatus::Received, a), None);
            assert_eq!(step(TransferStatus::Cancelled, a), None);
        }
    }

    #[test]
    fn over_receive_needs_a_note() {
        assert_eq!(
            check_receive_line(5.0, 5.5, None),
            Err(ReceiveRefusal::OverNeedsNote)
        );
        assert_eq!(
            check_receive_line(5.0, 5.5, Some("  ")),
            Err(ReceiveRefusal::OverNeedsNote)
        );
        assert_eq!(
            check_receive_line(5.0, 5.5, Some("miscounted"))
                .unwrap()
                .arrival,
            Arrival::Over
        );
        // Float noise below a thousandth is not "over".
        assert_eq!(
            check_receive_line(0.3, 0.1 + 0.2, None).unwrap().arrival,
            Arrival::Exact
        );
        let short = check_receive_line(10.0, 7.25, None).unwrap();
        assert_eq!((short.arrival, short.difference), (Arrival::Short, -2.75));
        assert_eq!(
            check_receive_line(1.0, -0.001, None),
            Err(ReceiveRefusal::Negative)
        );
    }

    const OLD: [Action; 6] = [
        Action::Edit,
        Action::Accept,
        Action::Decline,
        Action::Dispatch,
        Action::Receive,
        Action::Cancel,
    ];
    const STATUSES: [TransferStatus; 5] = [
        TransferStatus::Requested,
        TransferStatus::Draft,
        TransferStatus::Dispatched,
        TransferStatus::Received,
        TransferStatus::Cancelled,
    ];

    #[test]
    fn step_for_destination_is_step() {
        for s in STATUSES {
            for a in OLD {
                assert_eq!(step_for(Side::Destination, s, a), step(s, a), "{s:?} {a:?}");
            }
        }
    }

    #[test]
    fn the_new_actions_are_not_in_step() {
        for s in STATUSES {
            assert_eq!(step(s, Action::Close), None);
            assert_eq!(step(s, Action::Resolve), None);
        }
    }

    #[test]
    fn a_proposal_is_answered_by_the_destination() {
        use TransferStatus::Requested;
        let st = |a| step_for(Side::Source, Requested, a).unwrap();
        assert_eq!(st(Action::Edit).side, Side::Source);
        assert_eq!(st(Action::Cancel).side, Side::Source);
        assert_eq!(st(Action::Accept).side, Side::Destination);
        assert_eq!(st(Action::Decline).side, Side::Destination);
        assert_eq!(st(Action::Accept).next, TransferStatus::Draft);
        assert_eq!(st(Action::Decline).next, TransferStatus::Cancelled);
        // Past the request the swap changes nothing.
        for s in [TransferStatus::Draft, TransferStatus::Dispatched] {
            for a in OLD {
                assert_eq!(step_for(Side::Source, s, a), step(s, a));
            }
        }
    }

    #[test]
    fn close_and_resolve_cells() {
        for who in [Side::Source, Side::Destination] {
            let c = step_for(who, TransferStatus::Dispatched, Action::Close).unwrap();
            assert_eq!(
                (c.side, c.cap, c.next),
                (
                    Side::Destination,
                    Cap::InventoryTransfersEdit,
                    TransferStatus::Received
                )
            );
            let r = step_for(who, TransferStatus::Received, Action::Resolve).unwrap();
            assert_eq!(
                (r.side, r.cap, r.next),
                (
                    Side::Source,
                    Cap::InventoryTransfersApprove,
                    TransferStatus::Received
                )
            );
            for s in [
                TransferStatus::Requested,
                TransferStatus::Draft,
                TransferStatus::Received,
                TransferStatus::Cancelled,
            ] {
                assert_eq!(step_for(who, s, Action::Close), None);
            }
            for s in [
                TransferStatus::Requested,
                TransferStatus::Draft,
                TransferStatus::Dispatched,
                TransferStatus::Cancelled,
            ] {
                assert_eq!(step_for(who, s, Action::Resolve), None);
            }
        }
    }

    #[test]
    fn labels_round_trip() {
        for v in [TransferRule::Open, TransferRule::RequestAccept] {
            assert_eq!(v.as_str().parse::<TransferRule>(), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
        }
        for v in [TransferPricing::Cost, TransferPricing::CostPlus] {
            assert_eq!(TransferPricing::try_from(v.as_str().to_string()), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
        }
        for v in [Side::Source, Side::Destination] {
            assert_eq!(v.as_str().parse::<Side>(), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
            assert_eq!(v.other().other(), v);
        }
        for v in [
            DifferenceResolution::Loss,
            DifferenceResolution::Resend,
            DifferenceResolution::NotSent,
            DifferenceResolution::SenderCorrection,
            DifferenceResolution::Keep,
        ] {
            assert_eq!(v.as_str().parse::<DifferenceResolution>(), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
        }
        for v in [
            ChargedTo::Source,
            ChargedTo::Destination,
            ChargedTo::Carrier,
        ] {
            assert_eq!(v.as_str().parse::<ChargedTo>(), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
        }
        for v in [DifferenceState::Open, DifferenceState::Resolved] {
            assert_eq!(v.as_str().parse::<DifferenceState>(), Ok(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.as_str());
        }
        assert_eq!(TransferRule::default(), TransferRule::Open);
        assert_eq!(TransferPricing::default(), TransferPricing::Cost);
        assert_eq!(Side::default(), Side::Destination);
        assert!("x".parse::<Side>().is_err());
    }

    #[test]
    fn lines_fixed_only_for_a_request_accept_draft() {
        for s in STATUSES {
            assert_eq!(
                lines_fixed(TransferRule::RequestAccept, s),
                s == TransferStatus::Draft
            );
            assert!(!lines_fixed(TransferRule::Open, s));
        }
    }

    #[test]
    fn a_plain_draft_needs_acceptance_under_request_accept() {
        assert!(needs_acceptance(TransferRule::RequestAccept, false, false));
        assert!(!needs_acceptance(TransferRule::RequestAccept, true, false));
        assert!(!needs_acceptance(TransferRule::RequestAccept, false, true));
        for (r, p) in [(false, false), (true, false), (false, true)] {
            assert!(!needs_acceptance(TransferRule::Open, r, p));
        }
    }

    #[test]
    fn approver_at_or_over_the_limit() {
        assert!(!needs_approver(1_000_000, None));
        assert!(!needs_approver(9_999, Some(10_000)));
        assert!(needs_approver(10_000, Some(10_000)));
        assert!(needs_approver(10_001, Some(10_000)));
    }

    #[test]
    fn dispatch_checks() {
        assert_eq!(
            check_dispatch_line(10.0, 10.0, None),
            Ok(DispatchLine { short: 0.0 })
        );
        assert_eq!(
            check_dispatch_line(10.0, 7.5, None),
            Err(DispatchRefusal::LessNeedsNote)
        );
        assert_eq!(
            check_dispatch_line(10.0, 7.5, Some("  ")),
            Err(DispatchRefusal::LessNeedsNote)
        );
        assert_eq!(
            check_dispatch_line(10.0, 7.5, Some("truck full")),
            Ok(DispatchLine { short: 2.5 })
        );
        assert_eq!(
            check_dispatch_line(10.0, 0.0, Some("none left")),
            Ok(DispatchLine { short: 10.0 })
        );
        assert_eq!(
            check_dispatch_line(10.0, 0.0, None),
            Err(DispatchRefusal::LessNeedsNote)
        );
        assert_eq!(
            check_dispatch_line(10.0, 10.5, Some("x")),
            Err(DispatchRefusal::MoreThanPlanned)
        );
        assert_eq!(
            check_dispatch_line(10.0, -1.0, Some("x")),
            Err(DispatchRefusal::Negative)
        );
        // Float noise below a thousandth is not "less" or "more".
        assert_eq!(
            check_dispatch_line(0.3, 0.1 + 0.2, None),
            Ok(DispatchLine { short: 0.0 })
        );
    }

    #[test]
    fn receipt_checks_run_on_the_running_sum() {
        let ok = |sent, so_far, now, note| check_receipt_line(sent, so_far, now, note);
        let first = ok(10.0, 0.0, 4.0, None).unwrap();
        assert_eq!((first.arrival, first.difference), (Arrival::Short, -6.0));
        let second = ok(10.0, 4.0, 6.0, None).unwrap();
        assert_eq!((second.arrival, second.difference), (Arrival::Exact, 0.0));
        // Two partial receipts, then more than was sent.
        assert_eq!(
            ok(10.0, 10.0, 0.5, None),
            Err(ReceiveRefusal::OverNeedsNote)
        );
        let over = ok(10.0, 10.0, 0.5, Some("found more")).unwrap();
        assert_eq!((over.arrival, over.difference), (Arrival::Over, 0.5));
        assert_eq!(ok(10.0, 4.0, -1.0, None), Err(ReceiveRefusal::Negative));
        assert_eq!(
            ok(10.0, 4.0, -0.001, Some("x")),
            Err(ReceiveRefusal::Negative)
        );
        let nothing = ok(10.0, 0.0, 0.0, None).unwrap();
        assert_eq!(
            (nothing.arrival, nothing.difference),
            (Arrival::Short, -10.0)
        );
        assert_eq!(ok(0.3, 0.1, 0.2, None).unwrap().arrival, Arrival::Exact);
    }

    fn dec(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn transfer_prices() {
        assert_eq!(transfer_price(dec("66.666667"), 2000), dec("80.000000"));
        assert_eq!(transfer_price(dec("100"), 0), dec("100"));
        assert_eq!(transfer_price(dec("100"), 1500), dec("115"));
        assert_eq!(transfer_price(dec("0.5"), 1), dec("0.50005"));
        assert_eq!(transfer_price(dec("0"), 5000), dec("0"));
        assert_eq!(transfer_price(dec("333.333333"), 1000), dec("366.666666"));
        // The seventh decimal at the midpoint rounds away from zero.
        assert_eq!(transfer_price(dec("1.0000005"), 0), dec("1.000001"));
        assert_eq!(transfer_price(dec("-1.0000005"), 0), dec("-1.000001"));
    }

    fn out(source_qty: f64, resend_qty: f64) -> Result<Outcome, ResolveRefusal> {
        Ok(Outcome {
            source_qty,
            resend_qty,
        })
    }

    #[test]
    fn resolve_table() {
        use DifferenceResolution as R;
        assert_eq!(
            resolve(0.0, R::Keep, None),
            Err(ResolveRefusal::NoDifference)
        );
        assert_eq!(
            resolve(0.0004, R::Keep, None),
            Err(ResolveRefusal::NoDifference)
        );
        // Short.
        assert_eq!(
            resolve(-2.5, R::Loss, Some(ChargedTo::Carrier)),
            out(0.0, 0.0)
        );
        assert_eq!(
            resolve(-2.5, R::Loss, None),
            Err(ResolveRefusal::ChargedToNeeded)
        );
        assert_eq!(resolve(-2.5, R::Resend, None), out(0.0, 2.5));
        assert_eq!(resolve(-2.5, R::NotSent, None), out(2.5, 0.0));
        assert_eq!(
            resolve(-2.5, R::SenderCorrection, None),
            Err(ResolveRefusal::DoesntFit)
        );
        assert_eq!(resolve(-2.5, R::Keep, None), Err(ResolveRefusal::DoesntFit));
        // Over.
        assert_eq!(resolve(1.25, R::SenderCorrection, None), out(-1.25, 0.0));
        assert_eq!(resolve(1.25, R::Keep, None), out(0.0, 0.0));
        for r in [R::Loss, R::Resend, R::NotSent] {
            assert_eq!(resolve(1.25, r, None), Err(ResolveRefusal::DoesntFit));
        }
        // charged_to is for loss only.
        assert_eq!(
            resolve(-2.5, R::Resend, Some(ChargedTo::Source)),
            Err(ResolveRefusal::ChargedToOnlyForLoss)
        );
        assert_eq!(
            resolve(1.25, R::Keep, Some(ChargedTo::Carrier)),
            Err(ResolveRefusal::ChargedToOnlyForLoss)
        );
        assert_eq!(
            resolve(1.25, R::Loss, Some(ChargedTo::Source)),
            Err(ResolveRefusal::DoesntFit)
        );
    }

    #[test]
    fn the_ledger_law() {
        use DifferenceResolution as R;
        // −sent + received + source_qty = 0 in thousandths.
        for (sent, received, r) in [
            (8.0, 5.0, R::NotSent),
            (0.125, 0.0, R::NotSent),
            (10.0, 9.875, R::NotSent),
            (5.0, 8.0, R::SenderCorrection),
            (1.0, 1.125, R::SenderCorrection),
            (0.3, 0.4, R::SenderCorrection),
        ] {
            let o = resolve(received - sent, r, None).unwrap();
            assert_eq!(
                milli(-sent) + milli(received) + milli(o.source_qty),
                0,
                "{sent} {received} {r:?}"
            );
        }
    }
}
