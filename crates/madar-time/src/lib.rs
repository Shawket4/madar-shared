//! # madar-time
//!
//! Business-day rules the backend (MadarRust) and the Rust cores (madar-core)
//! both run, in ONE copy, and the one way every Madar repo writes and reads a
//! date or an instant. Every rule reads the branch's wall clock (its IANA
//! zone), never the device's and never UTC.
//!
//! Instants are [`time::OffsetDateTime`] (always UTC once read), dates
//! [`time::Date`], wall times [`time::Time`], wall date-times
//! [`time::PrimitiveDateTime`]; a zone is a [`Tz`]. chrono and chrono-tz are
//! gone (both unmaintained, RUSTSEC-2026-0543/0555): zones come from the tz
//! database jiff ships, read with jiff inside this crate only.
//!
//! - [`WEEK_START`] / [`week_start`]: weeks start on SATURDAY (owner rule,
//!   2026-09-17). The dashboard (`lib/week.ts`) and the backend's SQL helper
//!   (`tz::week_start_sql`) carry the same rule. Pinned by
//!   `vectors/week_vectors.json`.
//! - [`business_date_of`]: the branch-local date of an instant. Pinned by
//!   `vectors/business_date_vectors.json`.
//! - [`yymmdd`] / [`yymmdd_in`]: the `YYMMDD` segment of order, ticket and
//!   delivery refs.
//! - [`day_bounds`]: a branch-local calendar day as UTC bounds, with the DST
//!   gap rule. Pinned by `vectors/day_bounds_vectors.json` (Cairo and Beirut
//!   gap days, where midnight does not exist).
//! - [`local_parts`] / [`local_instant`]: the wall clock of a zone, both ways
//!   (a time field, a booking time, a till's hour). Pinned by
//!   `vectors/wallclock_vectors.json`. [`wall_instant`] is the general form,
//!   with the reading of a time that happens twice chosen ([`Repeated`]).
//! - [`DEFAULT_ZONE`] / [`parse_zone`] / [`zone_or_default`]: which zone. A
//!   zone is always an IANA name, never a fixed offset: Cairo is +03 from the
//!   last Friday of April to the last Thursday of October and +02 otherwise.
//! - [`offset_seconds`] / [`to_rfc3339_in`] / [`minutes_of_day`] /
//!   [`wall_clock`] / [`today_in`] / [`last_instant_of_day`]: an instant read
//!   on a zone's wall clock, at the offset in force at THAT instant.
//! - [`wire`] / [`ser`]: how an instant, a date or a time is written and read,
//!   byte for byte as chrono did (pinned by
//!   `vectors/chrono_wire_vectors.json`).
//! - [`compat`]: the chrono calls `wire` and `ext` do not name (a date from
//!   its parts, a wall time that happens once, API text at its own offset),
//!   each with chrono's answer; both consumers' `time_compat` re-export it.
//! - [`testing`]: wall-clock instants for tests and fixtures, so no test
//!   writes a fixed offset.
//!
//! Nothing here reads a clock or does I/O.

pub use time;
pub use time::{
    Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, Weekday,
};

pub mod compat;
pub mod ext;
pub mod ser;
pub mod wire;
mod zone;

pub use zone::{Tz, UnknownZone, TZDATA};

#[allow(
    clippy::unwrap_used,
    reason = "fixture code: a literal that fails to parse is a bug in this file"
)]
pub mod vectors;

pub mod testing;

/// The first day of a week, everywhere (owner rule, 2026-09-17): SATURDAY.
/// Every "this week"/"last week" window and every weekly bucket starts on it,
/// read on the scope's wall clock.
pub const WEEK_START: Weekday = Weekday::Saturday;

/// The zone a shop is in when nothing says otherwise: `organizations.timezone`'s
/// column default, the end of `effective_timezone()`'s branch → org chain.
pub const DEFAULT_ZONE: Tz = Tz::CAIRO;

