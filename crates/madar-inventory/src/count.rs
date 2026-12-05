//! Stock counts: which counted row is "suspicious" and needs a reason before
//! the count is finalized.
//!
//! The server's rule is MadarRust `stocktakes/handlers.rs`
//! `is_variance_flagged` (finalize) and the report's SQL. Finalize compared
//! floats, so book 1 counted 0.9 at 10 % (a difference of 9.999…%) was not
//! flagged while the report, in exact `numeric`, flagged it (SHARED_RULES_PLAN
//! D1). Here it is exact: quantities in whole thousandths (the
//! `numeric(12,3)` grain), the threshold in thousandths of a percent.
//!
//! Since v0.18.0 a surplus is flagged only at double a positive book or more.
//! Since v0.20.2 a negative book reads as a book of 0: counting it up is a
//! surplus too.
//!
//! Pinned by `vectors/count_vectors.json` (hand-computed).

use crate::purchase::milli;

/// True when a counted row needs a reason before the count is finalized.
///
/// * A surplus (counted above the book) asks for no reason: it is not a loss
///   (owner, 2026-12-03). Stock counted where the book has none is a surplus
///   too, a first count above all, and there is no book to judge it against.
/// * The one surplus that does flag: a book above 0 counted at double or
///   more, whatever the threshold. That is a unit or typing mistake (grams
///   typed as kilos).
/// * A book at or below 0 is "none" as well: a negative book is sales rung
///   up before the stock was entered, so counting it up to what is on the
///   shelf is a surplus (owner, 2026-12-05). It flags only a count below 0
///   (a count is never negative).
/// * Anything else (a shortage): off by at least `pct` percent of the book.
///
/// In integers ([`milli`], the column's thousandths): `b = milli(book)`,
/// `c = milli(counted)`, `p = milli(pct)` (thousandths of a percent);
/// `b ≤ 0` flags iff `c < 0`; `c > b > 0` flags iff `c ≥ 2b`; else
/// `|c − b| × 100 000 ≥ b × p`. A threshold of 0 flags an exact count of a
/// positive book, as it always did.
#[must_use]
pub fn is_variance_flagged(book: f64, counted: f64, pct: f64) -> bool {
    let (b, c, p) = (
        i128::from(milli(book)),
        i128::from(milli(counted)),
        i128::from(milli(pct)),
    );
    if b <= 0 {
        return c < 0;
    }
    if c > b {
        return c >= 2 * b;
    }
    (c - b).abs() * 100_000 >= b * p
}

#[cfg(test)]
mod vectors {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        book: f64,
        counted: f64,
        pct: f64,
        expected: bool,
    }

    #[derive(Deserialize)]
    struct Vectors {
        cases: Vec<Case>,
    }

    #[test]
    fn count_vectors() {
        let v: Vectors = serde_json::from_str(crate::vectors::COUNT).unwrap();
        for c in &v.cases {
            assert_eq!(
                is_variance_flagged(c.book, c.counted, c.pct),
                c.expected,
                "{}",
                c.name
            );
        }
    }

    #[test]
    fn d1_the_float_rule_missed_it() {
        // MadarRust's float comparison, for the record.
        let float =
            |book: f64, counted: f64, pct: f64| (counted - book).abs() / book.abs() * 100.0 >= pct;
        assert!(!float(1.0, 0.9, 10.0));
        assert!(is_variance_flagged(1.0, 0.9, 10.0));
    }
}
