//! The late rule: a unit that has waited longer than the branch's threshold
//! turns to the warning colour.
//!
//! The wait is measured from the unit's start (paid for a counter sale, fired
//! for a round, accepted for an online order) to now, or to the moment it left
//! the queue. Exactly the threshold is not late; one millisecond more is.

use crate::flow::{State, Step};

/// The threshold a branch has until it sets one.
pub const DEFAULT_LATE_AFTER_MINUTES: i32 = 10;
/// The shortest threshold a branch may set.
pub const MIN_LATE_AFTER_MINUTES: i32 = 1;
/// The longest threshold a branch may set (four hours).
pub const MAX_LATE_AFTER_MINUTES: i32 = 240;

/// Whether a branch may save `minutes` as its threshold.
#[must_use]
pub fn is_valid_setting(minutes: i32) -> bool {
    (MIN_LATE_AFTER_MINUTES..=MAX_LATE_AFTER_MINUTES).contains(&minutes)
}

/// The threshold in force: the branch's own, or the default when it has none
/// (or holds a value outside the allowed range).
#[must_use]
pub fn late_after_minutes(setting: Option<i32>) -> i32 {
    match setting {
        Some(m) if is_valid_setting(m) => m,
        _ => DEFAULT_LATE_AFTER_MINUTES,
    }
}

/// How long a unit has waited, in milliseconds: to `end` when it has left the
/// queue, else to `now`. Never negative.
#[must_use]
pub fn waited_ms(started_at: i64, end: Option<i64>, now: i64) -> i64 {
    end.unwrap_or(now).saturating_sub(started_at).max(0)
}

/// Whether a wait of `waited_ms` is over the threshold.
#[must_use]
pub fn is_over(waited_ms: i64, setting: Option<i32>) -> bool {
    waited_ms > i64::from(late_after_minutes(setting)) * 60_000
}

/// Whether this unit is late: still open and waiting too long, or it left the
/// queue (handed over, or closed at till close) after too long. A cancelled
/// unit is never late.
#[must_use]
pub fn is_late(state: &State, now: i64, setting: Option<i32>) -> bool {
    if state.step == Step::Cancelled {
        return false;
    }
    is_over(waited_ms(state.started_at, state.done_at, now), setting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_the_threshold_is_not_late() {
        let s = State::started(0);
        assert!(!is_late(&s, 10 * 60_000, None));
        assert!(is_late(&s, 10 * 60_000 + 1, None));
        assert!(!is_late(&s, 10 * 60_000 + 1, Some(15)));
    }

    #[test]
    fn a_setting_out_of_range_reads_as_the_default() {
        assert_eq!(late_after_minutes(Some(0)), 10);
        assert_eq!(late_after_minutes(Some(241)), 10);
        assert_eq!(late_after_minutes(Some(240)), 240);
        assert_eq!(late_after_minutes(Some(1)), 1);
        assert_eq!(late_after_minutes(None), 10);
    }

    #[test]
    fn a_finished_unit_is_judged_on_the_time_it_took() {
        let mut s = State::started(0);
        s.step = Step::HandedOver;
        s.done_at = Some(5 * 60_000);
        assert!(!is_late(&s, 99 * 60_000, None));
        s.done_at = Some(11 * 60_000);
        assert!(is_late(&s, 99 * 60_000, None));
        s.step = Step::Cancelled;
        assert!(!is_late(&s, 99 * 60_000, None));
    }
}