/// [`DEFAULT_ZONE`]'s IANA name, for SQL and payloads.
pub const DEFAULT_ZONE_NAME: &str = "Africa/Cairo";

/// An IANA zone name as a zone. A fixed offset (`+03:00`, `UTC+3`) or an
/// abbreviation (`EEST`) is not a zone: it is wrong half the year.
pub fn parse_zone(name: &str) -> Option<Tz> {
    Tz::from_name(name)
}

/// The zone to read a branch in, and whether it had to be the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone {
    pub tz: Tz,
    /// No name, or one that is not an IANA zone: the caller should say so
    /// (a branch shown in the wrong zone is otherwise invisible).
    pub fell_back: bool,
}

/// `name` as a zone, else [`DEFAULT_ZONE`] with `fell_back` set.
pub fn zone_or_default(name: Option<&str>) -> Zone {
    match name.and_then(parse_zone) {
        Some(tz) => Zone {
            tz,
            fell_back: false,
        },
        None => Zone {
            tz: DEFAULT_ZONE,
            fell_back: true,
        },
    }
}

// ── the bridge to jiff (private) ─────────────────────────────────────────────

/// `at` as a jiff timestamp; `None` within a day of ±9999 years, where jiff's
/// range ends (every rule then reads the instant as UTC).
fn ts(at: OffsetDateTime) -> Option<jiff::Timestamp> {
    let nanos = i32::try_from(at.nanosecond()).ok()?;
    jiff::Timestamp::new(at.unix_timestamp(), nanos).ok()
}

fn civil(dt: jiff::civil::DateTime) -> PrimitiveDateTime {
    let date = Date::from_calendar_date(
        i32::from(dt.year()),
        Month::try_from(u8::try_from(dt.month()).unwrap_or(1)).unwrap_or(Month::January),
        u8::try_from(dt.day()).unwrap_or(1),
    )
    .expect("a jiff civil date is a valid calendar date");
    let time = Time::from_hms_nano(
        u8::try_from(dt.hour()).unwrap_or(0),
        u8::try_from(dt.minute()).unwrap_or(0),
        u8::try_from(dt.second()).unwrap_or(0),
        u32::try_from(dt.subsec_nanosecond()).unwrap_or(0),
    )
    .expect("a jiff civil time is a valid time of day");
    PrimitiveDateTime::new(date, time)
}

fn to_jiff_civil(dt: PrimitiveDateTime) -> Option<jiff::civil::DateTime> {
    jiff::civil::DateTime::new(
        i16::try_from(dt.year()).ok()?,
        i8::try_from(u8::from(dt.month())).ok()?,
        i8::try_from(dt.day()).ok()?,
        i8::try_from(dt.hour()).ok()?,
        i8::try_from(dt.minute()).ok()?,
        i8::try_from(dt.second()).ok()?,
        i32::try_from(dt.nanosecond()).ok()?,
    )
    .ok()
}

/// The UTC instant of a civil date-time read at a fixed offset.
fn at_offset(dt: PrimitiveDateTime, offset_seconds: i32) -> OffsetDateTime {
    let off = UtcOffset::from_whole_seconds(offset_seconds).unwrap_or(UtcOffset::UTC);
    dt.assume_offset(off).to_offset(UtcOffset::UTC)
}

fn as_utc(dt: PrimitiveDateTime) -> OffsetDateTime {
    dt.assume_utc()
}

/// `at` on `tz`'s wall clock.
fn local(tz: Tz, at: OffsetDateTime) -> PrimitiveDateTime {
    match ts(at) {
        Some(t) => civil(tz.rules().to_datetime(t)),
        None => {
            let u = at.to_offset(UtcOffset::UTC);
            PrimitiveDateTime::new(u.date(), u.time())
        }
    }
}

/// How a wall time exists on `tz`'s clock.
enum Reading {
    Once(OffsetDateTime),
    Twice(OffsetDateTime, OffsetDateTime),
    /// In a spring-forward gap; the offset in force just before it.
    Gap {
        before: i32,
    },
}

