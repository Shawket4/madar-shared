use super::*;

fn d(y: i32, m: u8, dd: u8) -> Date {
    Date::from_calendar_date(y, Month::try_from(m).unwrap(), dd).unwrap()
}

fn utc(y: i32, mo: u8, dd: u8, h: u8, mi: u8) -> OffsetDateTime {
    PrimitiveDateTime::new(d(y, mo, dd), Time::from_hms(h, mi, 0).unwrap()).assume_utc()
}

fn wall(date: Date, h: u8, m: u8) -> PrimitiveDateTime {
    PrimitiveDateTime::new(date, Time::from_hms(h, m, 0).unwrap())
}

fn tz(name: &str) -> Tz {
    name.parse().unwrap()
}

#[test]
fn weeks_start_on_saturday() {
    assert_eq!(WEEK_START, Weekday::Saturday);
    // 2026-09-18 is a Friday, 09-19 a Saturday.
    assert_eq!(week_start(d(2026, 9, 18)), d(2026, 9, 12));
    assert_eq!(week_start(d(2026, 9, 19)), d(2026, 9, 19));
    assert_eq!(week_start(d(2026, 9, 25)), d(2026, 9, 19));
    for n in 0..14 {
        let day = d(2026, 9, 10) + Duration::days(n);
        let s = week_start(day);
        assert_eq!(s.weekday(), Weekday::Saturday);
        assert!(s <= day && day - s < Duration::days(7));
    }
}

#[test]
fn a_ref_date_is_the_branch_local_date() {
    let cairo = DEFAULT_ZONE;
    // 22:30 UTC on the 19th is 01:30 on the 20th in Cairo (UTC+3).
    let late = utc(2026, 9, 19, 22, 30);
    assert_eq!(yymmdd_in(cairo, late), "260920");
    assert_eq!(yymmdd(business_date_of(cairo, late)), "260920");
    assert_eq!(yymmdd(d(2027, 1, 5)), "270105");
}

#[test]
fn the_default_zone_is_the_db_default() {
    assert_eq!(DEFAULT_ZONE, tz("Africa/Cairo"));
    assert_eq!(DEFAULT_ZONE.name(), DEFAULT_ZONE_NAME);
    assert_eq!(DEFAULT_ZONE_NAME, "Africa/Cairo");
}

#[test]
fn a_zone_is_an_iana_name_never_an_offset() {
    assert_eq!(parse_zone("Asia/Beirut"), Some(tz("Asia/Beirut")));
    for bad in ["", "Mars/Base", "+03:00", "UTC+3", "EEST"] {
        assert_eq!(parse_zone(bad), None, "{bad}");
    }
    assert_eq!(
        zone_or_default(Some("Asia/Beirut")),
        Zone {
            tz: tz("Asia/Beirut"),
            fell_back: false
        }
    );
    for missing in [None, Some(""), Some("Mars/Base")] {
        assert_eq!(
            zone_or_default(missing),
            Zone {
                tz: DEFAULT_ZONE,
                fell_back: true
            },
            "{missing:?}"
        );
    }
}

/// Cairo is +03 from the last Friday of April to the last Thursday of
/// October, +02 otherwise (it went back to +02 at 2026-10-29 24:00).
#[test]
fn the_offset_follows_the_zones_rules() {
    let cairo = DEFAULT_ZONE;
    assert_eq!(offset_seconds(cairo, utc(2026, 7, 15, 12, 0)), 3 * 3600);
    assert_eq!(offset_seconds(cairo, utc(2026, 1, 15, 12, 0)), 2 * 3600);
    assert_eq!(offset_seconds(cairo, utc(2026, 10, 29, 20, 59)), 3 * 3600);
    assert_eq!(offset_seconds(cairo, utc(2026, 10, 29, 21, 0)), 2 * 3600);
    assert_eq!(format_offset(3 * 3600), "+03:00");
    assert_eq!(format_offset(0), "+00:00");
    assert_eq!(format_offset(-(4 * 3600 + 30 * 60)), "-04:30");
}

#[test]
fn an_instant_is_written_at_the_zones_offset_for_that_instant() {
    let cairo = DEFAULT_ZONE;
    assert_eq!(
        to_rfc3339_in(cairo, utc(2026, 9, 23, 6, 2)),
        "2026-09-23T09:02:00+03:00"
    );
    assert_eq!(
        to_rfc3339_in(cairo, utc(2026, 10, 30, 6, 12)),
        "2026-10-30T08:12:00+02:00"
    );
    let micros = utc(2026, 9, 23, 6, 2) + Duration::microseconds(123_456);
    assert_eq!(
        to_rfc3339_in(cairo, micros),
        "2026-09-23T09:02:00.123456+03:00"
    );
}

