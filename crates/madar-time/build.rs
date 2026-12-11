//! The zone table madar-time reads: every IANA name in jiff-tzdb (the
//! tz database jiff ships), or only those `MADAR_TZ_FILTER` names, with its
//! TZif bytes. `Africa/Cairo` is always first, so `DEFAULT_ZONE` is entry 0.
//!
//! `MADAR_TZ_FILTER` is the public wasm's cut (scripts/tz-filter.txt): an
//! alternation of exact names, `(Africa/Cairo|Asia/Beirut|…)`. Unset, every
//! zone chrono-tz knew is kept (jiff-tzdb's `Factory` is not a place, and
//! chrono-tz never parsed it).
use std::collections::HashMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

const DEFAULT: &str = "Africa/Cairo";

fn main() {
    println!("cargo:rerun-if-env-changed=MADAR_TZ_FILTER");
    println!("cargo:rerun-if-changed=build.rs");

    let filter: Option<Vec<String>> = env::var("MADAR_TZ_FILTER").ok().map(|f| {
        f.trim()
            .trim_start_matches('(')
            .trim_end_matches(')')
            .split('|')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });

    let mut names: Vec<&'static str> = jiff_tzdb::available()
        .filter(|n| *n != "Factory")
        .filter(|n| filter.as_ref().is_none_or(|f| f.iter().any(|x| x == n)))
        .collect();
    if let Some(f) = &filter {
        for want in f {
            assert!(
                names.contains(&want.as_str()),
                "MADAR_TZ_FILTER names {want}, which jiff-tzdb does not have"
            );
        }
    }
    names.sort_unstable();
    names.dedup();
    let at = names
        .iter()
        .position(|n| *n == DEFAULT)
        .expect("Africa/Cairo is always in the table");
    let cairo = names.remove(at);
    names.insert(0, cairo);

    // One copy of each distinct TZif blob (links share their target's).
    let mut blob: Vec<u8> = Vec::new();
    let mut seen: HashMap<&'static [u8], (usize, usize)> = HashMap::new();
    let mut ranges = Vec::with_capacity(names.len());
    for n in &names {
        let (_, data) = jiff_tzdb::get(n).expect("a name jiff-tzdb listed");
        let r = *seen.entry(data).or_insert_with(|| {
            let start = blob.len();
            blob.extend_from_slice(data);
            (start, blob.len())
        });
        ranges.push(r);
    }

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out.join("tzdb.bin"), &blob).expect("write tzdb.bin");
    let mut rs = String::new();
    writeln!(rs, "/// The tz database release the table was cut from.")
        .expect("a String takes any write");
    writeln!(
        rs,
        "pub(crate) const TZDATA: &str = {:?};",
        tzdata_version()
    )
    .expect("a String takes any write");
    writeln!(rs, "pub(crate) const COUNT: usize = {};", names.len())
        .expect("a String takes any write");
    writeln!(rs, "pub(crate) static NAMES: [&str; COUNT] = [").expect("a String takes any write");
    for n in &names {
        writeln!(rs, "    {n:?},").expect("a String takes any write");
    }
    writeln!(rs, "];").expect("a String takes any write");
    writeln!(rs, "pub(crate) static RANGES: [(u32, u32); COUNT] = [")
        .expect("a String takes any write");
    for (s, e) in &ranges {
        writeln!(rs, "    ({s}, {e}),").expect("a String takes any write");
    }
    writeln!(rs, "];").expect("a String takes any write");
    writeln!(
        rs,
        "pub(crate) static TZIF: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/tzdb.bin\"));"
    )
    .expect("a String takes any write");
    fs::write(out.join("zones.rs"), rs).expect("write zones.rs");
}

/// jiff-tzdb keeps its release name private, so it is written here: change it
/// with the jiff-tzdb pin in Cargo.toml.
fn tzdata_version() -> String {
    "jiff-tzdb 1.0.0 (tzdata 2026f)".to_string()
}