fn read_wall(tz: Tz, wall: PrimitiveDateTime) -> Option<Reading> {
    let c = to_jiff_civil(wall)?;
    Some(match tz.rules().to_ambiguous_timestamp(c).offset() {
        jiff::tz::AmbiguousOffset::Unambiguous { offset } => {
            Reading::Once(at_offset(wall, offset.seconds()))
        }
        jiff::tz::AmbiguousOffset::Fold { before, after } => Reading::Twice(
            at_offset(wall, before.seconds()),
            at_offset(wall, after.seconds()),
        ),
        jiff::tz::AmbiguousOffset::Gap { before, .. } => Reading::Gap {
            before: before.seconds(),
        },
    })
}

/// The earliest instant a wall time names, if it exists (chrono's
/// `from_local_datetime(..).earliest()`).
fn earliest(tz: Tz, wall: PrimitiveDateTime) -> Option<OffsetDateTime> {
    match read_wall(tz, wall)? {
        Reading::Once(x) | Reading::Twice(x, _) => Some(x),
        Reading::Gap { .. } => None,
    }
}

// ── the rules ────────────────────────────────────────────────────────────────

/// `date` moved by `months` calendar months (negative goes back), the day
/// clamped to the month's last day: chrono's `checked_add_months` /
/// `checked_sub_months`. `None` past the calendar's range.
pub fn add_months(date: Date, months: i32) -> Option<Date> {
    let total =
        i64::from(date.year()) * 12 + i64::from(u8::from(date.month())) - 1 + i64::from(months);
    let year = i32::try_from(total.div_euclid(12)).ok()?;
    let month = Month::try_from(u8::try_from(total.rem_euclid(12) + 1).ok()?).ok()?;
    Date::from_calendar_date(year, month, date.day().min(month.length(year))).ok()
}

/// The local date the week containing `day` starts on.
pub fn week_start(day: Date) -> Date {
    let back = (7 + i64::from(day.weekday().number_days_from_monday())
        - i64::from(WEEK_START.number_days_from_monday()))
        % 7;
    day - Duration::days(back)
}

/// The branch-local business date of an instant — the boundary [`day_bounds`]
/// draws. A DST gap cannot move a date, so the local date is exactly right
/// here.
pub fn business_date_of(tz: Tz, at: OffsetDateTime) -> Date {
    local(tz, at).date()
}

/// Today on `tz`'s wall clock, `now` being the caller's (server-corrected)
/// clock. The same date as [`business_date_of`].
pub fn today_in(tz: Tz, now: OffsetDateTime) -> Date {
    business_date_of(tz, now)
}

/// The zone's offset from UTC at `at`, in seconds (+10800 for Cairo in
/// summer, +7200 in winter).
pub fn offset_seconds(tz: Tz, at: OffsetDateTime) -> i32 {
    ts(at).map_or(0, |t| tz.rules().to_offset(t).seconds())
}

/// An offset in seconds as RFC 3339 writes it: `+03:00`, `-04:30`.
pub fn format_offset(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let m = seconds.unsigned_abs() / 60;
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}

/// `at` written in `tz`: `2026-09-23T09:02:00+03:00` in summer,
/// `2026-10-30T08:12:00+02:00` in winter, sub-seconds kept when there are any.
/// What the screens get, so they show the branch's wall clock whatever the
/// device's zone (madar-core `dawam::in_branch_zone`).
pub fn to_rfc3339_in(tz: Tz, at: OffsetDateTime) -> String {
    to_rfc3339_in_opts(tz, at, wire::SecondsFormat::AutoSi)
}

/// [`to_rfc3339_in`] with the fraction written as `f` says (chrono's
/// `with_timezone(&tz).to_rfc3339_opts(f, false)`).
pub fn to_rfc3339_in_opts(tz: Tz, at: OffsetDateTime, f: wire::SecondsFormat) -> String {
    wire::rfc3339_civil(local(tz, at), offset_seconds(tz, at), f)
}

