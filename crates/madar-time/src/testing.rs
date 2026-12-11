//! Wall-clock instants for tests and fixtures, at the zone's REAL offset.
//!
//! A fixture that writes `…T08:12:00+03:00` is right for Cairo only half the
//! year: from 2026-10-29 24:00 Cairo is +02 again, and a test that reads that
//! instant back in the branch's zone gets 07:12. Build the instant from the
//! wall clock instead, so it reads back as written on any day:
//! `wall_rfc3339(tz, today, "08:12")`. To pin both halves of the year, run the
//! test on [`SEASONS`].

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime};

use crate::{to_rfc3339_in, wall_instant, Repeated, Tz};

const fn day(y: i32, m: Month, d: u8) -> Date {
    match Date::from_calendar_date(y, m, d) {
        Ok(d) => d,
        Err(_) => panic!("a valid date"),
    }
}

/// A summer and a winter day (northern hemisphere): Cairo is +03 on the first
/// and +02 on the second.
pub const SEASONS: [Date; 2] = [day(2026, Month::July, 15), day(2026, Month::January, 15)];

/// `date` at `hh_mm` (`HH:MM` or `HH:MM:SS`) on `tz`'s wall clock, as an
/// instant ([`wall_instant`], earliest reading). Panics on a malformed time:
/// that is a bug in the test.
pub fn wall(tz: Tz, date: Date, hh_mm: &str) -> OffsetDateTime {
    let time = crate::wire::parse_hms(hh_mm)
        .or_else(|| crate::wire::parse_hm(hh_mm))
        .unwrap_or_else(|| panic!("a wall time is HH:MM or HH:MM:SS, not {hh_mm:?}"));
    wall_instant(tz, PrimitiveDateTime::new(date, time), Repeated::Earliest)
}

/// [`wall`] written in `tz` at its real offset that day:
/// `wall_rfc3339(cairo, 2026-10-30, "08:12")` is `2026-10-30T08:12:00+02:00`.
pub fn wall_rfc3339(tz: Tz, date: Date, hh_mm: &str) -> String {
    to_rfc3339_in(tz, wall(tz, date, hh_mm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_ZONE as CAIRO;

    fn d(y: i32, m: u8, dd: u8) -> Date {
        Date::from_calendar_date(y, Month::try_from(m).unwrap(), dd).unwrap()
    }

    #[test]
    fn a_wall_time_reads_back_as_written_in_either_season() {
        assert_eq!(
            crate::wire::rfc3339_z(wall(CAIRO, d(2026, 10, 30), "08:12")),
            "2026-10-30T06:12:00Z"
        );
        assert_eq!(
            wall_rfc3339(CAIRO, d(2026, 10, 30), "08:12"),
            "2026-10-30T08:12:00+02:00"
        );
        assert_eq!(
            wall_rfc3339(CAIRO, d(2026, 7, 15), "08:12:30"),
            "2026-07-15T08:12:30+03:00"
        );
        for day in SEASONS {
            assert_eq!(
                crate::minutes_of_day(CAIRO, wall(CAIRO, day, "10:40")),
                640,
                "{day}"
            );
        }
    }

    #[test]
    fn the_seasons_differ_where_the_zone_keeps_dst() {
        let [summer, winter] =
            SEASONS.map(|day| crate::offset_seconds(CAIRO, wall(CAIRO, day, "12:00")));
        assert_eq!((summer, winter), (3 * 3600, 2 * 3600));
    }

    #[test]
    #[should_panic(expected = "HH:MM")]
    fn a_malformed_wall_time_is_a_bug_in_the_test() {
        let _ = wall(CAIRO, d(2026, 1, 15), "8h12");
    }
}
