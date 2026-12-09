//! The steps, the events and the fold.
//!
//! A unit starts **preparing** the moment it is paid (a counter sale), fired
//! (a dine-in round) or accepted (an online order). From there:
//!
//! | event | from | to |
//! |---|---|---|
//! | `ready` (the kitchen's last bump) | preparing | ready |
//! | `unready` (the kitchen recalled a plate) | ready | preparing |
//! | `hand_over` (one tap), `close_all` (the bill's "close all") | preparing, ready | handed over |
//! | `reopen` (undo) | handed over | ready if it had been, else preparing |
//! | `till_close` (the branch's last till closed) | preparing, ready | closed at till close |
//! | `cancel` (voided, fully refunded) | any but cancelled | cancelled |
//!
//! An event that does not apply in the state it finds is kept in the log and
//! changes nothing: a tap is never an error. **Ready exists only where
//! something sets it**: on a branch with no kitchen screen nothing sends
//! `ready`, so one tap takes a unit from preparing to handed over.
//!
//! ## Why a fold
//!
//! A till taps offline and replays hours later; two tills tap the same order;
//! the last till closes while a tap is still queued on another device. So the
//! state is never "the last write": it is [`fold`] over EVERY event the unit
//! has, in the order of when each happened (`at`), not of when it arrived.
//! The same set of events always folds to the same state, on the server and
//! on every till, which is how several tills converge on one queue. A tap
//! made at 14:05 and replayed after the 23:00 till close still reads handed
//! over at 14:05: the close finds nothing open.
//!
//! ## Dine-in
//!
//! Each fired round is its own unit, independent of payment: charging the bill
//! is not an event, so rounds not yet served stay in the queue after the
//! charge. "Close all" is one `close_all` event on the bill, which reads as a
//! hand over on each of its rounds that is still open at that moment.
//!
//! ## Online orders
//!
//! They keep their own steps; [`crate::map`] reads those in these words. They
//! take no flow event.

use serde::{Deserialize, Serialize};

/// Where a unit stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Paid (or fired, or accepted) and being made.
    Preparing,
    /// The kitchen finished it; nobody has handed it over yet.
    Ready,
    /// The customer has it (a round: served to the table; an online order:
    /// picked up or delivered).
    HandedOver,
    /// Still open when the branch's last till closed. NOT handed over.
    ClosedAtTillClose,
    /// The sale was voided or fully refunded.
    Cancelled,
}

impl Step {
    pub const ALL: [Step; 5] = [
        Step::Preparing,
        Step::Ready,
        Step::HandedOver,
        Step::ClosedAtTillClose,
        Step::Cancelled,
    ];

    /// The wire and database word.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Preparing => "preparing",
            Step::Ready => "ready",
            Step::HandedOver => "handed_over",
            Step::ClosedAtTillClose => "closed_at_till_close",
            Step::Cancelled => "cancelled",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|x| x.as_str() == s)
    }

    /// Still in the queue: somebody is waiting for it.
    #[must_use]
    pub fn is_open(self) -> bool {
        matches!(self, Step::Preparing | Step::Ready)
    }
}

/// What a unit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A sale rung at the counter (takeaway). Starts when it is paid.
    Counter,
    /// One fired round of a dine-in bill. Starts when it is fired; "handed
    /// over" means served to the table.
    Round,
    /// An online order (pickup or delivery). Starts when it is accepted; its
    /// own steps drive it.
    Online,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Counter, Kind::Round, Kind::Online];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Counter => "counter",
            Kind::Round => "round",
            Kind::Online => "online",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|x| x.as_str() == s)
    }
}

/// What happened to a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub enum FlowAction {
    /// The kitchen's last bump.
    Ready,
    /// The kitchen recalled a plate (an unbump).
    Unready,
    /// The tap: the customer has it.
    HandOver,
    /// The bill's "close all" after charging: a hand over of every round of
    /// the bill still open at that moment.
    CloseAll,
    /// Undo of a hand over.
    Reopen,
    /// The branch's last till closed.
    TillClose,
    /// The sale was voided or fully refunded.
    Cancel,
}

