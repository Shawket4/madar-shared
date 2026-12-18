//! The ids a till derives with no network.
//!
//! - **A unit's id** comes from the key the till minted for the thing it
//!   tracks: a sale's idempotency key, a round's idempotency key. The server
//!   derives the same id when the sale or round reaches it, so a tap made
//!   offline names the unit before the server has heard of it. A sale or round
//!   with no client key (made by the server) uses its own row id as the key.
//! - **The tracking token** on the receipt's QR comes from the same key of the
//!   SALE (a dine-in bill: the bill's key, so one receipt covers every round).
//!   It is a capability: it cannot be guessed or walked, and it is not the
//!   sale's id.

use uuid::Uuid;

/// Namespace of unit ids. "madar_flow__unit" as bytes.
pub const UNIT_NS: Uuid = Uuid::from_u128(0x6d61_6461_725f_666c_6f77_5f5f_756e_6974);

/// Namespace of tracking tokens. "madar_flow_track" as bytes.
pub const TRACK_NS: Uuid = Uuid::from_u128(0x6d61_6461_725f_666c_6f77_5f74_7261_636b);

/// The id of the unit that tracks the sale or round minted with `key`.
#[must_use]
pub fn unit_id(key: Uuid) -> Uuid {
    Uuid::new_v5(&UNIT_NS, key.as_bytes())
}

/// The tracking token of the sale (or bill) minted with `key`.
#[must_use]
pub fn track_token(key: Uuid) -> Uuid {
    Uuid::new_v5(&TRACK_NS, key.as_bytes())
}

/// The path of the public tracking page for `token`, on the shop's ordering
/// host (or the generic one).
#[must_use]
pub fn track_path(token: Uuid) -> String {
    format!("/track/o/{token}")
}

/// The address the receipt's QR holds: `origin` is the shop's ordering host
/// with its scheme (`https://drops.madar-pos.cloud`), with or without a
/// trailing slash. `None` when the till knows no host.
#[must_use]
pub fn track_url(origin: &str, token: Uuid) -> Option<String> {
    let origin = origin.trim().trim_end_matches('/');
    if origin.is_empty() {
        return None;
    }
    Some(format!("{origin}{}", track_path(token)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pinned: a till in the field prints these on receipts.
    #[test]
    fn the_derivations_are_pinned() {
        let key = Uuid::nil();
        assert_eq!(
            unit_id(key).to_string(),
            "fdcf237e-6863-5000-b7d3-c328b6507b23"
        );
        assert_eq!(
            track_token(key).to_string(),
            "6242c9ab-3efc-5766-a887-3884b1427c0e"
        );
        let key = Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap();
        assert_eq!(
            unit_id(key).to_string(),
            "8bd6ffeb-9e30-5d70-89b0-841d4256d511"
        );
        assert_eq!(
            track_token(key).to_string(),
            "6b72c5aa-be72-5ea4-8b4e-8329fd06b76b"
        );
    }

    #[test]
    fn the_token_is_not_the_unit_id() {
        let key = Uuid::from_u128(7);
        assert_ne!(unit_id(key), track_token(key));
    }

    #[test]
    fn the_address_is_the_host_and_the_path() {
        let t = Uuid::from_u128(1);
        assert_eq!(
            track_url("https://drops.madar-pos.cloud/", t).as_deref(),
            Some("https://drops.madar-pos.cloud/track/o/00000000-0000-0000-0000-000000000001")
        );
        assert_eq!(track_url("  ", t), None);
    }
}
