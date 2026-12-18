//! Every writer and reader in [`crate::wire`] / [`crate::ser`] against what
//! chrono 0.4.45 + chrono-tz 0.10.4 did (`vectors/chrono_wire_vectors.json`,
//! recorded from chrono itself on 2026-12-11).
//!
//! Known, deliberate differences (each asserted below, not skipped silently):
//! - a leap second (`:60`) as a TIME OF DAY: chrono kept `23:59:60`; a `Time`
//!   cannot, so it is refused (an instant with `:60` still reads, as the next
//!   second, the instant chrono meant);
//! - years past 9999: `time` stops there (`+10000-01-01` is refused);
//! - the last day of year 9999 read in a zone: past jiff's range, so it is read
//!   in UTC.
use serde_json::{json, Value};

use crate::wire::{self, SecondsFormat};
use crate::Tz;

const VECTORS: &str = include_str!("../vectors/chrono_wire_vectors.json");

fn doc() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Instant(#[serde(with = "crate::ser::instant")] time::OffsetDateTime);
#[derive(serde::Serialize)]
struct AtOffset(#[serde(with = "crate::ser::at_offset")] time::OffsetDateTime);
#[derive(serde::Serialize, serde::Deserialize)]
struct D(#[serde(with = "crate::ser::date")] time::Date);
#[derive(serde::Serialize, serde::Deserialize)]
struct T(#[serde(with = "crate::ser::time")] time::Time);
#[derive(serde::Serialize, serde::Deserialize)]
struct N(#[serde(with = "crate::ser::naive")] time::PrimitiveDateTime);

fn instant(row: &Value) -> time::OffsetDateTime {
    wire::from_unix(
        row["secs"].as_i64().unwrap(),
        row["nanos"].as_u64().unwrap() as u32,
    )
    .unwrap()
}

#[test]
fn instants_are_written_as_chrono_wrote_them() {
    let d = doc();
    let rows = d["written"].as_array().unwrap();
    assert_eq!(rows.len(), 200);
    for r in rows {
        let at = instant(r);
        let ctx = r["unix_nanos"].as_str().unwrap();
        assert_eq!(
            json!(serde_json::to_value(Instant(at)).unwrap()),
            r["serde"],
            "serde {ctx}"
        );
        assert_eq!(wire::rfc3339(at), r["rfc3339"], "rfc3339 {ctx}");
        assert_eq!(wire::rfc3339_z(at), r["serde"], "rfc3339_z {ctx}");
        assert_eq!(wire::display_utc(at), r["display"], "display {ctx}");
        assert_eq!(wire::rfc3339_z(at), r["debug"], "debug {ctx}");
        assert_eq!(wire::rfc2822(at), r["rfc2822"], "rfc2822 {ctx}");
        assert_eq!(
            wire::unix_millis(at),
            r["millis"].as_i64().unwrap(),
            "millis {ctx}"
        );
        for (name, f) in [
            ("secs", SecondsFormat::Secs),
            ("millis", SecondsFormat::Millis),
            ("micros", SecondsFormat::Micros),
            ("nanos", SecondsFormat::Nanos),
            ("autosi", SecondsFormat::AutoSi),
        ] {
            assert_eq!(
                wire::rfc3339_opts(at, f, true),
                r[format!("rfc3339_{name}_z")],
                "{name} Z {ctx}"
            );
            assert_eq!(
                wire::rfc3339_opts(at, f, false),
                r[format!("rfc3339_{name}")],
                "{name} {ctx}"
            );
        }
        // Past jiff's range (the last day of year 9999): read in UTC instead.
        let in_range = r["secs"].as_i64().unwrap() < 253_402_214_400;
        for (zone, z) in r["zoned"].as_object().unwrap() {
            let tz: Tz = zone.parse().unwrap();
            if !in_range && zone != "UTC" {
                continue;
            }
            assert_eq!(crate::to_rfc3339_in(tz, at), z["rfc3339"], "{zone} {ctx}");
            assert_eq!(
                crate::to_rfc3339_in(tz, at),
                z["rfc3339_autosi"],
                "{zone} {ctx}"
            );
            assert_eq!(
                crate::to_rfc3339_in_opts(tz, at, SecondsFormat::Secs),
                z["rfc3339_secs"],
                "{zone} secs {ctx}"
            );
            assert_eq!(
                wire::date(crate::business_date_of(tz, at)),
                z["date"],
                "{zone} date {ctx}"
            );
            // A zone's own offset, seconds and all (LMT), is what chrono's
            // `fixed_offset()` serialised; ours drops the seconds the same way
            // only when written, so compare the written forms.
            assert_eq!(
                serde_json::to_value(AtOffset(crate::in_zone(tz, at))).unwrap(),
                z["fixed_serde"],
                "{zone} fixed {ctx}"
            );
        }
    }
}

#[test]
fn patterns_are_formatted_as_chrono_formatted_them() {
    let d = doc();
    for r in d["formatted"].as_array().unwrap() {
        let at = instant(r);
        for (pattern, want) in r.as_object().unwrap() {
            if pattern == "secs" || pattern == "nanos" {
                continue;
            }
            assert_eq!(
                wire::strftime_utc(at, pattern),
                *want,
                "{pattern} {}",
                r["secs"]
            );
        }
    }
}

#[test]
fn dates_times_and_wall_datetimes_are_written_as_chrono_wrote_them() {
    let d = doc();
    for r in d["dates"].as_array().unwrap() {
        let date = wire::parse_date(r["display"].as_str().unwrap()).unwrap();
        assert_eq!(wire::date(date), r["display"]);
        assert_eq!(serde_json::to_value(D(date)).unwrap(), r["serde"]);
    }
    for r in d["times"].as_array().unwrap() {
        let h = &r["hmsn"];
        let t = time::Time::from_hms_nano(
            h[0].as_str().unwrap().parse().unwrap(),
            h[1].as_str().unwrap().parse().unwrap(),
            h[2].as_str().unwrap().parse().unwrap(),
            h[3].as_str().unwrap().parse().unwrap(),
        )
        .unwrap();
        assert_eq!(wire::time_of_day(t), r["display"]);
        assert_eq!(serde_json::to_value(T(t)).unwrap(), r["serde"]);
    }
    for r in d["naive_datetimes"].as_array().unwrap() {
        let date = wire::parse_date(r["date"].as_str().unwrap()).unwrap();
        let t = wire::parse_time(r["time"].as_str().unwrap()).unwrap();
        let n = time::PrimitiveDateTime::new(date, t);
        assert_eq!(wire::naive_display(n), r["display"]);
        assert_eq!(serde_json::to_value(N(n)).unwrap(), r["serde"]);
    }
}

/// `{"ok": [secs, nanos(, offset)]}` or `{"err": …}` as an option; chrono's
/// leap second (`nanos` ≥ 1e9) is the next second.
fn want_instant(v: &Value) -> Option<(i64, u32, Option<i64>)> {
    let ok = v.get("ok")?;
    let mut secs = ok[0].as_i64().unwrap();
    let mut nanos = ok[1].as_u64().unwrap() as u32;
    if nanos >= 1_000_000_000 {
        secs += 1;
        nanos -= 1_000_000_000;
    }
    Some((secs, nanos, ok.get(2).and_then(Value::as_i64)))
}

fn got(at: Option<time::OffsetDateTime>, with_offset: bool) -> Option<(i64, u32, Option<i64>)> {
    at.map(|t| {
        (
            t.unix_timestamp(),
            t.nanosecond(),
            with_offset.then(|| i64::from(t.offset().whole_seconds())),
        )
    })
}

#[test]
fn instants_are_read_as_chrono_read_them() {
    let d = doc();
    for r in d["reads"]["instants"].as_array().unwrap() {
        let s = r["input"].as_str().unwrap();
        assert_eq!(
            got(wire::parse_instant(s), false),
            want_instant(&r["serde_utc"]),
            "serde {s:?}"
        );
        assert_eq!(
            got(wire::parse_instant(s), false),
            want_instant(&r["from_str_utc"]),
            "from_str {s:?}"
        );
        assert_eq!(
            got(wire::parse_rfc3339(s), true),
            want_instant(&r["parse_from_rfc3339"]),
            "rfc3339 {s:?}"
        );
        assert_eq!(
            got(wire::parse_instant_at_offset(s), true),
            want_instant(&r["serde_fixed"]),
            "fixed {s:?}"
        );
        let via_serde: Result<Instant, _> = serde_json::from_value(json!(s));
        assert_eq!(
            got(via_serde.ok().map(|i| i.0), false),
            want_instant(&r["serde_utc"]),
            "ser {s:?}"
        );
    }
}

fn want_str(v: &Value) -> Option<String> {
    v.get("ok").map(|x| x.as_str().unwrap().to_string())
}

#[test]
fn dates_times_and_wall_datetimes_are_read_as_chrono_read_them() {
    let d = doc();
    for r in d["reads"]["dates"].as_array().unwrap() {
        let s = r["input"].as_str().unwrap();
        // `+10000-01-01`: past `time`'s years (and not in this corpus).
        assert_eq!(
            wire::parse_date(s).map(wire::date),
            want_str(&r["serde"]),
            "serde {s:?}"
        );
        assert_eq!(
            wire::parse_date(s).map(wire::date),
            want_str(&r["from_str"]),
            "from_str {s:?}"
        );
        assert_eq!(
            wire::parse_date_ymd(s).map(wire::date),
            want_str(&r["parse_ymd"]),
            "ymd {s:?}"
        );
        let via_serde: Result<D, _> = serde_json::from_value(json!(s));
        assert_eq!(
            via_serde.ok().map(|x| wire::date(x.0)),
            want_str(&r["serde"]),
            "ser {s:?}"
        );
    }
    for r in d["reads"]["times"].as_array().unwrap() {
        let s = r["input"].as_str().unwrap();
        if s == "23:59:60" {
            // The one deliberate difference: a leap second is no time of day.
            assert_eq!(wire::parse_time(s), None);
            assert_eq!(wire::parse_hms(s), None);
            continue;
        }
        assert_eq!(
            wire::parse_time(s).map(wire::time_of_day),
            want_str(&r["serde"]),
            "serde {s:?}"
        );
        assert_eq!(
            wire::parse_time(s).map(wire::time_of_day),
            want_str(&r["from_str"]),
            "from_str {s:?}"
        );
        assert_eq!(
            wire::parse_hm(s).map(wire::time_of_day),
            want_str(&r["parse_hm"]),
            "hm {s:?}"
        );
        assert_eq!(
            wire::parse_hms(s).map(wire::time_of_day),
            want_str(&r["parse_hms"]),
            "hms {s:?}"
        );
        let via_serde: Result<T, _> = serde_json::from_value(json!(s));
        assert_eq!(
            via_serde.ok().map(|x| wire::time_of_day(x.0)),
            want_str(&r["serde"]),
            "ser {s:?}"
        );
    }
    for r in d["reads"]["naive_datetimes"].as_array().unwrap() {
        let s = r["input"].as_str().unwrap();
        assert_eq!(
            wire::parse_naive(s).map(wire::naive_display),
            want_str(&r["serde"]),
            "serde {s:?}"
        );
        assert_eq!(
            wire::parse_naive(s).map(wire::naive_display),
            want_str(&r["from_str"]),
            "from_str {s:?}"
        );
        assert_eq!(
            wire::parse_naive_ymd_hms(s).map(wire::naive_display),
            want_str(&r["parse_iso_t"]),
            "iso {s:?}"
        );
        assert_eq!(
            wire::parse_naive_ymd_hm(s).map(wire::naive_display),
            want_str(&r["parse_space_hm"]),
            "space hm {s:?}"
        );
        let via_serde: Result<N, _> = serde_json::from_value(json!(s));
        assert_eq!(
            via_serde.ok().map(|x| wire::naive_display(x.0)),
            want_str(&r["serde"]),
            "ser {s:?}"
        );
    }
}

#[test]
fn zones_are_the_ones_chrono_tz_knew_and_parse_alike() {
    let d = doc();
    let mut want: Vec<&str> = d["zones"]["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    want.sort_unstable();
    let mut have: Vec<&str> = Tz::all().map(Tz::name).collect();
    have.sort_unstable();
    if std::env::var("MADAR_TZ_FILTER").is_err() {
        assert_eq!(have, want);
    } else {
        assert!(have.iter().all(|n| want.contains(n)));
    }
    for p in d["zones"]["parse_probes"].as_array().unwrap() {
        let input = p["input"].as_str().unwrap();
        assert_eq!(
            crate::parse_zone(input).map(|z| z.name().to_string()),
            p["parses"].as_str().map(str::to_string),
            "{input:?}"
        );
    }
}

#[test]
fn epoch_millis_round_trip_as_chrono_did() {
    for ms in [
        0i64,
        1,
        -1,
        999,
        -999,
        1_000,
        -1_001,
        1_796_980_075_123,
        -62_135_596_800_000,
    ] {
        let at = wire::from_unix_millis(ms).unwrap();
        assert_eq!(wire::unix_millis(at), ms, "{ms}");
    }
    assert_eq!(wire::from_unix(0, 1_000_000_000), None);
}