/// [`FlowAction`] by the name every caller uses. The enum itself carries the
/// longer name because the browser bundle's declarations take a type's name
/// from the Rust type, and madar-inventory's transfer `Action` is declared in
/// the same file: two types of one name do not typecheck.
pub type Action = FlowAction;

impl FlowAction {
    pub const ALL: [Action; 7] = [
        Action::Ready,
        Action::Unready,
        Action::HandOver,
        Action::CloseAll,
        Action::Reopen,
        Action::TillClose,
        Action::Cancel,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Ready => "ready",
            Action::Unready => "unready",
            Action::HandOver => "hand_over",
            Action::CloseAll => "close_all",
            Action::Reopen => "reopen",
            Action::TillClose => "till_close",
            Action::Cancel => "cancel",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|x| x.as_str() == s)
    }

    /// The actions a person may send from a till or a dashboard. The rest are
    /// the system's (the kitchen, a void, the till close) and are never taken
    /// from a client.
    #[must_use]
    pub fn is_a_tap(self) -> bool {
        matches!(self, Action::HandOver | Action::CloseAll | Action::Reopen)
    }

    /// Two events at the same millisecond fold in this order (then by id).
    fn rank(self) -> u8 {
        match self {
            Action::Cancel => 0,
            Action::Ready => 1,
            Action::Unready => 2,
            Action::HandOver | Action::CloseAll => 3,
            Action::Reopen => 4,
            Action::TillClose => 5,
        }
    }
}

/// Where an event came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A tap on a till (the strip, the Orders list, "close all").
    Till,
    /// The kitchen's bump or recall.
    Kitchen,
    /// A tap on a dashboard.
    Dashboard,
    /// The server itself: a void, a refund, the till close.
    System,
}

impl Source {
    pub const ALL: [Source; 4] = [
        Source::Till,
        Source::Kitchen,
        Source::Dashboard,
        Source::System,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Till => "till",
            Source::Kitchen => "kitchen",
            Source::Dashboard => "dashboard",
            Source::System => "system",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|x| x.as_str() == s)
    }
}

/// One event of a unit. `close_all` and `till_close` are recorded once (on the
/// bill, on the branch) and handed to the fold of every unit they cover.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Event {
    /// The event's id (a UUID as text): the client mints it, so a replayed tap
    /// is the same event. It also breaks ties between two events at the same
    /// millisecond.
    pub id: String,
    #[cfg_attr(feature = "tsify", tsify(type = "FlowAction"))]
    pub action: Action,
    /// When it HAPPENED, epoch milliseconds (the till's clock for a tap made
    /// offline), not when it arrived.
    pub at: i64,
    /// Who did it (a user id), when a person did.
    pub by: Option<String>,
    pub source: Source,
}

/// A unit's state: what [`fold`] gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct State {
    pub step: Step,
    /// When the wait began: paid, fired or accepted. Epoch milliseconds.
    pub started_at: i64,
    /// When the kitchen finished it, while that still stands (a recall clears
    /// it). Kept after the hand over, for the speed report.
    pub ready_at: Option<i64>,
    /// When it left the queue: handed over, closed at till close or
    /// cancelled. `None` while it is open.
    pub done_at: Option<i64>,
    /// Who handed it over (or cancelled it), when a person did.
    pub done_by: Option<String>,
}

impl State {
    /// A unit the moment its wait begins.
    #[must_use]
    pub fn started(started_at: i64) -> State {
        State {
            step: Step::Preparing,
            started_at,
            ready_at: None,
            done_at: None,
            done_by: None,
        }
    }
}