/// `at` at the offset `tz` had then, as an `OffsetDateTime` (chrono's
/// `with_timezone(&tz).fixed_offset()`); for the rare caller that needs the
/// local fields AND the offset.
pub fn in_zone(tz: Tz, at: OffsetDateTime) -> OffsetDateTime {
    let off = UtcOffset::from_whole_seconds(offset_seconds(tz, at)).unwrap_or(UtcOffset::UTC);
    at.to_offset(off)
}

/// `at` on `tz`'s wall clock, as a wall date-time (chrono's
/// `with_timezone(&tz).naive_local()`).
pub fn local_datetime(tz: Tz, at: OffsetDateTime) -> PrimitiveDateTime {
    local(tz, at)
}

/// Minutes since local midnight on `tz`'s wall clock (0–1439).
pub fn minutes_of_day(tz: Tz, at: OffsetDateTime) -> u32 {
    local_parts(tz, at).minutes_of_day()
}

/// `at` on `tz`'s wall clock as `YYYY-MM-DD` and `HH:MM:SS` (madar-catalog's
/// `LocalNow`, the sale-window rule's input).
pub fn wall_clock(tz: Tz, at: OffsetDateTime) -> (String, String) {
    let l = local(tz, at);
    (wire::strftime(l, "%Y-%m-%d"), wire::strftime(l, "%H:%M:%S"))
}

/// The last millisecond of a branch-local day: [`day_bounds`]'s end minus
/// 1 ms, for an inclusive "to" bound.
pub fn last_instant_of_day(tz: Tz, date: Date) -> OffsetDateTime {
    day_bounds(tz, date).1 - Duration::milliseconds(1)
}

/// `YYMMDD` of a date: the date segment of `<BRANCH>-<YYMMDD>-…` refs.
pub fn yymmdd(date: Date) -> String {
    format!(
        "{:02}{:02}{:02}",
        date.year().rem_euclid(100),
        u8::from(date.month()),
        date.day()
    )
}

/// `YYMMDD` of an instant read in `tz` (the order-ref date segment the till
/// predicts offline).
pub fn yymmdd_in(tz: Tz, at: OffsetDateTime) -> String {
    yymmdd(business_date_of(tz, at))
}

/// The first instant of a branch-local calendar day. A DST gap can swallow
/// midnight (Cairo springs forward at 00:00 on the last Friday of April, Beirut
/// on the last Sunday of March): the day then starts at the first wall-clock
/// time that exists, stepping forward 30 minutes at a time. If none of the
/// first four half-hours exists, midnight is read as UTC.
pub fn local_midnight(tz: Tz, date: Date) -> OffsetDateTime {
    let midnight = PrimitiveDateTime::new(date, Time::MIDNIGHT);
    let mut t = midnight;
    for _ in 0..4 {
        if let Some(d) = earliest(tz, t) {
            return d;
        }
        t += Duration::minutes(30);
    }
    as_utc(midnight)
}

/// A branch-local calendar day as UTC bounds `[start, end)`: local midnight to
/// the next local midnight, so consecutive days tile with no gap and no
/// overlap, and a DST day is 23 or 25 hours long.
///
/// Moved from MadarRust `bookings::handlers::service_day_bounds`; madar-core's
/// `timefmt::local_day_bounds` is these instants at the zone's offset.
pub fn day_bounds(tz: Tz, date: Date) -> (OffsetDateTime, OffsetDateTime) {
    let next = date.next_day().unwrap_or(date);
    (local_midnight(tz, date), local_midnight(tz, next))
}

/// An instant read on a zone's wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalParts {
    pub date: Date,
    /// 0–23.
    pub hour: u32,
    pub minute: u32,
}

impl LocalParts {
    /// Minutes since local midnight (0–1439).
    pub fn minutes_of_day(&self) -> u32 {
        self.hour * 60 + self.minute
    }
}

