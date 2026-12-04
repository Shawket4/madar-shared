//! # madar-flow
//!
//! The order flow: every paid order is tracked until the customer has it.
//!
//! ```text
//! paid -> preparing -> ready -> handed over
//!                  \-> closed at till close   (nobody tapped; the last till closed)
//!         any step -> cancelled               (voided or fully refunded)
//! ```
//!
//! One **unit** is one thing a customer waits for: a counter sale, one fired
//! round of a dine-in bill, or an online order. A unit is never a status on
//! the sale: `orders.status` keeps meaning what it always did (revenue), and
//! the flow lives beside it.
//!
//! What is here, in ONE copy the server (MadarRust), the POS core (madar-core)
//! and both dashboards (madar-web, the Flutter bridges) all run:
//!
//! - [`flow`]: the steps, the events, and the fold that turns a unit's events
//!   into its state. The fold is order-independent: the same set of events
//!   gives the same state whatever order they arrived in, which is what lets a
//!   till tap offline and replay late.
//! - [`map`]: what a kitchen ticket and an online order's own steps mean in
//!   the flow's words.
//! - [`late`]: when a waiting unit turns to the warning colour.
//! - [`speed`]: the speed report's figures: what counts, what is left out.
//! - [`ids`]: the ids a till can derive with no network (a unit's id, the
//!   receipt's tracking token and address).
//!
//! Instants are epoch milliseconds. Nothing here does I/O or reads a clock.
//! Pinned by `vectors/*.json` ([`vectors`]).

pub mod flow;
pub mod ids;
pub mod late;
pub mod map;
pub mod speed;
pub mod vectors;

pub use flow::{Action, Event, Kind, Source, State, Step};
