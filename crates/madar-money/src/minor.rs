//! [`Minor`]: whole piastres, with no arithmetic operators.
//!
//! Every operation names what it does when a figure leaves i64: `checked_*`
//! and `try_*` refuse (a caller that can say no: the server, a payload the
//! till is about to send), `saturating_*` stop at the bound (a figure that
//! must always come out: a kernel, a screen). There is no `+`, `-`, `*` or
//! `Sum`, so no money arithmetic can wrap silently.
//!
//! On every wire it is exactly an `i64`:
//! - serde: transparent, the same JSON number with the same errors;
//! - `Debug` and `Display`: the bare integer, as an `i64` prints;
//! - sqlx (feature `sqlx`, Postgres): encoded as `bigint`, decoded from
//!   `smallint`, `integer` or `bigint` (a lossless widening, so a row over the
//!   `integer` money columns can hold it), never from `numeric`;
//! - OpenAPI: deliberately no `utoipa` impl. A schema field typed `Minor`
//!   does not compile until it states `#[schema(value_type = i64)]`, so a
//!   document cannot change by accident;
//! - the browser build and the FFI never see it (they keep `i64` / `number`).
//!
//! Sweep M2 adds the type; nothing uses it yet (M1 moves the money code onto
//! it with no change of behaviour).

use std::fmt;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Whole piastres.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
#[repr(transparent)]
pub struct Minor(i64);

/// A money figure left i64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow;

impl fmt::Display for Overflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("money figure out of range")
    }
}

impl std::error::Error for Overflow {}

/// A figure that does not fit the narrower integer it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange {
    pub value: i64,
    /// The bound it passed (the narrower type's MAX, or its MIN when below).
    pub max: i64,
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} piastres is past {}", self.value, self.max)
    }
}

impl std::error::Error for OutOfRange {}

impl Minor {
    pub const ZERO: Minor = Minor(0);
    pub const MAX: Minor = Minor(i64::MAX);
    pub const MIN: Minor = Minor(i64::MIN);

    /// The only way in from an `i64`: money is made on purpose (there is no
    /// `From<i64>`, so a count cannot become money through `.into()`).
    pub const fn new(piastres: i64) -> Minor {
        Minor(piastres)
    }

    /// A figure read from a 32-bit cell or wire field (lossless).
    pub const fn from_i32(piastres: i32) -> Minor {
        Minor(piastres as i64)
    }

    pub const fn get(self) -> i64 {
        self.0
    }

    // ── checked: refuse past i64 ────────────────────────────────────────────

    pub fn checked_add(self, other: Minor) -> Option<Minor> {
        self.0.checked_add(other.0).map(Minor)
    }

    pub fn checked_sub(self, other: Minor) -> Option<Minor> {
        self.0.checked_sub(other.0).map(Minor)
    }

    /// Money × a count (a quantity, a number of units).
    pub fn checked_times(self, count: i64) -> Option<Minor> {
        self.0.checked_mul(count).map(Minor)
    }

    pub fn checked_neg(self) -> Option<Minor> {
        self.0.checked_neg().map(Minor)
    }

    pub fn checked_sum<I: IntoIterator<Item = Minor>>(figures: I) -> Option<Minor> {
        figures
            .into_iter()
            .try_fold(Minor::ZERO, |sum, m| sum.checked_add(m))
    }

    /// [`Self::checked_add`] for `?`.
    pub fn try_add(self, other: Minor) -> Result<Minor, Overflow> {
        self.checked_add(other).ok_or(Overflow)
    }

    /// [`Self::checked_sub`] for `?`.
    pub fn try_sub(self, other: Minor) -> Result<Minor, Overflow> {
        self.checked_sub(other).ok_or(Overflow)
    }

    /// [`Self::checked_times`] for `?`.
    pub fn try_times(self, count: i64) -> Result<Minor, Overflow> {
        self.checked_times(count).ok_or(Overflow)
    }

    /// [`Self::checked_sum`] for `?`.
    pub fn try_sum<I: IntoIterator<Item = Minor>>(figures: I) -> Result<Minor, Overflow> {
        Self::checked_sum(figures).ok_or(Overflow)
    }

    // ── saturating: stop at the bound ───────────────────────────────────────

    pub fn saturating_add(self, other: Minor) -> Minor {
        Minor(self.0.saturating_add(other.0))
    }

    pub fn saturating_sub(self, other: Minor) -> Minor {
        Minor(self.0.saturating_sub(other.0))
    }

    pub fn saturating_times(self, count: i64) -> Minor {
        Minor(self.0.saturating_mul(count))
    }

    pub fn saturating_sum<I: IntoIterator<Item = Minor>>(figures: I) -> Minor {
        figures
            .into_iter()
            .fold(Minor::ZERO, |sum, m| sum.saturating_add(m))
    }