/// `at` on `tz`'s wall clock: its date, hour and minute. The backend reads an
/// instant the same way (MadarRust `bookings::whatsapp::format_when`,
/// `bookings::handlers::service_today`); the dashboard's `localHHMM`,
/// `toZonedInput` and the till report's `hourOf` / `minutesOfDay` are this.
pub fn local_parts(tz: Tz, at: OffsetDateTime) -> LocalParts {
    let l = local(tz, at);
    LocalParts {
        date: l.date(),
        hour: u32::from(l.hour()),
        minute: u32::from(l.minute()),
    }
}

/// `date` at `hour`:`minute` on `tz`'s wall clock, as an instant (the
/// dashboard's `localInstant` and `fromZonedInput`). An hour or minute past
/// its range rolls over (24:00 is the next midnight), as JavaScript's `Date`
/// does.
///
/// - A time that happens twice (the autumn fall-back) is the EARLIEST.
/// - A time that never happens (the spring-forward gap) moves forward by the
///   gap: it is read at the offset in force just before the jump, so Cairo's
///   00:30 on its gap day is 01:30 +03. At midnight that is exactly
///   [`local_midnight`] (proved over the day-bound vectors); unlike a
///   30-minute step it keeps later times later, and it is what the web's
///   `TZDate` and Postgres (`madar_dawam::shift::wall_instant`) do.
///
/// The backend's booking slots (`bookings::availability::slot_starts`) read
/// their opening and closing times the same way, with [`try_wall_instant`]
/// and [`Repeated::Earliest`], so a DST day keeps its slots (sweep
/// 2026-12-12, CUST-B1). A slot whose wall-clock label repeats an earlier
/// slot's on the fall-back night is listed once.
pub fn local_instant(tz: Tz, date: Date, hour: u32, minute: u32) -> OffsetDateTime {
    let midnight = PrimitiveDateTime::new(date, Time::MIDNIGHT);
    // ponytail: minutes past the calendar's end read as the date's midnight.
    let wall = midnight
        .checked_add(Duration::minutes(i64::from(hour) * 60 + i64::from(minute)))
        .unwrap_or(midnight);
    wall_instant(tz, wall, Repeated::Earliest)
}

/// Which reading of a wall time that happens twice (the autumn fall-back).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeated {
    /// The first, still at summer time: [`local_instant`], the web's `TZDate`.
    Earliest,
    /// The second, at standard time: Postgres's `timestamp AT TIME ZONE`, and
    /// so a Dawam shift (`madar_dawam::shift::wall_instant`).
    Later,
}

/// A wall time on `tz`'s clock as an instant. A time that happens once is that
/// instant; one that happens twice is read as `repeated` says; one that never
/// happens (the spring-forward gap) moves forward by the gap, read at the
/// offset in force just before the jump (Cairo's 00:30 on its gap day is 01:30
/// +03). If no wall minute in the next three hours exists, `wall` is read as
/// UTC.
pub fn wall_instant(tz: Tz, wall: PrimitiveDateTime, repeated: Repeated) -> OffsetDateTime {
    try_wall_instant(tz, wall, repeated).unwrap_or_else(|| as_utc(wall))
}

/// [`wall_instant`], `None` where it would fall back to UTC.
pub fn try_wall_instant(
    tz: Tz,
    wall: PrimitiveDateTime,
    repeated: Repeated,
) -> Option<OffsetDateTime> {
    match read_wall(tz, wall)? {
        Reading::Once(x) => Some(x),
        Reading::Twice(first, later) => Some(match repeated {
            Repeated::Earliest => first,
            Repeated::Later => later,
        }),
        // In the gap: a wall minute after it must exist within three hours.
        Reading::Gap { before } => {
            (1..=180).find(|m| {
                wall.checked_add(Duration::minutes(*m))
                    .and_then(|w| earliest(tz, w))
                    .is_some()
            })?;
            Some(at_offset(wall, before))
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "tests"
)]
mod wire_tests;
