//! [`Tz`]: an IANA time zone, as a small `Copy` handle.
//!
//! The rules come from the tz database jiff ships (jiff-tzdb), cut by
//! `build.rs` into this crate's own table, and are read with jiff. Nothing
//! outside this crate sees jiff: a zone is a [`Tz`], an instant a
//! [`time::OffsetDateTime`].
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use jiff::tz::TimeZone;

mod table {
    include!(concat!(env!("OUT_DIR"), "/zones.rs"));
}

/// The tz database release the zone table was cut from.
pub const TZDATA: &str = table::TZDATA;

/// An IANA time zone (`Africa/Cairo`, `Asia/Beirut`, and the database's other
/// names, aliases such as `Egypt` included). Never a fixed offset.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tz(u16);

static RULES: [OnceLock<TimeZone>; table::COUNT] = [const { OnceLock::new() }; table::COUNT];

impl Tz {
    /// `Africa/Cairo`: entry 0 of the table (build.rs puts it there).
    pub(crate) const CAIRO: Tz = Tz(0);

    /// The zone's IANA name, as written in the database.
    pub fn name(self) -> &'static str {
        table::NAMES[usize::from(self.0)]
    }

    /// The zone named exactly `name` (case matters, as it did with chrono-tz).
    pub fn from_name(name: &str) -> Option<Tz> {
        if name == table::NAMES[0] {
            return Some(Tz::CAIRO);
        }
        // Entries after the first are sorted (build.rs).
        let i = table::NAMES[1..].binary_search(&name).ok()? + 1;
        u16::try_from(i).ok().map(Tz)
    }

    /// Every zone in the table, `Africa/Cairo` first.
    pub fn all() -> impl Iterator<Item = Tz> {
        (0..table::COUNT).filter_map(|i| u16::try_from(i).ok().map(Tz))
    }

    /// The zone's rules, parsed once per process.
    pub(crate) fn rules(self) -> &'static TimeZone {
        let i = usize::from(self.0);
        RULES[i].get_or_init(|| {
            let (s, e) = table::RANGES[i];
            let bytes = &table::TZIF[s as usize..e as usize];
            TimeZone::tzif(table::NAMES[i], bytes)
                .expect("the bundled tz database parses (checked by build and tests)")
        })
    }
}

impl fmt::Debug for Tz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Tz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A name that is not a zone in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownZone(pub String);

impl fmt::Display for UnknownZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}' is not an IANA time zone", self.0)
    }
}

impl std::error::Error for UnknownZone {}

impl FromStr for Tz {
    type Err = UnknownZone;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Tz::from_name(s).ok_or_else(|| UnknownZone(s.to_string()))
    }
}

impl serde::Serialize for Tz {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> serde::Deserialize<'de> for Tz {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = <std::borrow::Cow<'de, str> as serde::Deserialize>::deserialize(d)?;
        Tz::from_name(&name).ok_or_else(|| serde::de::Error::custom(UnknownZone(name.into_owned())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cairo_is_entry_zero_and_every_zone_parses() {
        assert_eq!(Tz::CAIRO.name(), "Africa/Cairo");
        for tz in Tz::all() {
            let _ = tz.rules();
            assert_eq!(Tz::from_name(tz.name()), Some(tz));
        }
    }

    #[test]
    fn names_are_exact() {
        assert_eq!(Tz::from_name("africa/cairo"), None);
        assert_eq!(Tz::from_name("Factory"), None);
        assert_eq!("Asia/Beirut".parse::<Tz>().map(Tz::name), Ok("Asia/Beirut"));
        assert!("Mars/Base".parse::<Tz>().is_err());
    }
}
