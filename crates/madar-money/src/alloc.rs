//! The one allocator: split an amount over weights so the shares sum to the
//! amount EXACTLY.
//!
//! Used for a combo's price over its parts (by their menu prices) and for a
//! deal's discount over the units of a chunk (by their prices). Cumulative
//! pro-rata — the `refund_split` pattern: each share is what the running
//! weight should have taken so far, minus what the earlier shares took, so
//! the rounding never adds up to a piastre more or less than the total.
//!
//! Pinned by `vectors/alloc_vectors.json` (hand-computed).

/// `num / den` rounded half away from zero, for `num ≥ 0` and `den > 0`:
/// `(2·num + den) div (2·den)`, exactly, for EVERY input. A `den` of 0 or
/// less gives 0; a negative `num` counts as 0.
///
/// Computed as the quotient plus one when the remainder is at least half of
/// `den` (`r ≥ den − r`), never as `2·num + den`, which overflowed i128 past
/// `num ≈ 8.5e37`. The two agree wherever the old form did not overflow:
/// with `num = q·den + r`, `0 ≤ r < den`, `(2·num + den) div (2·den) =
/// q + [2r ≥ den]`. `q + 1` cannot overflow: it needs `r ≥ 1`, so `den ≥ 2`
/// and `q ≤ i128::MAX / 2`. Proven in Lean by `verify/round_half_away`.
pub fn round_half_away(num: i128, den: i128) -> i128 {
    if den <= 0 {
        return 0;
    }
    let num = num.max(0);
    let q = num / den;
    let r = num % den;
    if r >= den - r {
        q + 1
    } else {
        q
    }
}

/// `total` over `weights`: one share per weight, in order.
///
/// - No weights → no shares.
/// - A negative total or weight counts as 0.
/// - When every weight is 0 the split is equal (every weight 1).
/// - Σ shares == total (after the clamp), and every share ≥ 0, for EVERY
///   input.
///
/// Weights summing past about 1.8e19 with a large total (never a price nor a
/// unit count) used to overflow `total · cum` and could return a negative
/// share. There the weights are scaled down by one power of two first; every
/// other input is split by exactly the arithmetic it always was.
pub fn split(total: i64, weights: &[i64]) -> Vec<i64> {
    if weights.is_empty() {
        return Vec::new();
    }
    let total = i128::from(total.max(0));
    let mut w: Vec<i128> = weights.iter().map(|&x| i128::from(x.max(0))).collect();
    if w.iter().all(|&x| x == 0) {
        w.iter_mut().for_each(|x| *x = 1);
    }
    let mut big_w: i128 = w.iter().sum();
    // Every `total · cum` below fits when `total · Σw` does (`cum ≤ Σw`).
    if total.checked_mul(big_w).is_none() {
        // Here `Σw > i128::MAX / total ≥ 2^64`. Shift every weight right by
        // the same k so that `Σw < 2^63`; `total · Σw` then fits (< 2^126).
        let k = (128 - big_w.leading_zeros()).saturating_sub(63);
        w.iter_mut().for_each(|x| *x >>= k);
        if w.iter().all(|&x| x == 0) {
            w.iter_mut().for_each(|x| *x = 1);
        }
        big_w = w.iter().sum();
    }
    let mut cum: i128 = 0;
    let mut prev: i128 = 0;
    let mut out = Vec::with_capacity(w.len());
    for wi in w {
        cum += wi;
        let upto = round_half_away(total * cum, big_w);
        // A share is in 0..=total, and total came from an i64.
        out.push(i64::try_from(upto - prev).unwrap_or(i64::MAX));
        prev = upto;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Vectors {
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        total: i64,
        weights: Vec<i64>,
        expected: Vec<i64>,
    }

    #[test]
    fn alloc_vectors() {
        let v: Vectors = serde_json::from_str(crate::vectors::ALLOC).unwrap();
        assert!(v.cases.len() >= 12);
        for c in &v.cases {
            assert_eq!(split(c.total, &c.weights), c.expected, "{}", c.name);
        }
    }

    #[test]
    fn the_sum_is_always_exact_and_no_share_is_negative() {
        // A small deterministic sweep (no randomness in this crate).
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..5000 {
            let n = (next() % 7) as usize + 1;
            let total = i64::try_from(next() % 1_000_000).unwrap();
            let weights: Vec<i64> = (0..n)
                .map(|_| i64::try_from(next() % 30_000).unwrap())
                .collect();
            let s = split(total, &weights);
            assert_eq!(s.len(), n);
            assert_eq!(s.iter().sum::<i64>(), total, "{total} over {weights:?}");
            assert!(s.iter().all(|&x| x >= 0), "{total} over {weights:?}: {s:?}");
        }
    }

    #[test]
    fn rounding_is_half_away() {
        assert_eq!(round_half_away(5, 2), 3);
        assert_eq!(round_half_away(3, 2), 2);
        assert_eq!(round_half_away(1, 3), 0);
        assert_eq!(round_half_away(2, 3), 1);
        assert_eq!(round_half_away(7, 0), 0);
    }
}
