//! Methods on the `time` types for what chrono's methods did, so a call site
//! reads `at.rfc3339()` where it read `at.to_rfc3339()`, with the same output
//! (every one is [`crate::wire`], pinned to chrono by the vectors).
//!
//! `use madar_time::ext::*;` brings them in.
//!
//! Never use the `time` types' own `Display` / `to_string()` for anything a
//! person, a database or another program reads: `time` writes a time of day
//! as `9:07:55.0` where chrono wrote `09:07:55`. These methods are the way.
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};

use crate::wire::{self, SecondsFormat};

/// An instant, the way chrono's `DateTime<Utc>` wrote and read itself.
pub trait InstantExt: Copy {
    /// `2026-12-11T09:07:55.120+00:00` (chrono's `to_rfc3339()`).
    fn rfc3339(self) -> String;
    /// `2026-12-11T09:07:55.120Z` (chrono's serde form).
    fn rfc3339_z(self) -> String;
    /// chrono's `to_rfc3339_opts(f, use_z)`.
    fn rfc3339_opts(self, f: SecondsFormat, use_z: bool) -> String;
    /// `2026-12-11 09:07:55.120 UTC` (chrono's `Display`).
    fn display_utc(self) -> String;
    /// Whole ms since the epoch (chrono's `timestamp_millis()`).
    fn unix_millis(self) -> i64;
    /// The UTC calendar date (chrono's `date_naive()` on a `DateTime<Utc>`).
    fn utc_date(self) -> Date;
    /// The UTC wall clock (chrono's `naive_utc()`).
    fn utc_naive(self) -> PrimitiveDateTime;
    /// The UTC wall clock formatted (chrono's `format(pattern)`): see
    /// [`wire::strftime`] for the specifiers.
    fn strftime(self, pattern: &str) -> String;
}

impl InstantExt for OffsetDateTime {
    fn rfc3339(self) -> String {
        wire::rfc3339(self)
    }
    fn rfc3339_z(self) -> String {
        wire::rfc3339_z(self)
    }
    fn rfc3339_opts(self, f: SecondsFormat, use_z: bool) -> String {
        wire::rfc3339_opts(self, f, use_z)
    }
    fn display_utc(self) -> String {
        wire::display_utc(self)
    }
    fn unix_millis(self) -> i64 {
        wire::unix_millis(self)
    }
    fn utc_date(self) -> Date {
        self.to_offset(time::UtcOffset::UTC).date()
    }
    fn utc_naive(self) -> PrimitiveDateTime {
        let u = self.to_offset(time::UtcOffset::UTC);
        PrimitiveDateTime::new(u.date(), u.time())
    }
    fn strftime(self, pattern: &str) -> String {
        wire::strftime_utc(self, pattern)
    }
}

/// A calendar date, the way chrono's `NaiveDate` wrote itself.
pub trait DateExt: Copy {
    /// `2026-12-11` (chrono's `Display` / `to_string()` / serde).
    fn ymd(self) -> String;
    /// chrono's `format(pattern)` (date specifiers; a time reads midnight).
    fn strftime(self, pattern: &str) -> String;
    /// The date at a time of day (chrono's `and_time`).
    fn at(self, t: Time) -> PrimitiveDateTime;
    /// The date at midnight as a UTC instant (chrono's
    /// `and_hms_opt(0, 0, 0).and_utc()`).
    fn midnight_utc(self) -> OffsetDateTime;
}

impl DateExt for Date {
    fn ymd(self) -> String {
        wire::date(self)
    }
    fn strftime(self, pattern: &str) -> String {
        wire::strftime(PrimitiveDateTime::new(self, Time::MIDNIGHT), pattern)
    }
    fn at(self, t: Time) -> PrimitiveDateTime {
        PrimitiveDateTime::new(self, t)
    }
    fn midnight_utc(self) -> OffsetDateTime {
        PrimitiveDateTime::new(self, Time::MIDNIGHT).assume_utc()
    }
}

/// A time of day, the way chrono's `NaiveTime` wrote itself.
pub trait TimeExt: Copy {
    /// `09:07:55`, `12:00:00.120` (chrono's `Display` / serde).
    fn hms(self) -> String;
    /// `09:07` (chrono's `format("%H:%M")`).
    fn hm(self) -> String;
    /// Seconds since midnight (chrono's `num_seconds_from_midnight()`).
    fn seconds_from_midnight(self) -> u32;
}

impl TimeExt for Time {
    fn hms(self) -> String {
        wire::time_of_day(self)
    }
    fn hm(self) -> String {
        format!("{:02}:{:02}", self.hour(), self.minute())
    }
    fn seconds_from_midnight(self) -> u32 {
        u32::from(self.hour()) * 3600 + u32::from(self.minute()) * 60 + u32::from(self.second())
    }
}

/// A wall date-time, the way chrono's `NaiveDateTime` wrote itself.
pub trait NaiveExt: Copy {
    /// `2026-12-11T09:07:55` (chrono's serde form).
    fn iso(self) -> String;
    /// `2026-12-11 09:07:55` (chrono's `Display`).
    fn display(self) -> String;
    /// chrono's `format(pattern)`.
    fn strftime(self, pattern: &str) -> String;
    /// This wall clock read as UTC (chrono's `and_utc()`).
    fn as_utc(self) -> OffsetDateTime;
}

impl NaiveExt for PrimitiveDateTime {
    fn iso(self) -> String {
        wire::naive(self)
    }
    fn display(self) -> String {
        wire::naive_display(self)
    }
    fn strftime(self, pattern: &str) -> String {
        wire::strftime(self, pattern)
    }
    fn as_utc(self) -> OffsetDateTime {
        self.assume_utc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_methods_are_the_wire() {
        let at = wire::parse_instant("2026-12-11T09:07:55.12Z").unwrap();
        assert_eq!(at.rfc3339(), "2026-12-11T09:07:55.120+00:00");
        assert_eq!(at.rfc3339_z(), "2026-12-11T09:07:55.120Z");
        assert_eq!(at.display_utc(), "2026-12-11 09:07:55.120 UTC");
        assert_eq!(at.utc_date().ymd(), "2026-12-11");
        assert_eq!(at.strftime("%d %b %Y"), "11 Dec 2026");
        let t = wire::parse_time("9:07").unwrap();
        assert_eq!(
            (t.hms(), t.hm(), t.seconds_from_midnight()),
            ("09:07:00".into(), "09:07".into(), 32_820)
        );
        let n = at.utc_naive();
        assert_eq!(
            (n.iso(), n.display()),
            (
                "2026-12-11T09:07:55.120".into(),
                "2026-12-11 09:07:55.120".into()
            )
        );
        assert_eq!(n.as_utc(), at);
        assert_eq!(
            at.utc_date().midnight_utc().rfc3339_z(),
            "2026-12-11T00:00:00Z"
        );
    }
}
