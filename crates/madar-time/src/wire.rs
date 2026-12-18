//! How instants, dates and times are WRITTEN and READ: byte for byte what
//! chrono 0.4 wrote and accepted, so nothing on the wire, in a database row or
//! in a till's SQLite changes with the move to `time`.
//!
//! Pinned by `vectors/chrono_wire_vectors.json`, recorded from chrono 0.4.45
//! itself before it left the tree. Every repo writes and reads through these
//! (and the [`crate::ser`] serde adapters built on them), never through
//! `time`'s own formats: `time`'s RFC 3339 trims a fraction to `.12` where
//! chrono wrote `.120`, and its serde forms are not RFC 3339 at all.
use std::fmt::Write as _;

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, Weekday};

/// How many fraction digits a written second carries (chrono's
/// `SecondsFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondsFormat {
    /// None.
    Secs,
    /// Always 3.
    Millis,
    /// Always 6.
    Micros,
    /// Always 9.
    Nanos,
    /// None when whole; else 3, 6 or 9, the fewest that are exact.
    AutoSi,
}

// ── writing ─────────────────────────────────────────────────────────────────

fn push_year(out: &mut String, y: i32) {
    if (0..=9999).contains(&y) {
        let _ = write!(out, "{y:04}");
    } else if y < 0 {
        let _ = write!(out, "-{:04}", y.unsigned_abs());
    } else {
        let _ = write!(out, "+{y}");
    }
}

fn push_date(out: &mut String, d: Date) {
    push_year(out, d.year());
    let _ = write!(out, "-{:02}-{:02}", u8::from(d.month()), d.day());
}

fn push_frac(out: &mut String, nanos: u32, f: SecondsFormat) {
    match f {
        SecondsFormat::Secs => {}
        SecondsFormat::Millis => {
            let _ = write!(out, ".{:03}", nanos / 1_000_000);
        }
        SecondsFormat::Micros => {
            let _ = write!(out, ".{:06}", nanos / 1_000);
        }
        SecondsFormat::Nanos => {
            let _ = write!(out, ".{nanos:09}");
        }
        SecondsFormat::AutoSi => {
            if nanos == 0 {
            } else if nanos.is_multiple_of(1_000_000) {
                let _ = write!(out, ".{:03}", nanos / 1_000_000);
            } else if nanos.is_multiple_of(1_000) {
                let _ = write!(out, ".{:06}", nanos / 1_000);
            } else {
                let _ = write!(out, ".{nanos:09}");
            }
        }
    }
}

