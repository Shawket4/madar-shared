//! Ids of the day streams: one source id per (stream, branch, business day),
//! stable across runs and machines.

use uuid::Uuid;

use crate::types::SourceType;

/// The UUIDv5 namespace of the accounting day streams.
pub const ACC_NS: Uuid = Uuid::from_u128(0x6f1d1b8e_5c43_4b0a_9a57_1f7c0d3e2a11);

/// `UUIDv5(ACC_NS, "<stream>:<branch>:<YYYY-MM-DD>")`, the branch hyphenated
/// lowercase. `stream` is the day stream's source type (`pos_day`,
/// `stock_day`, `till_cash_day`, `stock_valuation`).
pub fn source_id_for_day(stream: SourceType, branch_id: Uuid, date_iso: &str) -> Uuid {
    Uuid::new_v5(
        &ACC_NS,
        format!("{}:{}:{}", stream.as_str(), branch_id, date_iso).as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_distinct() {
        let b = Uuid::from_u128(1);
        let a = source_id_for_day(SourceType::PosDay, b, "2026-12-19");
        assert_eq!(a, source_id_for_day(SourceType::PosDay, b, "2026-12-19"));
        assert_ne!(a, source_id_for_day(SourceType::StockDay, b, "2026-12-19"));
        assert_ne!(
            a,
            source_id_for_day(SourceType::PosDay, Uuid::from_u128(2), "2026-12-19")
        );
        assert_ne!(a, source_id_for_day(SourceType::PosDay, b, "2026-12-20"));
        assert_eq!(a.get_version_num(), 5);
    }
}