#[test]
fn the_wall_clock_of_an_instant() {
    let cairo = DEFAULT_ZONE;
    // 07:40Z is 10:40 in summer and 09:40 in winter.
    assert_eq!(minutes_of_day(cairo, utc(2026, 7, 15, 7, 40)), 640);
    assert_eq!(minutes_of_day(cairo, utc(2026, 1, 15, 7, 40)), 580);
    assert_eq!(
        local_parts(cairo, utc(2026, 1, 15, 7, 40)).minutes_of_day(),
        580
    );
    assert_eq!(
        wall_clock(cairo, utc(2026, 9, 19, 21, 0) + Duration::seconds(5)),
        ("2026-09-20".to_string(), "00:00:05".to_string())
    );
    assert_eq!(today_in(cairo, utc(2026, 9, 19, 22, 30)), d(2026, 9, 20));
    assert_eq!(today_in(cairo, utc(2026, 1, 15, 21, 59)), d(2026, 1, 15));
}

#[test]
fn a_wall_time_that_happens_twice_is_read_as_asked() {
    let cairo = DEFAULT_ZONE;
    // 23:30 on 2026-10-29 happens at +03 and again at +02.
    let twice = wall(d(2026, 10, 29), 23, 30);
    assert_eq!(
        wall_instant(cairo, twice, Repeated::Earliest),
        utc(2026, 10, 29, 20, 30)
    );
    assert_eq!(
        wall_instant(cairo, twice, Repeated::Later),
        utc(2026, 10, 29, 21, 30)
    );
    // 00:30 on 2026-04-24 never happens: read at the +02 in force before the jump.
    let gap = wall(d(2026, 4, 24), 0, 30);
    for r in [Repeated::Earliest, Repeated::Later] {
        assert_eq!(
            wall_instant(cairo, gap, r),
            utc(2026, 4, 23, 22, 30),
            "{r:?}"
        );
    }
    let once = wall(d(2026, 1, 15), 9, 0);
    assert_eq!(
        wall_instant(cairo, once, Repeated::Later),
        utc(2026, 1, 15, 7, 0)
    );
    // `local_instant` is the earliest reading.
    assert_eq!(
        local_instant(cairo, d(2026, 10, 29), 23, 30),
        utc(2026, 10, 29, 20, 30)
    );
}

#[test]
fn the_last_instant_of_a_day_is_a_millisecond_before_the_next() {
    let cairo = DEFAULT_ZONE;
    for day in [
        d(2026, 1, 15),
        d(2026, 4, 23),
        d(2026, 4, 24),
        d(2026, 10, 29),
    ] {
        let (_, end) = day_bounds(cairo, day);
        assert_eq!(
            last_instant_of_day(cairo, day),
            end - Duration::milliseconds(1),
            "{day}"
        );
        assert_eq!(
            business_date_of(cairo, last_instant_of_day(cairo, day)),
            day,
            "{day}"
        );
    }
}

/// Moved from MadarRust `bookings::handlers::day_tests`.
#[test]
fn dst_days_are_23_and_25_hours() {
    let (s, e) = day_bounds(tz("Europe/London"), d(2026, 3, 29));
    assert_eq!(e - s, Duration::hours(23));
    let (s, e) = day_bounds(tz("Europe/London"), d(2026, 10, 25));
    assert_eq!(e - s, Duration::hours(25));
    // Midnight itself skipped (Asia/Beirut springs forward at 00:00).
    let (s, e) = day_bounds(tz("Asia/Beirut"), d(2026, 3, 29));
    assert_eq!(e - s, Duration::hours(23));
}

#[test]
fn in_zone_and_local_datetime_agree_with_the_wall_clock() {
    let cairo = DEFAULT_ZONE;
    let at = utc(2026, 7, 15, 7, 40);
    assert_eq!(in_zone(cairo, at), at);
    assert_eq!(in_zone(cairo, at).offset().whole_seconds(), 3 * 3600);
    assert_eq!(local_datetime(cairo, at), wall(d(2026, 7, 15), 10, 40));
}

#[test]
fn months_add_as_chrono_added_them() {
    assert_eq!(add_months(d(2026, 1, 31), 1), Some(d(2026, 2, 28)));
    assert_eq!(add_months(d(2028, 1, 31), 1), Some(d(2028, 2, 29)));
    assert_eq!(add_months(d(2026, 3, 15), -1), Some(d(2026, 2, 15)));
    assert_eq!(add_months(d(2026, 1, 15), -1), Some(d(2025, 12, 15)));
    assert_eq!(add_months(d(2026, 12, 28), 1), Some(d(2027, 1, 28)));
    assert_eq!(add_months(d(2026, 5, 31), -14), Some(d(2025, 3, 31)));
    assert_eq!(add_months(d(9999, 12, 1), 1), None);
}