/// `state` after `event`, or `None` when the event does not apply in that
/// state (it stays in the log and changes nothing).
///
/// A recorded time is never before the unit started: a tap from a till whose
/// clock runs behind the one that rang the sale lands at the start.
#[must_use]
pub fn apply(state: &State, event: &Event) -> Option<State> {
    let at = event.at.max(state.started_at);
    let mut next = state.clone();
    match (event.action, state.step) {
        (Action::Ready, Step::Preparing) => {
            next.step = Step::Ready;
            next.ready_at = Some(at);
        }
        (Action::Unready, Step::Ready) => {
            next.step = Step::Preparing;
            next.ready_at = None;
        }
        (Action::HandOver | Action::CloseAll, Step::Preparing | Step::Ready) => {
            next.step = Step::HandedOver;
            next.done_at = Some(at);
            next.done_by.clone_from(&event.by);
        }
        (Action::Reopen, Step::HandedOver) => {
            next.step = if state.ready_at.is_some() {
                Step::Ready
            } else {
                Step::Preparing
            };
            next.done_at = None;
            next.done_by = None;
        }
        // A close from before this unit began is another day's.
        (Action::TillClose, Step::Preparing | Step::Ready) if event.at >= state.started_at => {
            next.step = Step::ClosedAtTillClose;
            next.done_at = Some(at);
            next.done_by = None;
        }
        (Action::Cancel, step) if step != Step::Cancelled => {
            next.step = Step::Cancelled;
            next.done_at = Some(at);
            next.done_by.clone_from(&event.by);
        }
        _ => return None,
    }
    Some(next)
}

/// One line of a unit's history: an event, and whether it changed anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Entry {
    pub event: Event,
    /// False for an event that found nothing to do (a second tap, a kitchen
    /// bump after the hand over).
    pub applied: bool,
    /// The step the unit was at after this event.
    pub step: Step,
}

/// A unit's state and its history, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Folded {
    pub state: State,
    pub history: Vec<Entry>,
}

/// The state of a unit that started at `started_at`, from EVERY event it has:
/// its own, its bill's `close_all`s and its branch's `till_close`s.
///
/// The events are taken in the order they HAPPENED (`at`, then the action's
/// rank, then the id), whatever order they are given in, so any arrival order
/// folds to the same state.
#[must_use]
pub fn fold(started_at: i64, events: &[Event]) -> Folded {
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by(|a, b| {
        (a.at, a.action.rank(), a.id.as_str()).cmp(&(b.at, b.action.rank(), b.id.as_str()))
    });
    // The same event twice (a replay) is one event.
    sorted.dedup_by(|a, b| a.id == b.id);
    let mut state = State::started(started_at);
    let mut history = Vec::with_capacity(sorted.len());
    for event in sorted {
        let applied = match apply(&state, event) {
            Some(next) => {
                state = next;
                true
            }
            None => false,
        };
        history.push(Entry {
            event: event.clone(),
            applied,
            step: state.step,
        });
    }
    Folded { state, history }
}

/// The event that handed the unit over, while it stands handed over: the last
/// `hand_over` or `close_all` that applied. `None` while the unit is open,
/// after an undo, at the till close or cancelled.
///
/// A branch that asks "Who's serving?" at the handover stores who was named
/// with this event, so the sale is credited by the handover that stands, not
/// by one an undo took back.
#[must_use]
pub fn hand_over_event(folded: &Folded) -> Option<&Event> {
    if folded.state.step != Step::HandedOver {
        return None;
    }
    folded
        .history
        .iter()
        .rev()
        .find(|e| e.applied && matches!(e.event.action, Action::HandOver | Action::CloseAll))
        .map(|e| &e.event)
}

/// What one tap on a unit does, or `None` when a tap does nothing here.
///
/// An open counter sale or round is handed over, ready or not: the tap never
/// waits for the kitchen. An online order has its own actions (accept, ready,
/// charge at the door), so a tap on it opens that order instead.
#[must_use]
pub fn tap(kind: Kind, step: Step) -> Option<Action> {
    match kind {
        Kind::Counter | Kind::Round if step.is_open() => Some(Action::HandOver),
        _ => None,
    }
}

/// How long the "Undo" toast stays after a tap, in seconds.
pub const UNDO_TOAST_SECONDS: i64 = 6;

/// How long after a hand over the Orders list still offers to reopen it, in
/// minutes. A screen rule: a reopen that arrives later (a replay) is still
/// folded like any other event.
pub const REOPEN_WINDOW_MINUTES: i64 = 30;

