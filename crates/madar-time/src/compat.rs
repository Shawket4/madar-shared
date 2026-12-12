//! The chrono calls [`crate::wire`] and [`crate::ext`] do not name, each with
//! chrono's own answer. Both consumers wrote these locally during the
//! chrono → time move (MadarRust `time_compat`, madar-core `time_compat`);
//! this is their one copy (sweep 2026-12-12, v0.24).
//!
//! Constructors and calendar helpers, as chrono answered them (`u32` fields,
//! `None` where chrono gave `None`):
//! - [`ymd`], [`hms`], [`utc_ymd_hms`]: chrono's `from_ymd_opt`,
//!   `from_hms_opt`, `Utc.with_ymd_and_hms(..).single()`.
//! - [`wall_instant_once`], [`zoned`]: a wall time that happens exactly once
//!   (chrono's `.single()`).
//! - [`ymds`], [`date_vec`], [`PathDate`]: dates as chrono's serde wrote and
//!   read them.
//! - [`unix_micros`]: chrono's `timestamp_micros()`.
//!
//! API text, as chrono's `DateTime<FixedOffset>` read and wrote it (the
//! generated clients' date fields are `String` now):
//! - [`OwnOffset::rfc3339_own`]: an instant AT ITS OWN OFFSET, chrono's
//!   `to_rfc3339()` of a `DateTime<FixedOffset>`. [`crate::wire::rfc3339`] is
//!   the `DateTime<Utc>` form (always `+00:00`); on API text it is what the
//!   old typed field wrote: the text read as chrono's serde read it, then
//!   written back with `to_rfc3339()` (`…Z` becomes `…+00:00`).
//! - [`api_instant`], [`api_ymd`]: API text read as chrono's serde read it.
//! - [`serde_text`], [`rebase_text`]: what chrono's serde wrote for a
//!   `DateTime<FixedOffset>` request field (and the same, moved).
//! - [`query_display`]: chrono's `Display` of a `DateTime<FixedOffset>`
//!   (`2026-12-11 12:07:55 +03:00`), what the old generated client put in a
//!   `date-time` query parameter.
//! - [`to_utc`]: chrono's `with_timezone(&Utc)`.
//!
//! Every one is pinned by vectors recorded from chrono 0.4.45 (the tests
//! below).

use crate::wire::{self, SecondsFormat};
use crate::{Date, Month, OffsetDateTime, PrimitiveDateTime, Repeated, Time, Tz, UtcOffset};

/// A calendar date, `None` when it does not exist (chrono's
/// `NaiveDate::from_ymd_opt`).
pub fn ymd(year: i32, month: u32, day: u32) -> Option<Date> {
    let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
    Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()
}

/// A time of day, `None` past 23:59:59 (chrono's `NaiveTime::from_hms_opt`).
pub fn hms(hour: u32, minute: u32, second: u32) -> Option<Time> {
    Time::from_hms(
        u8::try_from(hour).ok()?,
        u8::try_from(minute).ok()?,
        u8::try_from(second).ok()?,
    )
    .ok()
}

