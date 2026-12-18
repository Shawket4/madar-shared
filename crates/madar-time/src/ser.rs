//! serde adapters that write and read exactly what chrono's serde did, for
//! `#[serde(with = "madar_time::ser::instant")]` and friends.
//!
//! `time`'s own serde (its `serde` feature) is a different, non-RFC 3339
//! format: never turn it on. A `time` field without one of these adapters
//! does not compile, which is the point.
//!
//! | field | adapter | written as |
//! |---|---|---|
//! | `OffsetDateTime` (was `DateTime<Utc>`) | [`instant`] / [`instant_opt`] | `2026-12-11T09:07:55.120Z` |
//! | `OffsetDateTime` (was `DateTime<FixedOffset>`) | [`at_offset`] / [`at_offset_opt`] | `2026-12-11T12:07:55+03:00` |
//! | `Date` (was `NaiveDate`) | [`date`] / [`date_opt`] | `2026-12-11` |
//! | `Time` (was `NaiveTime`) | [`time`] / [`time_opt`] | `09:07:55`, `12:00:00.120` |
//! | `PrimitiveDateTime` (was `NaiveDateTime`) | [`naive`] / [`naive_opt`] | `2026-12-11T09:07:55` |

macro_rules! adapter {
    ($name:ident, $opt:ident, $ty:ty, $write:path, $read:path, $what:literal) => {
        #[doc = concat!("A `", stringify!($ty), "` written as chrono did (", $what, ").")]
        pub mod $name {
            use serde::{Deserialize, Deserializer, Serializer};
            pub fn serialize<S: Serializer>(v: &$ty, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&$write(*v))
            }
            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<$ty, D::Error> {
                let s = <std::borrow::Cow<'de, str>>::deserialize(d)?;
                $read(&s).ok_or_else(|| {
                    serde::de::Error::custom(format_args!(concat!("not ", $what, ": {:?}"), s))
                })
            }
        }
        #[doc = concat!("An `Option<", stringify!($ty), ">` written as chrono did (", $what, ", or null).")]
        pub mod $opt {
            use serde::{Deserialize, Deserializer, Serializer};
            pub fn serialize<S: Serializer>(v: &Option<$ty>, s: S) -> Result<S::Ok, S::Error> {
                match v {
                    Some(v) => s.serialize_some(&$write(*v)),
                    None => s.serialize_none(),
                }
            }
            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<$ty>, D::Error> {
                let s = <Option<std::borrow::Cow<'de, str>>>::deserialize(d)?;
                match s {
                    None => Ok(None),
                    Some(s) => $read(&s).map(Some).ok_or_else(|| {
                        serde::de::Error::custom(format_args!(concat!("not ", $what, ": {:?}"), s))
                    }),
                }
            }
        }
    };
}

fn at_own_offset(at: ::time::OffsetDateTime) -> String {
    crate::wire::rfc3339_at_offset(at, crate::wire::SecondsFormat::AutoSi, true)
}

adapter!(
    instant,
    instant_opt,
    ::time::OffsetDateTime,
    crate::wire::rfc3339_z,
    crate::wire::parse_instant,
    "an RFC 3339 instant"
);
adapter!(
    at_offset,
    at_offset_opt,
    ::time::OffsetDateTime,
    super::at_own_offset,
    crate::wire::parse_instant_at_offset,
    "an RFC 3339 instant"
);
adapter!(
    date,
    date_opt,
    ::time::Date,
    crate::wire::date,
    crate::wire::parse_date,
    "a YYYY-MM-DD date"
);
adapter!(
    time,
    time_opt,
    ::time::Time,
    crate::wire::time_of_day,
    crate::wire::parse_time,
    "an HH:MM[:SS] time"
);
adapter!(
    naive,
    naive_opt,
    ::time::PrimitiveDateTime,
    crate::wire::naive,
    crate::wire::parse_naive,
    "a YYYY-MM-DDTHH:MM:SS date-time"
);

/// `Vec<OffsetDateTime>` as chrono wrote `Vec<DateTime<Utc>>`.
pub mod instant_vec {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &[::time::OffsetDateTime], s: S) -> Result<S::Ok, S::Error> {
        let out: Vec<String> = v.iter().map(|t| crate::wire::rfc3339_z(*t)).collect();
        out.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<::time::OffsetDateTime>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|s| {
                crate::wire::parse_instant(s).ok_or_else(|| {
                    serde::de::Error::custom(format_args!("not an RFC 3339 instant: {s:?}"))
                })
            })
            .collect()
    }
}