fn push_time(out: &mut String, t: Time, f: SecondsFormat) {
    let _ = write!(out, "{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second());
    push_frac(out, t.nanosecond(), f);
}

/// An offset as RFC 3339 writes it, `+03:00`; an offset's seconds (a zone's
/// local mean time before 1900) round to the nearest minute, as chrono did.
fn push_offset(out: &mut String, seconds: i32, use_z: bool) {
    if seconds == 0 && use_z {
        out.push('Z');
        return;
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let m = (seconds.unsigned_abs() + 30) / 60;
    let _ = write!(out, "{sign}{:02}:{:02}", m / 60, m % 60);
}

fn utc(at: OffsetDateTime) -> OffsetDateTime {
    at.to_offset(UtcOffset::UTC)
}

/// `at` in UTC as RFC 3339, chrono's `to_rfc3339_opts(f, use_z)`.
pub fn rfc3339_opts(at: OffsetDateTime, f: SecondsFormat, use_z: bool) -> String {
    rfc3339_at_offset(utc(at), f, use_z)
}

/// chrono's `DateTime<Utc>::to_rfc3339()`: `2026-12-11T09:07:55.120+00:00`.
pub fn rfc3339(at: OffsetDateTime) -> String {
    rfc3339_opts(at, SecondsFormat::AutoSi, false)
}

/// What chrono's serde wrote for a `DateTime<Utc>`: `2026-12-11T09:07:55.120Z`.
pub fn rfc3339_z(at: OffsetDateTime) -> String {
    rfc3339_opts(at, SecondsFormat::AutoSi, true)
}

/// `at` at its OWN offset (chrono's `DateTime<FixedOffset>`): `+03:00`, or
/// `Z` for a zero offset when `use_z`.
pub fn rfc3339_at_offset(at: OffsetDateTime, f: SecondsFormat, use_z: bool) -> String {
    let mut out = String::with_capacity(35);
    push_date(&mut out, at.date());
    out.push('T');
    push_time(&mut out, at.time(), f);
    push_offset(&mut out, at.offset().whole_seconds(), use_z);
    out
}

/// A civil date-time at an offset, written as RFC 3339 (the zone helpers).
pub(crate) fn rfc3339_civil(
    dt: PrimitiveDateTime,
    offset_seconds: i32,
    f: SecondsFormat,
) -> String {
    let mut out = String::with_capacity(35);
    push_date(&mut out, dt.date());
    out.push('T');
    push_time(&mut out, dt.time(), f);
    push_offset(&mut out, offset_seconds, false);
    out
}

/// chrono's `Display` of a `DateTime<Utc>`: `2026-12-11 09:07:55.120 UTC`.
pub fn display_utc(at: OffsetDateTime) -> String {
    let at = utc(at);
    let mut out = String::with_capacity(32);
    push_date(&mut out, at.date());
    out.push(' ');
    push_time(&mut out, at.time(), SecondsFormat::AutoSi);
    out.push_str(" UTC");
    out
}

/// chrono's `to_rfc2822()` of a `DateTime<Utc>`: `Fri, 11 Dec 2026 09:07:55 +0000`.
pub fn rfc2822(at: OffsetDateTime) -> String {
    let at = utc(at);
    let mut out = String::with_capacity(31);
    let _ = write!(
        out,
        "{}, {} {} ",
        weekday_short(at.weekday()),
        at.day(),
        month_short(at.month())
    );
    push_year(&mut out, at.year());
    let _ = write!(
        out,
        " {:02}:{:02}:{:02} +0000",
        at.hour(),
        at.minute(),
        at.second()
    );
    out
}

/// A date as chrono wrote a `NaiveDate`: `2026-12-11`.
pub fn date(d: Date) -> String {
    let mut out = String::with_capacity(10);
    push_date(&mut out, d);
    out
}

/// A time of day as chrono wrote a `NaiveTime`: `09:07:55`, `12:00:00.120`.
pub fn time_of_day(t: Time) -> String {
    let mut out = String::with_capacity(18);
    push_time(&mut out, t, SecondsFormat::AutoSi);
    out
}

/// A civil date-time as chrono's serde wrote a `NaiveDateTime`:
/// `2026-12-11T12:00:00.120`.
pub fn naive(dt: PrimitiveDateTime) -> String {
    let mut out = String::with_capacity(29);
    push_date(&mut out, dt.date());
    out.push('T');
    push_time(&mut out, dt.time(), SecondsFormat::AutoSi);
    out
}

/// chrono's `Display` of a `NaiveDateTime`: `2026-12-11 12:00:00.120`.
pub fn naive_display(dt: PrimitiveDateTime) -> String {
    let mut out = String::with_capacity(29);
    push_date(&mut out, dt.date());
    out.push(' ');
    push_time(&mut out, dt.time(), SecondsFormat::AutoSi);
    out
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `January`.
pub fn month_long(m: Month) -> &'static str {
    MONTHS[usize::from(u8::from(m)) - 1]
}
/// `Jan`.
pub fn month_short(m: Month) -> &'static str {
    &month_long(m)[..3]
}
/// `Monday`.
pub fn weekday_long(d: Weekday) -> &'static str {
    DAYS[usize::from(d.number_days_from_monday())]
}
/// `Mon`.
pub fn weekday_short(d: Weekday) -> &'static str {
    &weekday_long(d)[..3]
}

/// chrono's `format(pattern)` for the specifiers the Madar repos use:
/// `%Y %y %m %d %-d %e %H %M %S %B %b %A %a %%`. Anything else is written as
/// is (a pattern with another specifier is a bug the vectors catch).
pub fn strftime(dt: PrimitiveDateTime, pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let unpadded = chars.peek() == Some(&'-');
        if unpadded {
            chars.next();
        }
        let Some(spec) = chars.next() else {
            out.push('%');
            break;
        };
        let two = |out: &mut String, v: u8| {
            if unpadded {
                let _ = write!(out, "{v}");
            } else {
                let _ = write!(out, "{v:02}");
            }
        };
        match spec {
            'Y' => push_year(&mut out, dt.year()),
            'y' => {
                let _ = write!(out, "{:02}", dt.year().rem_euclid(100));
            }
            'm' => two(&mut out, u8::from(dt.month())),
            'd' => two(&mut out, dt.day()),
            'e' => {
                let _ = write!(out, "{:>2}", dt.day());
            }
            'H' => two(&mut out, dt.hour()),
            'M' => two(&mut out, dt.minute()),
            'S' => two(&mut out, dt.second()),
            'B' => out.push_str(month_long(dt.month())),
            'b' | 'h' => out.push_str(month_short(dt.month())),
            'A' => out.push_str(weekday_long(dt.weekday())),
            'a' => out.push_str(weekday_short(dt.weekday())),
            '%' => out.push('%'),
            other => {
                out.push('%');
                if unpadded {
                    out.push('-');
                }
                out.push(other);
            }
        }
    }
    out
}

