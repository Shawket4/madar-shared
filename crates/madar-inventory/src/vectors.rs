//! Inventory vectors: the transfer step table, receive checks and
//! replenishment suggestions. Regenerate deliberately:
//! `MADAR_REGENERATE_INVENTORY_VECTORS=1 cargo test -p madar-inventory inventory_vectors`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::replenish::{self, Input, Suggestion};
use crate::transfer::{
    self, Action, ChargedTo, DifferenceResolution, DispatchLine, DispatchRefusal, Outcome,
    ReceiveRefusal, ResolveRefusal, Side, TransferStatus,
};

/// The file, for consumer tests.
pub const INVENTORY: &str = include_str!("../vectors/inventory_vectors.json");
/// Transfers v2 (hand-computed): the swap, dispatch and receipt checks,
/// transfer prices and difference resolutions.
pub const TRANSFER: &str = include_str!("../vectors/transfer_vectors.json");
/// `purchase` (hand-computed).
pub const PURCHASE: &str = include_str!("../vectors/purchase_vectors.json");
/// `count` (hand-computed).
pub const COUNT: &str = include_str!("../vectors/count_vectors.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StepVector {
    pub status: TransferStatus,
    pub action: Action,
    /// `None` = refused in this status.
    pub side: Option<Side>,
    pub cap: Option<String>,
    pub next: Option<TransferStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReceiveVector {
    pub qty_sent: f64,
    pub qty_received: f64,
    pub note: Option<String>,
    pub ok: Option<transfer::LineCheck>,
    pub refused: Option<ReceiveRefusal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReplenishVector {
    pub input: Input,
    pub out: Suggestion,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Vectors {
    pub steps: Vec<StepVector>,
    pub receives: Vec<ReceiveVector>,
    pub replenish: Vec<ReplenishVector>,
}

pub fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/inventory_vectors.json")
}

pub fn generate() -> Vectors {
    use Action as A;
    use TransferStatus as S;
    let mut steps = Vec::new();
    for status in [
        S::Requested,
        S::Draft,
        S::Dispatched,
        S::Received,
        S::Cancelled,
    ] {
        for action in [
            A::Edit,
            A::Accept,
            A::Decline,
            A::Dispatch,
            A::Receive,
            A::Cancel,
        ] {
            let s = transfer::step(status, action);
            steps.push(StepVector {
                status,
                action,
                side: s.map(|s| s.side),
                cap: s.map(|s| s.cap.key().to_string()),
                next: s.map(|s| s.next),
            });
        }
    }

    let mut receives = Vec::new();
    for (sent, got) in [
        (10.0, 10.0),
        (10.0, 7.25),
        (10.0, 0.0),
        (10.0, 12.0),
        (0.3, 0.1 + 0.2),
        (1.0, 1.0004),
        (1.0, 1.0006),
        (1.0, -0.001),
        (2.5, 2.4995),
    ] {
        for note in [None, Some("  "), Some("miscounted at dispatch")] {
            let r = transfer::check_receive_line(sent, got, note);
            receives.push(ReceiveVector {
                qty_sent: sent,
                qty_received: got,
                note: note.map(str::to_string),
                ok: r.ok(),
                refused: r.err(),
            });
        }
    }

    let base = Input {
        on_hand: 2.0,
        par_min: 5.0,
        par_max: Some(20.0),
        in_transit: 0.0,
        open_inbound: 0.0,
        warehouse_on_hand: 100.0,
        warehouse_drafted_out: 0.0,
    };
    let inputs = [
        base,
        Input {
            par_max: None,
            ..base
        },
        Input {
            par_max: Some(3.0),
            ..base
        }, // a max under the min reads as the min
        Input {
            on_hand: 5.0,
            ..base
        }, // exactly at par: needs
        Input {
            on_hand: 5.001,
            ..base
        }, // just above: doesn't
        Input {
            on_hand: -4.5,
            ..base
        }, // sold past zero
        Input {
            par_min: 0.0,
            on_hand: -4.5,
            ..base
        }, // no par: never
        Input {
            in_transit: 10.0,
            ..base
        },
        Input {
            in_transit: 10.0,
            open_inbound: 9.0,
            ..base
        },
        Input {
            warehouse_on_hand: 7.5,
            ..base
        },
        Input {
            warehouse_drafted_out: 95.0,
            ..base
        },
        Input {
            warehouse_drafted_out: 120.0,
            ..base
        },
        Input {
            warehouse_on_hand: -2.0,
            ..base
        },
        Input {
            on_hand: 0.1 + 0.2,
            par_min: 0.3,
            par_max: Some(1.2),
            ..base
        },
    ];
    let replenish = inputs
        .into_iter()
        .map(|input| ReplenishVector {
            input,
            out: replenish::suggest(&input),
        })
        .collect();

    Vectors {
        steps,
        receives,
        replenish,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StepForVector {
    pub initiated: Side,
    pub status: TransferStatus,
    pub action: Action,
    /// `None` = refused in this status.
    pub side: Option<Side>,
    pub cap: Option<String>,
    pub next: Option<TransferStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DispatchVector {
    pub planned: f64,
    pub sent: f64,
    pub note: Option<String>,
    pub ok: Option<DispatchLine>,
    pub refused: Option<DispatchRefusal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReceiptVector {
    pub sent: f64,
    pub received_so_far: f64,
    pub now: f64,
    pub note: Option<String>,
    pub ok: Option<transfer::LineCheck>,
    pub refused: Option<ReceiveRefusal>,
}

/// Decimals are strings; `price` is written without trailing zeros.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceVector {
    pub unit_cost: String,
    pub markup_bp: u32,
    pub price: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolutionVector {
    /// received − sent.
    pub difference: f64,
    pub resolution: DifferenceResolution,
    pub charged_to: Option<ChargedTo>,
    pub ok: Option<Outcome>,
    pub refused: Option<ResolveRefusal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransferVectors {
    pub step_for: Vec<StepForVector>,
    pub dispatch: Vec<DispatchVector>,
    pub receipts: Vec<ReceiptVector>,
    pub prices: Vec<PriceVector>,
    pub resolutions: Vec<ResolutionVector>,
}

pub fn transfer_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/transfer_vectors.json")
}

pub fn generate_transfer() -> TransferVectors {
    use Action as A;
    use TransferStatus as S;
    let statuses = [
        S::Requested,
        S::Draft,
        S::Dispatched,
        S::Received,
        S::Cancelled,
    ];
    let mut step_for = Vec::new();
    let mut push = |initiated: Side, status: TransferStatus, action: Action| {
        let s = transfer::step_for(initiated, status, action);
        step_for.push(StepForVector {
            initiated,
            status,
            action,
            side: s.map(|s| s.side),
            cap: s.map(|s| s.cap.key().to_string()),
            next: s.map(|s| s.next),
        });
    };
    for status in statuses {
        for action in [
            A::Edit,
            A::Accept,
            A::Decline,
            A::Dispatch,
            A::Receive,
            A::Cancel,
            A::Close,
            A::Resolve,
        ] {
            push(Side::Source, status, action);
        }
    }
    for status in statuses {
        for action in [A::Close, A::Resolve] {
            push(Side::Destination, status, action);
        }
    }

    let mut dispatch = Vec::new();
    for (planned, sent, note) in [
        (10.0, 10.0, None),
        (10.0, 7.5, None),
        (10.0, 7.5, Some("  ")),
        (10.0, 7.5, Some("truck full")),
        (10.0, 0.0, Some("none left")),
        (10.0, 0.0, None),
        (10.0, 10.5, None),
        (10.0, -1.0, Some("x")),
        (0.3, 0.1 + 0.2, None),
        (1.0, 0.9996, None),
    ] {
        let r = transfer::check_dispatch_line(planned, sent, note);
        dispatch.push(DispatchVector {
            planned,
            sent,
            note: note.map(str::to_string),
            ok: r.ok(),
            refused: r.err(),
        });
    }

    let mut receipts = Vec::new();
    for (sent, so_far, now, note) in [
        (10.0, 0.0, 10.0, None),
        (10.0, 0.0, 4.0, None),
        (10.0, 4.0, 6.0, None),
        (10.0, 4.0, 7.0, None),
        (10.0, 4.0, 7.0, Some("counted twice")),
        (10.0, 4.0, -1.0, None),
        (10.0, 0.0, 0.0, None),
        (10.0, 9.5, 0.5, None),
        (0.3, 0.1, 0.2, None),
        (10.0, 10.0, 0.001, None),
    ] {
        let r = transfer::check_receipt_line(sent, so_far, now, note);
        receipts.push(ReceiptVector {
            sent,
            received_so_far: so_far,
            now,
            note: note.map(str::to_string),
            ok: r.ok(),
            refused: r.err(),
        });
    }

    let prices = [
        ("66.666667", 2000),
        ("100", 0),
        ("100", 1500),
        ("0.5", 1),
        ("0", 5000),
        ("333.333333", 1000),
        ("1.0000005", 0),
        ("-1.0000005", 0),
    ]
    .into_iter()
    .map(|(cost, bp)| PriceVector {
        unit_cost: cost.to_string(),
        markup_bp: bp,
        price: transfer::transfer_price(cost.parse().expect("a literal decimal"), bp)
            .normalize()
            .to_string(),
    })
    .collect();

    use DifferenceResolution as R;
    let mut resolutions = Vec::new();
    for (difference, resolution, charged_to) in [
        (0.0, R::Loss, Some(ChargedTo::Carrier)),
        (0.0004, R::Keep, None),
        (-2.5, R::Loss, Some(ChargedTo::Carrier)),
        (-2.5, R::Loss, None),
        (-2.5, R::Resend, None),
        (-2.5, R::NotSent, None),
        (-2.5, R::SenderCorrection, None),
        (-2.5, R::Keep, None),
        (-0.125, R::NotSent, None),
        (1.25, R::SenderCorrection, None),
        (1.25, R::Keep, None),
        (1.25, R::Loss, Some(ChargedTo::Source)),
        (1.25, R::Loss, None),
        (1.25, R::Resend, None),
        (1.25, R::NotSent, None),
        (-2.5, R::Resend, Some(ChargedTo::Source)),
        (1.25, R::Keep, Some(ChargedTo::Carrier)),
    ] {
        let r = transfer::resolve(difference, resolution, charged_to);
        resolutions.push(ResolutionVector {
            difference,
            resolution,
            charged_to,
            ok: r.ok(),
            refused: r.err(),
        });
    }

    TransferVectors {
        step_for,
        dispatch,
        receipts,
        prices,
        resolutions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_vectors() {
        let generated = generate();
        if std::env::var("MADAR_REGENERATE_INVENTORY_VECTORS").is_ok() {
            std::fs::write(
                fixture_path(),
                serde_json::to_string_pretty(&generated).unwrap() + "\n",
            )
            .unwrap();
            return;
        }
        let expected: Vectors = serde_json::from_str(INVENTORY).unwrap();
        assert_eq!(
            generated.steps, expected.steps,
            "the transfer lifecycle drifted"
        );
        assert_eq!(
            generated.receives, expected.receives,
            "the receive check drifted"
        );
        assert_eq!(
            generated.replenish, expected.replenish,
            "replenishment drifted"
        );
    }

    #[test]
    fn transfer_vectors() {
        let generated = generate_transfer();
        if std::env::var("MADAR_REGENERATE_TRANSFER_VECTORS").is_ok() {
            std::fs::write(
                transfer_fixture_path(),
                serde_json::to_string_pretty(&generated).unwrap() + "\n",
            )
            .unwrap();
            return;
        }
        let expected: TransferVectors = serde_json::from_str(TRANSFER).unwrap();
        assert_eq!(
            generated.step_for, expected.step_for,
            "the transfer swap drifted"
        );
        assert_eq!(
            generated.dispatch, expected.dispatch,
            "the dispatch check drifted"
        );
        assert_eq!(
            generated.receipts, expected.receipts,
            "the receipt check drifted"
        );
        assert_eq!(
            generated.prices, expected.prices,
            "transfer pricing drifted"
        );
        assert_eq!(
            generated.resolutions, expected.resolutions,
            "difference resolution drifted"
        );
    }
}