/// Whether the Orders list offers "reopen" on this unit now.
#[must_use]
pub fn may_reopen(kind: Kind, state: &State, now: i64) -> bool {
    kind != Kind::Online
        && state.step == Step::HandedOver
        && state
            .done_at
            .is_some_and(|done| now.saturating_sub(done) <= REOPEN_WINDOW_MINUTES * 60_000)
}

/// A round whose every line was voided is gone: it is cancelled. (The kitchen
/// ticket cannot say this: on a branch with kitchen screens it carries only
/// the lines that route to a station.)
#[must_use]
pub fn round_is_gone(live_lines: usize) -> bool {
    live_lines == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, action: Action, at: i64) -> Event {
        Event {
            id: id.into(),
            action,
            at,
            by: Some("u1".into()),
            source: Source::Till,
        }
    }

    #[test]
    fn one_tap_hands_over_where_nothing_sets_ready() {
        let f = fold(1_000, &[ev("a", Action::HandOver, 61_000)]);
        assert_eq!(f.state.step, Step::HandedOver);
        assert_eq!(f.state.ready_at, None);
        assert_eq!(f.state.done_at, Some(61_000));
        assert_eq!(f.state.done_by.as_deref(), Some("u1"));
    }

    #[test]
    fn every_arrival_order_folds_to_the_same_state() {
        let events = [
            ev("a", Action::Ready, 5_000),
            ev("b", Action::HandOver, 9_000),
            ev("c", Action::Reopen, 10_000),
            ev("d", Action::TillClose, 20_000),
            ev("e", Action::HandOver, 12_000),
        ];
        let want = fold(0, &events);
        assert_eq!(want.state.step, Step::HandedOver);
        assert_eq!(want.state.done_at, Some(12_000));
        // All 120 orders of five events.
        let mut idx = [0usize, 1, 2, 3, 4];
        let mut seen = 0;
        permute(&mut idx, 0, &mut |p| {
            let shuffled: Vec<Event> = p.iter().map(|i| events[*i].clone()).collect();
            assert_eq!(fold(0, &shuffled), want);
            seen += 1;
        });
        assert_eq!(seen, 120);
    }

    fn permute(a: &mut [usize; 5], k: usize, f: &mut impl FnMut(&[usize; 5])) {
        if k == a.len() {
            f(a);
            return;
        }
        for i in k..a.len() {
            a.swap(k, i);
            permute(a, k + 1, f);
            a.swap(k, i);
        }
    }

    #[test]
    fn a_replayed_event_is_one_event() {
        let tap = ev("a", Action::HandOver, 5_000);
        let f = fold(0, &[tap.clone(), tap]);
        assert_eq!(f.history.len(), 1);
    }

    #[test]
    fn a_tap_made_before_the_till_close_wins_however_late_it_arrives() {
        let f = fold(
            0,
            &[
                ev("close", Action::TillClose, 90_000),
                ev("tap", Action::HandOver, 30_000),
            ],
        );
        assert_eq!(f.state.step, Step::HandedOver);
        assert_eq!(f.state.done_at, Some(30_000));
        assert!(!f.history[1].applied, "the close found nothing open");
    }

    #[test]
    fn yesterdays_till_close_does_not_close_todays_order() {
        let f = fold(100_000, &[ev("close", Action::TillClose, 90_000)]);
        assert_eq!(f.state.step, Step::Preparing);
    }

    #[test]
    fn cancel_is_final() {
        let f = fold(
            0,
            &[
                ev("a", Action::HandOver, 5_000),
                ev("b", Action::Cancel, 6_000),
                ev("c", Action::Reopen, 7_000),
                ev("d", Action::HandOver, 8_000),
            ],
        );
        assert_eq!(f.state.step, Step::Cancelled);
        assert_eq!(f.state.done_at, Some(6_000));
    }

    #[test]
    fn undo_returns_to_ready_only_if_the_kitchen_had_finished() {
        let with_kitchen = fold(
            0,
            &[
                ev("a", Action::Ready, 1_000),
                ev("b", Action::HandOver, 2_000),
                ev("c", Action::Reopen, 3_000),
            ],
        );
        assert_eq!(with_kitchen.state.step, Step::Ready);
        assert_eq!(with_kitchen.state.ready_at, Some(1_000));
        let without = fold(
            0,
            &[
                ev("b", Action::HandOver, 2_000),
                ev("c", Action::Reopen, 3_000),
            ],
        );
        assert_eq!(without.state.step, Step::Preparing);
        assert_eq!(without.state.done_at, None);
    }

    #[test]
    fn a_clock_running_behind_never_records_a_time_before_the_start() {
        let f = fold(10_000, &[ev("a", Action::HandOver, 4_000)]);
        assert_eq!(f.state.done_at, Some(10_000));
    }

    #[test]
    fn the_words_round_trip() {
        for s in Step::ALL {
            assert_eq!(Step::parse(s.as_str()), Some(s));
            assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
        }
        for a in Action::ALL {
            assert_eq!(Action::parse(a.as_str()), Some(a));
            assert_eq!(serde_json::to_value(a).unwrap(), a.as_str());
        }
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.as_str()), Some(k));
            assert_eq!(serde_json::to_value(k).unwrap(), k.as_str());
        }
        for s in Source::ALL {
            assert_eq!(Source::parse(s.as_str()), Some(s));
            assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
        }
    }

    #[test]
    fn a_tap_never_waits_for_the_kitchen_and_never_drives_an_online_order() {
        assert_eq!(tap(Kind::Counter, Step::Preparing), Some(Action::HandOver));
        assert_eq!(tap(Kind::Round, Step::Ready), Some(Action::HandOver));
        assert_eq!(tap(Kind::Counter, Step::HandedOver), None);
        assert_eq!(tap(Kind::Online, Step::Ready), None);
    }

    #[test]
    fn reopen_is_offered_for_half_an_hour() {
        let mut s = State::started(0);
        s.step = Step::HandedOver;
        s.done_at = Some(1_000);
        assert!(may_reopen(Kind::Counter, &s, 1_000 + 30 * 60_000));
        assert!(!may_reopen(Kind::Counter, &s, 1_001 + 30 * 60_000));
        assert!(!may_reopen(Kind::Online, &s, 2_000));
    }

    #[test]
    fn the_handover_that_stands_is_the_last_one_that_applied() {
        let id = |f: &Folded| hand_over_event(f).map(|e| e.id.clone());
        // Open: none.
        assert_eq!(id(&fold(1_000, &[ev("r", Action::Ready, 2_000)])), None);
        // One tap.
        assert_eq!(
            id(&fold(1_000, &[ev("a", Action::HandOver, 2_000)])),
            Some("a".into())
        );
        // A second tap changes nothing: the first stands.
        let f = fold(
            1_000,
            &[
                ev("b", Action::HandOver, 3_000),
                ev("a", Action::HandOver, 2_000),
            ],
        );
        assert_eq!(id(&f), Some("a".into()));
        // Undone, then handed over again: the second stands.
        let f = fold(
            1_000,
            &[
                ev("a", Action::HandOver, 2_000),
                ev("u", Action::Reopen, 3_000),
                ev("b", Action::HandOver, 4_000),
            ],
        );
        assert_eq!(id(&f), Some("b".into()));
        // Undone and left open: none.
        let f = fold(
            1_000,
            &[
                ev("a", Action::HandOver, 2_000),
                ev("u", Action::Reopen, 3_000),
            ],
        );
        assert_eq!(id(&f), None);
        // The bill's close all counts.
        assert_eq!(
            id(&fold(1_000, &[ev("c", Action::CloseAll, 2_000)])),
            Some("c".into())
        );
        // Closed at the till close, or cancelled: none.
        assert_eq!(id(&fold(1_000, &[ev("t", Action::TillClose, 2_000)])), None);
        let f = fold(
            1_000,
            &[
                ev("a", Action::HandOver, 2_000),
                ev("x", Action::Cancel, 3_000),
            ],
        );
        assert_eq!(id(&f), None);
    }
}