    pub fn abs(self) -> Minor {
        Minor(self.0.saturating_abs())
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    // ── division, allocation, rounding (each one an existing rule) ──────────

    /// Divided by `n`, truncating toward zero: the `charged / quantity` a
    /// line's per-unit price is today. `None` for `n == 0` (or `MIN / -1`).
    pub fn div_trunc(self, n: i64) -> Option<Minor> {
        self.0.checked_div(n).map(Minor)
    }

    /// This amount over `weights`, the shares summing to it exactly
    /// ([`crate::alloc::split`]: half away, a negative amount or weight as 0).
    pub fn split(self, weights: &[i64]) -> Vec<Minor> {
        crate::alloc::split(self.0, weights)
            .into_iter()
            .map(Minor)
            .collect()
    }

    /// `self × num / den`, rounded half away from zero, computed exactly
    /// (i128). `None` for `den ≤ 0` or a result past i64.
    pub fn mul_ratio(self, num: i64, den: i64) -> Option<Minor> {
        if den <= 0 {
            return None;
        }
        let product = i128::from(self.0) * i128::from(num);
        let magnitude = crate::alloc::round_half_away(product.abs(), i128::from(den));
        let signed = if product < 0 { -magnitude } else { magnitude };
        i64::try_from(signed).ok().map(Minor)
    }

    /// A decimal figure to whole piastres, half away from zero (the tax
    /// engine's rounding). `None` past i64, never a made-up 0.
    pub fn from_decimal(d: Decimal) -> Option<Minor> {
        d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_i64()
            .map(Minor)
    }

    pub fn to_decimal(self) -> Decimal {
        Decimal::from(self.0)
    }

    // ── narrowing ───────────────────────────────────────────────────────────

    /// The figure as a 32-bit cell or wire field, or why it does not fit.
    pub fn to_i32(self) -> Result<i32, OutOfRange> {
        i32::try_from(self.0).map_err(|_| OutOfRange {
            value: self.0,
            max: if self.0 < 0 {
                i64::from(i32::MIN)
            } else {
                i64::from(i32::MAX)
            },
        })
    }

    /// Clamped into i32, only where a figure is clamped on purpose today.
    pub fn saturating_to_i32(self) -> i32 {
        i32::try_from(self.0).unwrap_or(if self.0 < 0 { i32::MIN } else { i32::MAX })
    }
}

impl fmt::Debug for Minor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::Display for Minor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl From<Minor> for i64 {
    fn from(m: Minor) -> i64 {
        m.0
    }
}

#[cfg(feature = "sqlx")]
mod pg {
    use sqlx::encode::IsNull;
    use sqlx::error::BoxDynError;
    use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef, Postgres};
    use sqlx::{Decode, Encode, Type};

    use super::Minor;

    impl Type<Postgres> for Minor {
        /// Bound as `bigint`.
        fn type_info() -> PgTypeInfo {
            <i64 as Type<Postgres>>::type_info()
        }

        /// Read from `smallint`, `integer` or `bigint`: every money column.
        fn compatible(ty: &PgTypeInfo) -> bool {
            <i64 as Type<Postgres>>::compatible(ty)
                || <i32 as Type<Postgres>>::compatible(ty)
                || <i16 as Type<Postgres>>::compatible(ty)
        }
    }