/// `at`'s UTC wall clock formatted with [`strftime`].
pub fn strftime_utc(at: OffsetDateTime, pattern: &str) -> String {
    let at = utc(at);
    strftime(PrimitiveDateTime::new(at.date(), at.time()), pattern)
}

// ── instants and epochs ─────────────────────────────────────────────────────

/// Whole milliseconds since the epoch, rounded down (chrono's
/// `timestamp_millis`).
pub fn unix_millis(at: OffsetDateTime) -> i64 {
    at.unix_timestamp() * 1000 + i64::from(at.millisecond())
}

/// The instant `ms` milliseconds after the epoch (chrono's
/// `from_timestamp_millis`); `None` outside ±9999 years.
pub fn from_unix_millis(ms: i64) -> Option<OffsetDateTime> {
    let secs = ms.div_euclid(1000);
    let nanos = u32::try_from(ms.rem_euclid(1000)).ok()? * 1_000_000;
    from_unix(secs, nanos)
}

/// The instant `secs` + `nanos` after the epoch (chrono's `from_timestamp`).
pub fn from_unix(secs: i64, nanos: u32) -> Option<OffsetDateTime> {
    if nanos >= 1_000_000_000 {
        return None;
    }
    let t = OffsetDateTime::from_unix_timestamp(secs).ok()?;
    t.replace_nanosecond(nanos).ok()
}

// ── reading ─────────────────────────────────────────────────────────────────

struct Cursor<'a> {
    s: &'a [u8],
    i: usize,
    /// chrono's lenient readers (serde, `FromStr`) skip whitespace around
    /// fields; `parse_from_rfc3339` does not.
    lenient: bool,
    /// Whether whitespace may come before a literal (`-`, `:`) too: yes for
    /// serde and `FromStr`, no for `parse_from_str` patterns, whose numbers
    /// alone skip leading whitespace.
    lit_space: bool,
}