/// A UTC instant from its wall clock (chrono's
/// `Utc.with_ymd_and_hms(..).single()`).
pub fn utc_ymd_hms(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> Option<OffsetDateTime> {
    Some(PrimitiveDateTime::new(ymd(year, month, day)?, hms(hour, minute, second)?).assume_utc())
}

/// A wall time on `tz`'s clock as an instant, but only when that wall time
/// happens exactly once: `None` in a spring-forward gap and on an autumn
/// fall-back (chrono's `tz.from_local_datetime(&wall).single()`).
pub fn wall_instant_once(tz: Tz, wall: PrimitiveDateTime) -> Option<OffsetDateTime> {
    let first = crate::try_wall_instant(tz, wall, Repeated::Earliest)?;
    let later = crate::try_wall_instant(tz, wall, Repeated::Later)?;
    // Twice: the two readings differ. In a gap: the instant madar-time picks
    // reads back as a different wall time.
    (first == later && crate::local_datetime(tz, first) == wall).then_some(first)
}

/// A wall time in `tz` that happens exactly once, as an instant (chrono's
/// `tz.with_ymd_and_hms(..).single()`).
pub fn zoned(
    tz: Tz,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> Option<OffsetDateTime> {
    wall_instant_once(
        tz,
        PrimitiveDateTime::new(ymd(year, month, day)?, hms(hour, minute, second)?),
    )
}

/// Dates as chrono's serde wrote a `Vec<NaiveDate>`: `["2026-12-11", …]`.
pub fn ymds(dates: &[Date]) -> Vec<String> {
    dates.iter().map(|d| wire::date(*d)).collect()
}

/// `Vec<Date>` as chrono's serde wrote and read a `Vec<NaiveDate>`, for
/// `#[serde(with = "madar_time::compat::date_vec")]`.
pub mod date_vec {
    use crate::Date;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// `["2026-12-11", …]`.
    pub fn serialize<S: Serializer>(v: &[Date], s: S) -> Result<S::Ok, S::Error> {
        super::ymds(v).serialize(s)
    }

    /// Each element read as chrono's `NaiveDate` serde read it.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Date>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|x| {
                crate::wire::parse_date(x).ok_or_else(|| {
                    serde::de::Error::custom(format_args!("not a YYYY-MM-DD date: {x:?}"))
                })
            })
            .collect()
    }
}

/// A date in a URL path (actix's `web::Path<PathDate>`), read as chrono's
/// `NaiveDate` was: [`wire::parse_date`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathDate(pub Date);

impl<'de> serde::Deserialize<'de> for PathDate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        crate::ser::date::deserialize(d).map(PathDate)
    }
}

/// Whole microseconds since the epoch, rounded down (chrono's
/// `timestamp_micros()`).
pub fn unix_micros(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos().div_euclid(1_000)).unwrap_or(i64::MAX)
}

/// An instant written at its own offset, as chrono's `to_rfc3339()` wrote a
/// `DateTime<FixedOffset>`.
pub trait OwnOffset {
    /// The instant as RFC 3339 at its own offset (see the trait).
    fn rfc3339_own(&self) -> String;
}

impl OwnOffset for OffsetDateTime {
    fn rfc3339_own(&self) -> String {
        wire::rfc3339_at_offset(*self, SecondsFormat::AutoSi, false)
    }
}

/// API text (a generated-client `date-time` field) as the typed field wrote
/// it: read as chrono's serde read it, written with `to_rfc3339()`. Text that
/// does not read as an instant (the old client failed the whole response on
/// it) is kept as sent.
impl OwnOffset for str {
    fn rfc3339_own(&self) -> String {
        api_instant(self).map_or_else(|| self.to_string(), |at| at.rfc3339_own())
    }
}

/// API date text (a generated-client `date` field) as the typed field's
/// `to_string()` wrote it: read as chrono's serde read a `NaiveDate`
/// (lenient), written `YYYY-MM-DD`. Text that does not read as a date is kept
/// as sent.
pub fn api_ymd(s: &str) -> String {
    wire::parse_date(s).map_or_else(|| s.to_string(), wire::date)
}

/// API text read as chrono's serde read a `DateTime<FixedOffset>`: lenient
/// RFC 3339, the written offset kept.
pub fn api_instant(s: &str) -> Option<OffsetDateTime> {
    wire::parse_instant_at_offset(s)
}

/// What chrono's serde wrote for a `DateTime<FixedOffset>` (a date-time field
/// of a generated-client request): the value at its own offset, `Z` when that
/// offset is zero. For a UTC instant it is [`wire::rfc3339_z`]; it is the
/// writer of [`crate::ser::at_offset`].
pub fn serde_text(at: OffsetDateTime) -> String {
    wire::rfc3339_at_offset(at, SecondsFormat::AutoSi, true)
}

/// A queued request's date-time text moved by `delta_ms`: read as chrono's
/// serde read it, moved, written as its serde wrote it (so a zero delta still
/// writes the text the old typed field did). `None` when it does not read as
/// an instant or the move leaves the calendar.
pub fn rebase_text(s: &str, delta_ms: i64) -> Option<String> {
    let at = api_instant(s)?.checked_add(crate::Duration::milliseconds(delta_ms))?;
    Some(serde_text(at))
}

/// chrono's `with_timezone(&Utc)`: the same instant at offset zero.
pub fn to_utc(at: OffsetDateTime) -> OffsetDateTime {
    at.to_offset(UtcOffset::UTC)
}

