//! When a sale's points may still be added: the 24-hour window, in ONE copy.
//!
//! "Add points" is a press on the receipt or on a past order. The backend
//! (MadarRust `loyalty::award`) decides whether a press earns; the POS core
//! (madar-core `loyalty`) decides whether to offer the button and whether a
//! press made offline is worth queueing. Before this module each kept its own
//! copy of the hours and the comparison.
//!
//! A press is judged by WHEN IT WAS MADE (`requested_at`), not when it reached
//! the server: a till that was offline for two days still credits a press its
//! teller made in time. The server bounds that claim, so a queued press can
//! never reach outside the window:
//!
//! - not more than [`FUTURE_SKEW_MINUTES`] ahead of the server's clock;
//! - not before the sale;
//! - not more than [`AWARD_WINDOW_HOURS`] after the sale.
//!
//! Times are epoch milliseconds, so the crate needs no clock library. Nothing
//! here does I/O. Pinned by `vectors/loyalty_award_vectors.json`.

use serde::{Deserialize, Serialize};

/// How long after a sale its points may still be added.
pub const AWARD_WINDOW_HOURS: i64 = 24;

/// How far ahead of the server's clock a press may be dated: device clocks
/// drift, and the till corrects its own in whole seconds.
pub const FUTURE_SKEW_MINUTES: i64 = 5;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;

/// Why a press earns nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRefusal {
    /// Dated further ahead of the server's clock than the skew allowance.
    Future,
    /// Dated before the sale it is for.
    BeforeSale,
    /// More than [`AWARD_WINDOW_HOURS`] after the sale.
    Closed,
}

impl WindowRefusal {
    /// The server's 409 code, which the till words in the teller's language.
    pub fn code(self) -> &'static str {
        match self {
            WindowRefusal::Future => "LOYALTY_WINDOW_FUTURE",
            WindowRefusal::BeforeSale => "LOYALTY_WINDOW_BEFORE_SALE",
            WindowRefusal::Closed => "LOYALTY_WINDOW_CLOSED",
        }
    }
}

/// May a press made at `requested_at` earn for a sale made at
/// `order_created_at`, judged at `now`? All three are epoch milliseconds.
/// The server's rule; the future check comes first, because then the clock is
/// what is wrong.
pub fn window_check(
    order_created_at: i64,
    requested_at: i64,
    now: i64,
) -> Result<(), WindowRefusal> {
    if requested_at > now.saturating_add(FUTURE_SKEW_MINUTES * MINUTE_MS) {
        return Err(WindowRefusal::Future);
    }
    if requested_at < order_created_at {
        return Err(WindowRefusal::BeforeSale);
    }
    if requested_at.saturating_sub(order_created_at) > AWARD_WINDOW_HOURS * HOUR_MS {
        return Err(WindowRefusal::Closed);
    }
    Ok(())
}

/// Whether the till still offers "add points" on a sale made at
/// `order_created_at` when its (corrected) clock reads `now`: from the moment
/// of the sale to the window's last instant, both included. Epoch
/// milliseconds.
pub fn window_open(order_created_at: i64, now: i64) -> bool {
    let age = now.saturating_sub(order_created_at);
    (0..=AWARD_WINDOW_HOURS * HOUR_MS).contains(&age)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `loyalty_award_vectors.json`: hand-written times and answers.
    #[test]
    fn award_vectors() {
        // An arbitrary start, so no case sits at the epoch.
        const START: i64 = 1_790_000_000_000;
        let at = |c: &serde_json::Value, k: &str| START + c[k].as_i64().unwrap() * MINUTE_MS;
        let doc: serde_json::Value = serde_json::from_str(crate::vectors::AWARD).unwrap();
        let cases = doc["cases"].as_array().unwrap();
        assert!(cases.len() >= 10);
        for c in cases {
            let name = c["name"].as_str().unwrap();
            let (created, requested, now) = (
                at(c, "order_created_at"),
                at(c, "requested_at"),
                at(c, "now"),
            );
            let got = match window_check(created, requested, now) {
                Ok(()) => "ok",
                Err(r) => r.code(),
            };
            assert_eq!(got, c["result"].as_str().unwrap(), "{name}: result");
            assert_eq!(
                window_open(created, now),
                c["button"].as_bool().unwrap(),
                "{name}: button"
            );
        }
    }

    /// One millisecond either side of each edge.
    #[test]
    fn the_edges_are_exact() {
        let day = AWARD_WINDOW_HOURS * HOUR_MS;
        assert_eq!(window_check(0, day, day), Ok(()));
        assert_eq!(
            window_check(0, day + 1, day + 1),
            Err(WindowRefusal::Closed)
        );
        assert_eq!(window_check(10, 9, 10), Err(WindowRefusal::BeforeSale));
        let skew = FUTURE_SKEW_MINUTES * MINUTE_MS;
        assert_eq!(window_check(0, skew, 0), Ok(()));
        assert_eq!(window_check(0, skew + 1, 0), Err(WindowRefusal::Future));
        assert!(window_open(0, day));
        assert!(!window_open(0, day + 1));
        assert!(!window_open(1, 0));
    }
}