    impl<'r> Decode<'r, Postgres> for Minor {
        /// sqlx's i64 decoder reads a 2-, 4- or 8-byte integer, sign-extended.
        fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
            <i64 as Decode<'r, Postgres>>::decode(value).map(Minor)
        }
    }

    impl Encode<'_, Postgres> for Minor {
        fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
            <i64 as Encode<'_, Postgres>>::encode_by_ref(&self.0, buf)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn it_binds_as_bigint_and_reads_every_integer_column_but_nothing_else() {
            let ty = |t: PgTypeInfo| <Minor as Type<Postgres>>::compatible(&t);
            assert_eq!(
                <Minor as Type<Postgres>>::type_info(),
                <i64 as Type<Postgres>>::type_info()
            );
            assert!(ty(<i64 as Type<Postgres>>::type_info()));
            assert!(ty(<i32 as Type<Postgres>>::type_info()));
            assert!(ty(<i16 as Type<Postgres>>::type_info()));
            assert!(!ty(<f64 as Type<Postgres>>::type_info()));
            assert!(!ty(<String as Type<Postgres>>::type_info()));
            assert!(!ty(PgTypeInfo::with_name("numeric")));
            // The bytes it binds are exactly an i64's.
            let (mut a, mut b) = (PgArgumentBuffer::default(), PgArgumentBuffer::default());
            let _ = Minor::new(-1_234_567).encode_by_ref(&mut a);
            let _ = (-1_234_567_i64).encode_by_ref(&mut b);
            assert_eq!(&*a, &*b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn on_the_wire_it_is_an_i64() {
        for v in [0, 1, -1, 5_000, i64::MAX, i64::MIN] {
            let m = Minor::new(v);
            assert_eq!(
                serde_json::to_string(&m).unwrap(),
                serde_json::to_string(&v).unwrap()
            );
            assert_eq!(serde_json::from_str::<Minor>(&v.to_string()).unwrap(), m);
            assert_eq!(format!("{m:?}"), format!("{v:?}"));
            assert_eq!(format!("{m}"), format!("{v}"));
            assert_eq!(serde_json::json!({ "a": m }), serde_json::json!({ "a": v }));
        }
        // The same refusals an i64 field gives.
        for bad in ["1.5", "\"5\"", "9223372036854775808", "null"] {
            assert_eq!(
                serde_json::from_str::<Minor>(bad).is_err(),
                serde_json::from_str::<i64>(bad).is_err(),
                "{bad}"
            );
        }
        let in_struct: Option<Minor> = serde_json::from_str("null").unwrap();
        assert_eq!(in_struct, None);
    }

    #[test]
    fn checked_refuses_and_saturating_stops_at_the_bound() {
        let max = Minor::MAX;
        let one = Minor::new(1);
        assert_eq!(max.checked_add(one), None);
        assert_eq!(max.try_add(one), Err(Overflow));
        assert_eq!(max.saturating_add(one), Minor::MAX);
        assert_eq!(Minor::MIN.checked_sub(one), None);
        assert_eq!(Minor::MIN.saturating_sub(one), Minor::MIN);
        assert_eq!(Minor::new(2_500).checked_times(3), Some(Minor::new(7_500)));
        assert_eq!(Minor::new(i64::MAX / 2 + 1).checked_times(2), None);
        assert_eq!(Minor::new(i64::MAX / 2 + 1).saturating_times(2), Minor::MAX);
        assert_eq!(Minor::new(-4).saturating_times(i64::MAX), Minor::MIN);
        assert_eq!(Minor::MIN.checked_neg(), None);
        assert_eq!(Minor::MIN.abs(), Minor::MAX);
        assert!(Minor::new(1).is_positive() && !Minor::ZERO.is_positive());
        assert!(!Minor::new(-1).is_positive() && Minor::new(-1).is_negative());
        let figures = [Minor::new(100), Minor::new(250), Minor::new(-50)];
        assert_eq!(Minor::checked_sum(figures), Some(Minor::new(300)));
        assert_eq!(Minor::try_sum([max, one]), Err(Overflow));
        assert_eq!(Minor::saturating_sum([max, one]), Minor::MAX);
        assert_eq!(Minor::checked_sum([]), Some(Minor::ZERO));
    }

    #[test]
    fn division_allocation_and_rounding_follow_the_existing_rules() {
        // Truncating, as `charged / quantity` is.
        assert_eq!(Minor::new(1_000).div_trunc(3), Some(Minor::new(333)));
        assert_eq!(Minor::new(-1_000).div_trunc(3), Some(Minor::new(-333)));
        assert_eq!(Minor::new(1).div_trunc(0), None);
        assert_eq!(Minor::MIN.div_trunc(-1), None);
        // The one allocator.
        assert_eq!(
            Minor::new(15_000).split(&[12_000, 4_000, 5_000]),
            [8_571, 2_858, 3_571].map(Minor::new).to_vec()
        );
        // Half away from zero, both signs, exactly.
        assert_eq!(Minor::new(5).mul_ratio(1, 2), Some(Minor::new(3)));
        assert_eq!(Minor::new(-5).mul_ratio(1, 2), Some(Minor::new(-3)));
        assert_eq!(Minor::new(3).mul_ratio(1, 2), Some(Minor::new(2)));
        assert_eq!(Minor::new(1).mul_ratio(1, 3), Some(Minor::new(0)));
        assert_eq!(
            Minor::MAX.mul_ratio(3, 4),
            Some(Minor::new(6_917_529_027_641_081_855))
        );
        assert_eq!(Minor::MAX.mul_ratio(2, 1), None);
        assert_eq!(Minor::new(5).mul_ratio(1, 0), None);
        assert_eq!(Minor::from_decimal(dec!(14.5)), Some(Minor::new(15)));
        assert_eq!(Minor::from_decimal(dec!(-14.5)), Some(Minor::new(-15)));
        assert_eq!(Minor::from_decimal(dec!(14.499)), Some(Minor::new(14)));
        assert_eq!(Minor::from_decimal(dec!(1e20)), None);
        assert_eq!(Minor::new(-7).to_decimal(), dec!(-7));
    }

    #[test]
    fn narrowing_to_an_i32_cell_says_why_it_does_not_fit() {
        assert_eq!(Minor::new(2_147_483_647).to_i32(), Ok(i32::MAX));
        assert_eq!(
            Minor::new(2_147_483_648).to_i32(),
            Err(OutOfRange {
                value: 2_147_483_648,
                max: 2_147_483_647
            })
        );
        assert_eq!(
            Minor::new(-2_147_483_649).to_i32().map_err(|e| e.max),
            Err(-2_147_483_648)
        );
        assert_eq!(Minor::new(5_000_000_000).saturating_to_i32(), i32::MAX);
        assert_eq!(Minor::new(-5_000_000_000).saturating_to_i32(), i32::MIN);
        assert_eq!(Minor::from_i32(i32::MIN).get(), i64::from(i32::MIN));
        assert_eq!(i64::from(Minor::new(42)), 42);
    }
}