/// chrono's `Display` of a `DateTime<FixedOffset>`: the wall clock at the
/// value's offset (`Display` of `NaiveDateTime`), a space, the offset
/// (`+HH:MM`, `+HH:MM:SS` when it has seconds). What the 7.25 generated
/// client sent for a `date-time` query parameter.
pub fn query_display(at: OffsetDateTime) -> String {
    let wall = PrimitiveDateTime::new(at.date(), at.time());
    let secs = at.offset().whole_seconds();
    let sign = if secs < 0 { '-' } else { '+' };
    let a = secs.unsigned_abs();
    let (h, m, s) = (a / 3600, a / 60 % 60, a % 60);
    let offset = if s == 0 {
        format!("{sign}{h:02}:{m:02}")
    } else {
        format!("{sign}{h:02}:{m:02}:{s:02}")
    };
    format!("{} {offset}", wire::naive_display(wall))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;
    use crate::ext::*;

    #[test]
    fn ymd_and_hms_are_chrono_s_opt_constructors() {
        assert_eq!(
            ymd(2026, 2, 28).map(DateExt::ymd).as_deref(),
            Some("2026-02-28")
        );
        assert_eq!(ymd(2026, 2, 29), None);
        assert_eq!(ymd(2026, 13, 1), None);
        assert_eq!(ymd(2026, 0, 1), None);
        assert_eq!(
            hms(23, 59, 59).map(TimeExt::hms).as_deref(),
            Some("23:59:59")
        );
        assert_eq!(hms(24, 0, 0), None);
        assert_eq!(
            utc_ymd_hms(2026, 12, 11, 9, 7, 55)
                .map(InstantExt::rfc3339_z)
                .as_deref(),
            Some("2026-12-11T09:07:55Z")
        );
    }

    #[test]
    fn a_wall_time_once_skips_the_gap_and_the_fold() {
        let cairo = crate::DEFAULT_ZONE;
        let at = |d: Date, h: u32, m: u32| PrimitiveDateTime::new(d, hms(h, m, 0).unwrap());
        // Cairo springs forward at 00:00 on the last Friday of April 2026
        // (2026-04-24) and falls back at 24:00 on the last Thursday of
        // October (2026-10-29 23:xx happens twice).
        let gap_day = ymd(2026, 4, 24).unwrap();
        let fold_day = ymd(2026, 10, 29).unwrap();
        assert_eq!(wall_instant_once(cairo, at(gap_day, 0, 30)), None);
        assert_eq!(wall_instant_once(cairo, at(fold_day, 23, 30)), None);
        assert_eq!(
            wall_instant_once(cairo, at(gap_day, 12, 0)).map(InstantExt::rfc3339_z),
            Some("2026-04-24T09:00:00Z".into())
        );
        assert_eq!(
            zoned(cairo, 2026, 4, 24, 12, 0, 0).map(InstantExt::rfc3339_z),
            Some("2026-04-24T09:00:00Z".into())
        );
        assert_eq!(zoned(cairo, 2026, 10, 29, 23, 30, 0), None);
    }

    #[test]
    fn dates_serialize_as_chrono_s_naive_date_vec() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Days {
            #[serde(with = "super::date_vec")]
            days: Vec<Date>,
        }
        let days = Days {
            days: vec![ymd(2026, 12, 11).unwrap(), ymd(2027, 1, 5).unwrap()],
        };
        let text = serde_json::to_string(&days).unwrap();
        assert_eq!(text, r#"{"days":["2026-12-11","2027-01-05"]}"#);
        assert_eq!(serde_json::from_str::<Days>(&text).unwrap(), days);
        assert!(serde_json::from_str::<Days>(r#"{"days":["soon"]}"#).is_err());
        let path: PathDate = serde_json::from_str(r#""2026-12-11""#).unwrap();
        assert_eq!(path, PathDate(ymd(2026, 12, 11).unwrap()));
    }

    #[test]
    fn micros_round_down_like_chrono() {
        let at = utc_ymd_hms(2026, 12, 11, 9, 7, 55).unwrap();
        assert_eq!(unix_micros(at), 1_796_980_075_000_000);
        let before_epoch = utc_ymd_hms(1969, 12, 31, 23, 59, 59).unwrap()
            + crate::Duration::nanoseconds(999_999_999);
        // -1 ns, rounded down to the whole microsecond before it.
        assert_eq!(unix_micros(before_epoch), -1);
    }

    /// Recorded from chrono 0.4.45 (`DateTime::<FixedOffset>::from_str`, then
    /// `to_rfc3339()` and `to_string()`).
    const VECTORS: &[(&str, &str, &str)] = &[
        (
            "2026-12-11T09:07:55Z",
            "2026-12-11T09:07:55+00:00",
            "2026-12-11 09:07:55 +00:00",
        ),
        (
            "2026-12-11T09:07:55.120Z",
            "2026-12-11T09:07:55.120+00:00",
            "2026-12-11 09:07:55.120 +00:00",
        ),
        (
            "2026-12-11T09:07:55.123456Z",
            "2026-12-11T09:07:55.123456+00:00",
            "2026-12-11 09:07:55.123456 +00:00",
        ),
        (
            "2026-12-11T09:07:55.1234567Z",
            "2026-12-11T09:07:55.123456700+00:00",
            "2026-12-11 09:07:55.123456700 +00:00",
        ),
        (
            "2026-12-11T12:07:55+03:00",
            "2026-12-11T12:07:55+03:00",
            "2026-12-11 12:07:55 +03:00",
        ),
        (
            "2026-12-11T00:30:00.5-04:30",
            "2026-12-11T00:30:00.500-04:30",
            "2026-12-11 00:30:00.500 -04:30",
        ),
        (
            "2026-12-11 09:07:55+0200",
            "2026-12-11T09:07:55+02:00",
            "2026-12-11 09:07:55 +02:00",
        ),
        (
            "2026-12-11T09:07:55+00:00",
            "2026-12-11T09:07:55+00:00",
            "2026-12-11 09:07:55 +00:00",
        ),
    ];

    #[test]
    fn api_text_writes_and_displays_as_chrono_did() {
        for (input, rfc, display) in VECTORS {
            let at = api_instant(input).unwrap_or_else(|| panic!("{input}"));
            assert_eq!(&at.rfc3339_own(), rfc, "{input}");
            assert_eq!(&input.rfc3339_own(), rfc, "{input}");
            assert_eq!(&query_display(at), display, "{input}");
        }
        // chrono's serde of the same values: `Z` for a zero offset.
        assert_eq!(
            serde_text(api_instant("2026-12-11T09:07:55.120+00:00").unwrap()),
            "2026-12-11T09:07:55.120Z"
        );
        assert_eq!(
            serde_text(api_instant("2026-12-11T12:07:55+03:00").unwrap()),
            "2026-12-11T12:07:55+03:00"
        );
        assert_eq!(
            rebase_text("2026-12-11T09:07:55Z", 0).as_deref(),
            Some("2026-12-11T09:07:55Z")
        );
        assert_eq!(
            rebase_text("2026-12-11T09:07:55+00:00", -1_500).as_deref(),
            Some("2026-12-11T09:07:53.500Z")
        );
        assert_eq!(
            rebase_text("2026-12-11T23:59:59.900+02:00", 100).as_deref(),
            Some("2026-12-12T00:00:00+02:00")
        );
        assert_eq!(rebase_text("garbage", 5), None);
        assert_eq!("not a date".rfc3339_own(), "not a date");
    }

    #[test]
    fn api_dates_write_as_the_typed_field_did() {
        // chrono's `NaiveDate` serde read these; its `to_string()` wrote the date.
        assert_eq!(api_ymd("2026-12-11"), "2026-12-11");
        assert_eq!(api_ymd("2026-1-5"), "2026-01-05");
        assert_eq!(api_ymd(" 2026-12-11 "), "2026-12-11");
        assert_eq!(api_ymd("soon"), "soon");
    }

    #[test]
    fn to_utc_keeps_the_instant() {
        let at = api_instant("2026-12-11T12:07:55+03:00").unwrap();
        assert_eq!(to_utc(at), at);
        assert_eq!(to_utc(at).rfc3339_own(), "2026-12-11T09:07:55+00:00");
    }
}