impl<'a> Cursor<'a> {
    fn new(s: &'a str, lenient: bool) -> Self {
        Cursor {
            s: s.as_bytes(),
            i: 0,
            lenient,
            lit_space: lenient,
        }
    }
    /// A `parse_from_str` pattern's reader.
    fn pattern(s: &'a str) -> Self {
        Cursor {
            s: s.as_bytes(),
            i: 0,
            lenient: true,
            lit_space: false,
        }
    }
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn space(&mut self) {
        if self.lenient {
            while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn lit(&mut self, c: u8) -> Option<()> {
        if self.lit_space {
            self.space();
        }
        self.eat(c).then_some(())
    }
    fn done(&mut self) -> bool {
        self.space();
        self.i == self.s.len()
    }
    /// Between `min` and `max` digits.
    fn digits(&mut self, min: usize, max: usize) -> Option<u32> {
        self.space();
        let start = self.i;
        let mut v: u32 = 0;
        while self.i - start < max {
            match self.peek() {
                Some(c @ b'0'..=b'9') => {
                    v = v * 10 + u32::from(c - b'0');
                    self.i += 1;
                }
                _ => break,
            }
        }
        (self.i - start >= min).then_some(v)
    }
    /// A year: up to 4 digits, or a sign and any number of digits.
    fn year(&mut self, min_digits: usize) -> Option<i32> {
        self.space();
        let neg = match self.peek() {
            Some(b'+') => {
                self.i += 1;
                Some(false)
            }
            Some(b'-') => {
                self.i += 1;
                Some(true)
            }
            _ => None,
        };
        let v = match neg {
            Some(_) => {
                let start = self.i;
                let mut v: i64 = 0;
                while let Some(c @ b'0'..=b'9') = self.peek() {
                    v = v.checked_mul(10)?.checked_add(i64::from(c - b'0'))?;
                    self.i += 1;
                }
                if self.i == start {
                    return None;
                }
                v
            }
            None => i64::from(self.digits(min_digits, 4)?),
        };
        let v = if neg == Some(true) { -v } else { v };
        i32::try_from(v).ok()
    }
    /// `.` and 1+ digits; digits past the ninth are read and dropped.
    fn fraction(&mut self) -> Option<u32> {
        if !self.eat(b'.') {
            return Some(0);
        }
        let start = self.i;
        let mut nanos: u32 = 0;
        let mut n = 0;
        while let Some(c @ b'0'..=b'9') = self.peek() {
            if n < 9 {
                nanos = nanos * 10 + u32::from(c - b'0');
                n += 1;
            }
            self.i += 1;
        }
        if self.i == start {
            return None;
        }
        while n < 9 {
            nanos *= 10;
            n += 1;
        }
        Some(nanos)
    }
}

/// A leap second (`:60`) is read, as chrono did, as the instant one second on.
struct Clock {
    hour: u8,
    minute: u8,
    second: u8,
    nanos: u32,
    leap: bool,
}

fn read_date(c: &mut Cursor<'_>, field_min: usize, year_min: usize) -> Option<Date> {
    let y = c.year(year_min)?;
    c.lit(b'-')?;
    let m = c.digits(field_min, 2)?;
    c.lit(b'-')?;
    let d = c.digits(field_min, 2)?;
    let month = Month::try_from(u8::try_from(m).ok()?).ok()?;
    Date::from_calendar_date(y, month, u8::try_from(d).ok()?).ok()
}

fn read_clock(c: &mut Cursor<'_>, field_min: usize, seconds: bool) -> Option<Clock> {
    let h = c.digits(field_min, 2)?;
    c.lit(b':')?;
    let m = c.digits(field_min, 2)?;
    let (s, nanos) = if seconds {
        c.lit(b':')?;
        let s = c.digits(field_min, 2)?;
        (s, c.fraction()?)
    } else {
        (0, 0)
    };
    if h > 23 || m > 59 || s > 60 {
        return None;
    }
    Some(Clock {
        hour: u8::try_from(h).ok()?,
        minute: u8::try_from(m).ok()?,
        second: u8::try_from(s.min(59)).ok()?,
        nanos,
        leap: s == 60,
    })
}

fn clock_time(k: &Clock) -> Option<Time> {
    Time::from_hms_nano(k.hour, k.minute, k.second, k.nanos).ok()
}

/// An offset: `Z`/`z`, `+HH:MM`; lenient also `UTC` and `+HHMM`.
fn read_offset(c: &mut Cursor<'_>) -> Option<i32> {
    c.space();
    match c.peek()? {
        b'Z' | b'z' => {
            c.i += 1;
            Some(0)
        }
        b'U' if c.lenient && c.s[c.i..].starts_with(b"UTC") => {
            c.i += 3;
            Some(0)
        }
        sign @ (b'+' | b'-') => {
            c.i += 1;
            let h = c.digits(2, 2)?;
            if !c.eat(b':') && !c.lenient {
                return None;
            }
            let m = c.digits(2, 2)?;
            if h >= 24 || m >= 60 {
                return None;
            }
            let secs = i32::try_from(h * 3600 + m * 60).ok()?;
            Some(if sign == b'-' { -secs } else { secs })
        }
        _ => None,
    }
}

fn read_instant(s: &str, lenient: bool) -> Option<OffsetDateTime> {
    let mut c = Cursor::new(s, lenient);
    let (field_min, year_min) = if lenient { (1, 1) } else { (2, 4) };
    if !lenient && matches!(c.peek(), Some(b'+' | b'-')) {
        return None;
    }
    let d = read_date(&mut c, field_min, year_min)?;
    // `T`, `t` or a space (any run of whitespace when lenient).
    match c.peek()? {
        b'T' | b't' => c.i += 1,
        b' ' => {
            c.i += 1;
        }
        x if lenient && x.is_ascii_whitespace() => c.i += 1,
        _ => return None,
    }
    let k = read_clock(&mut c, field_min, true)?;
    let off = read_offset(&mut c)?;
    if !c.done() {
        return None;
    }
    let offset = UtcOffset::from_whole_seconds(off).ok()?;
    let t = clock_time(&k)?;
    let at = PrimitiveDateTime::new(d, t).assume_offset(offset);
    Some(if k.leap {
        at.checked_add(time::Duration::SECOND)?
    } else {
        at
    })
}

/// chrono's `DateTime::parse_from_rfc3339`: strict RFC 3339 (`T`, `t` or a
/// space between date and time; `Z`, `z` or `±HH:MM`). The instant keeps the
/// offset it was written at.
pub fn parse_rfc3339(s: &str) -> Option<OffsetDateTime> {
    read_instant(s, false)
}

/// What chrono's serde and `str::parse` accepted for a `DateTime<Utc>`: RFC
/// 3339 and its loose forms (whitespace, `+HHMM`, `UTC`, a signed or short
/// year, one-digit fields). Always returned in UTC.
pub fn parse_instant(s: &str) -> Option<OffsetDateTime> {
    read_instant(s, true).map(utc)
}

/// [`parse_instant`] keeping the written offset (chrono's
/// `DateTime<FixedOffset>` serde and `str::parse`).
pub fn parse_instant_at_offset(s: &str) -> Option<OffsetDateTime> {
    read_instant(s, true)
}

/// chrono's `NaiveDate` serde and `str::parse`: `2026-12-11`, also `2026-1-5`,
/// `+2026-12-11`, surrounding whitespace.
pub fn parse_date(s: &str) -> Option<Date> {
    let mut c = Cursor::new(s, true);
    let d = read_date(&mut c, 1, 1)?;
    c.done().then_some(d)
}

/// chrono's `NaiveDate::parse_from_str(s, "%Y-%m-%d")`: as [`parse_date`]
/// but nothing may follow.
pub fn parse_date_ymd(s: &str) -> Option<Date> {
    let mut c = Cursor::pattern(s);
    let d = read_date(&mut c, 1, 1)?;
    (c.i == c.s.len()).then_some(d)
}

/// chrono's `NaiveTime` serde and `str::parse`: `HH:MM` or `HH:MM:SS[.f]`,
/// one-digit fields, surrounding whitespace. A leap second is not a time of
/// day here (chrono kept it as `:60`; nothing Madar stores has one).
pub fn parse_time(s: &str) -> Option<Time> {
    let mut c = Cursor::new(s, true);
    let h = c.digits(1, 2)?;
    c.lit(b':')?;
    let m = c.digits(1, 2)?;
    let (sec, nanos) = if c.lit(b':').is_some() {
        let sec = c.digits(1, 2)?;
        (sec, c.fraction()?)
    } else {
        (0, 0)
    };
    if !c.done() || h > 23 || m > 59 || sec > 59 {
        return None;
    }
    Time::from_hms_nano(
        u8::try_from(h).ok()?,
        u8::try_from(m).ok()?,
        u8::try_from(sec).ok()?,
        nanos,
    )
    .ok()
}

/// chrono's `NaiveTime::parse_from_str(s, "%H:%M")`.
pub fn parse_hm(s: &str) -> Option<Time> {
    let mut c = Cursor::pattern(s);
    let k = read_clock(&mut c, 1, false)?;
    (c.i == c.s.len()).then(|| clock_time(&k)).flatten()
}

/// chrono's `NaiveTime::parse_from_str(s, "%H:%M:%S")`.
pub fn parse_hms(s: &str) -> Option<Time> {
    let mut c = Cursor::pattern(s);
    let h = c.digits(1, 2)?;
    c.lit(b':')?;
    let m = c.digits(1, 2)?;
    c.lit(b':')?;
    let sec = c.digits(1, 2)?;
    if c.i != c.s.len() || h > 23 || m > 59 || sec > 59 {
        return None;
    }
    Time::from_hms(
        u8::try_from(h).ok()?,
        u8::try_from(m).ok()?,
        u8::try_from(sec).ok()?,
    )
    .ok()
}

/// chrono's `NaiveDateTime` serde and `str::parse`: `2026-12-11T09:07:55[.f]`
/// (a `T` is required, seconds too).
pub fn parse_naive(s: &str) -> Option<PrimitiveDateTime> {
    let mut c = Cursor::new(s, true);
    let d = read_date(&mut c, 1, 1)?;
    if !(c.eat(b'T') || c.eat(b't')) {
        return None;
    }
    let k = read_clock(&mut c, 1, true)?;
    if !c.done() || k.leap {
        return None;
    }
    Some(PrimitiveDateTime::new(d, clock_time(&k)?))
}

/// chrono's `NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S")` (no
/// fraction).
pub fn parse_naive_ymd_hms(s: &str) -> Option<PrimitiveDateTime> {
    let mut c = Cursor::pattern(s);
    let d = read_date(&mut c, 1, 1)?;
    if !c.eat(b'T') {
        return None;
    }
    let t = parse_hms(std::str::from_utf8(&c.s[c.i..]).ok()?)?;
    Some(PrimitiveDateTime::new(d, t))
}

/// chrono's `NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M")`.
pub fn parse_naive_ymd_hm(s: &str) -> Option<PrimitiveDateTime> {
    let mut c = Cursor::pattern(s);
    let d = read_date(&mut c, 1, 1)?;
    if !c.peek().is_some_and(|x| x.is_ascii_whitespace()) {
        return None;
    }
    let t = parse_hm(std::str::from_utf8(&c.s[c.i..]).ok()?)?;
    Some(PrimitiveDateTime::new(d, t))
}
