//! Tap to identify: what a tap at a stand does, in ONE copy.
//!
//! A member taps an NFC stand at the counter; the till shows their card and the
//! teller accepts or ignores it (NFC_TAP_SPEC_2026-12-01). The tag is a plain
//! one with a fixed address, so nothing proves the phone is at the counter:
//! these rules are what keep a repeated or replayed tap from spamming a till.
//!
//! - A tap WAITS for [`TAP_PENDING_SECONDS`]. Unanswered after that, it has
//!   expired: the till drops it and the server refuses a late answer.
//! - While a member's tap waits at a stand, their next tap there does nothing.
//! - After that the same member waits [`TAP_COOLDOWN_SECONDS`] from their last
//!   tap before the same stand tells the till again.
//! - A stand holds at most [`TAP_MAX_PENDING_PER_STAND`] waiting taps.
//!
//! The backend decides with [`admit`] when a tap arrives and with
//! [`is_waiting`] when the teller answers; the POS core drops an expired tap
//! with [`is_waiting`] when one reaches it late (a replayed event). Times are
//! epoch milliseconds. Nothing here does I/O. Pinned by
//! `vectors/loyalty_tap_vectors.json`.

use serde::{Deserialize, Serialize};

/// How long a tap waits for the teller's answer.
pub const TAP_PENDING_SECONDS: i64 = 90;

/// How long the same member waits, from their last tap at a stand, before that
/// stand tells the till again.
pub const TAP_COOLDOWN_SECONDS: i64 = 30;

/// The most taps one stand holds waiting at once.
pub const TAP_MAX_PENDING_PER_STAND: usize = 5;

/// How many days a tap is kept in the log before it is deleted.
pub const TAP_LOG_DAYS: i64 = 30;

/// The same member's latest tap at the same stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastTap {
    /// When it was made, epoch milliseconds.
    pub created_at: i64,
    /// The teller accepted or ignored it.
    pub resolved: bool,
}

/// What a tap does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapVerdict {
    /// The till is told.
    Sent,
    /// The member's earlier tap is still waiting on the till: nothing new.
    Waiting,
    /// Too soon after the member's last tap at this stand.
    Cooldown,
    /// The stand already holds its limit of waiting taps.
    Busy,
}

impl TapVerdict {
    /// The word the confirmation page is sent (`?r=`).
    pub fn as_str(self) -> &'static str {
        match self {
            TapVerdict::Sent => "sent",
            TapVerdict::Waiting => "waiting",
            TapVerdict::Cooldown => "cooldown",
            TapVerdict::Busy => "busy",
        }
    }
}

/// When a tap made at `created_at` stops waiting. Epoch milliseconds.
pub fn expires_at(created_at: i64) -> i64 {
    created_at.saturating_add(TAP_PENDING_SECONDS * 1000)
}

/// Is a tap made at `created_at` still waiting for an answer at `now`?
/// `resolved` is whether the teller already answered it.
pub fn is_waiting(created_at: i64, resolved: bool, now: i64) -> bool {
    !resolved && now < expires_at(created_at)
}

/// What a tap at `now` does, given the same member's latest tap at this stand
/// (`None`: they have never tapped here) and how many taps the stand has
/// waiting. The member's own state is named before the stand's.
pub fn admit(now: i64, last: Option<LastTap>, pending_at_stand: usize) -> TapVerdict {
    if let Some(last) = last {
        if is_waiting(last.created_at, last.resolved, now) {
            return TapVerdict::Waiting;
        }
        if now.saturating_sub(last.created_at) < TAP_COOLDOWN_SECONDS * 1000 {
            return TapVerdict::Cooldown;
        }
    }
    if pending_at_stand >= TAP_MAX_PENDING_PER_STAND {
        return TapVerdict::Busy;
    }
    TapVerdict::Sent
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `loyalty_tap_vectors.json`: hand-written times and answers.
    #[test]
    fn tap_vectors() {
        const START: i64 = 1_790_000_000_000;
        let ms = |v: &serde_json::Value| START + v.as_i64().unwrap() * 1000;
        let doc: serde_json::Value = serde_json::from_str(crate::vectors::TAP).unwrap();
        let cases = doc["cases"].as_array().unwrap();
        assert!(cases.len() >= 12);
        for c in cases {
            let last = (!c["last"].is_null()).then(|| LastTap {
                created_at: ms(&c["last"]["created_at"]),
                resolved: c["last"]["resolved"].as_bool().unwrap(),
            });
            let pending = usize::try_from(c["pending_at_stand"].as_u64().unwrap()).unwrap();
            let got = admit(ms(&c["now"]), last, pending);
            assert_eq!(
                got.as_str(),
                c["verdict"].as_str().unwrap(),
                "{}",
                c["name"]
            );
        }
    }

    #[test]
    fn a_tap_waits_ninety_seconds_and_not_after_an_answer() {
        assert!(is_waiting(0, false, 0));
        assert!(is_waiting(0, false, 89_999));
        assert!(
            !is_waiting(0, false, 90_000),
            "expired exactly at ninety seconds"
        );
        assert!(!is_waiting(0, true, 1), "answered");
        assert_eq!(expires_at(1_000), 91_000);
    }
}
