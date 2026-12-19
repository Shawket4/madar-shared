//! Setting paid money against open installments: a bill's pay state, the
//! automatic oldest-due-first allocation and the check of a manual one.

use madar_time::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::PayState;

/// How settled a posted bill is: `residual = total - allocated`; nothing left
/// (or less) = paid, so a bill of 0 reads paid; else nothing allocated = not
/// paid; else partial.
pub fn pay_state(total: i64, allocated: i64) -> PayState {
    let residual = total.saturating_sub(allocated);
    if residual <= 0 {
        PayState::Paid
    } else if residual == total {
        PayState::NotPaid
    } else {
        PayState::Partial
    }
}

/// An installment that can still take money.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenInstallment {
    pub id: Uuid,
    #[serde(with = "madar_time::ser::date")]
    pub due_date: Date,
    /// The bill's date (the second sort key).
    #[serde(with = "madar_time::ser::date")]
    pub doc_date: Date,
    pub seq: i32,
    /// What it can still take (piastres); 0 or less = closed.
    pub residual: i64,
}

/// Oldest due first: `(due_date, doc_date, seq, id)`, skipping closed
/// installments. Returns what goes to each installment (never more than its
/// residual, never zero) and what is left on account.
pub fn auto(amount: i64, open: &[OpenInstallment]) -> (Vec<(Uuid, i64)>, i64) {
    let mut left = amount.max(0);
    let mut order: Vec<&OpenInstallment> = open.iter().filter(|o| o.residual > 0).collect();
    order.sort_by_key(|o| (o.due_date, o.doc_date, o.seq, o.id));
    let mut out = Vec::new();
    for inst in order {
        if left == 0 {
            break;
        }
        let take = left.min(inst.residual);
        out.push((inst.id, take));
        left -= take;
    }
    (out, left)
}

/// Why a manual allocation is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "refusal", rename_all = "snake_case")]
pub enum AllocationRefusal {
    /// More than the installment can still take (`ALLOCATION_TOO_LARGE`).
    TooLarge {
        installment_id: Uuid,
        available: i64,
    },
    /// The installment is unknown, closed or belongs elsewhere
    /// (`ALLOCATION_NOT_OPEN`).
    NotOpen { installment_id: Uuid },
    /// The asks add up to more than the payment or credit.
    OverAmount,
    /// An ask of 0 or less.
    NotPositive { installment_id: Uuid },
}

/// Checks a manual allocation of `asks` (installment, amount) out of `amount`.
/// Asks on the same installment add up. Checked in order: each ask is
/// positive, open and within the residual; then the total within `amount`.
pub fn check_manual(
    amount: i64,
    asks: &[(Uuid, i64)],
    open: &[OpenInstallment],
) -> Result<(), AllocationRefusal> {
    let mut asked: Vec<(Uuid, i64)> = Vec::new();
    let mut total: i64 = 0;
    for &(id, ask) in asks {
        if ask <= 0 {
            return Err(AllocationRefusal::NotPositive { installment_id: id });
        }
        let Some(inst) = open.iter().find(|o| o.id == id && o.residual > 0) else {
            return Err(AllocationRefusal::NotOpen { installment_id: id });
        };
        let so_far = match asked.iter_mut().find(|(i, _)| *i == id) {
            Some((_, sum)) => {
                *sum = sum.saturating_add(ask);
                *sum
            }
            None => {
                asked.push((id, ask));
                ask
            }
        };
        if so_far > inst.residual {
            return Err(AllocationRefusal::TooLarge {
                installment_id: id,
                available: inst.residual,
            });
        }
        total = total.saturating_add(ask);
    }
    if total > amount {
        return Err(AllocationRefusal::OverAmount);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use madar_time::Month::{December, January};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn inst(n: u128, due: Date, residual: i64) -> OpenInstallment {
        OpenInstallment {
            id: id(n),
            due_date: due,
            doc_date: due,
            seq: 1,
            residual,
        }
    }

    fn d(y: i32, m: madar_time::Month, day: u8) -> Date {
        Date::from_calendar_date(y, m, day).expect("a real date")
    }

    #[test]
    fn pay_states() {
        assert_eq!(pay_state(1000, 0), PayState::NotPaid);
        assert_eq!(pay_state(1000, 400), PayState::Partial);
        assert_eq!(pay_state(1000, 1000), PayState::Paid);
        assert_eq!(pay_state(1000, 1200), PayState::Paid);
        assert_eq!(pay_state(0, 0), PayState::Paid);
    }

    #[test]
    fn oldest_due_first_and_the_rest_on_account() {
        let open = [
            inst(2, d(2027, January, 1), 2_156_000),
            inst(1, d(2026, December, 18), 1_350_000),
            inst(3, d(2026, December, 1), 0),
        ];
        let (got, left) = auto(1_000_000, &open);
        assert_eq!(got, vec![(id(1), 1_000_000)]);
        assert_eq!(left, 0);
        let (got, left) = auto(10_000_000, &open);
        assert_eq!(got, vec![(id(1), 1_350_000), (id(2), 2_156_000)]);
        assert_eq!(left, 6_494_000);
    }

    #[test]
    fn manual_checks() {
        let open = [inst(1, d(2026, December, 18), 1000)];
        assert_eq!(check_manual(1000, &[(id(1), 1000)], &open), Ok(()));
        assert_eq!(
            check_manual(5000, &[(id(1), 1001)], &open),
            Err(AllocationRefusal::TooLarge {
                installment_id: id(1),
                available: 1000
            })
        );
        assert_eq!(
            check_manual(5000, &[(id(1), 600), (id(1), 600)], &open),
            Err(AllocationRefusal::TooLarge {
                installment_id: id(1),
                available: 1000
            })
        );
        assert_eq!(
            check_manual(5000, &[(id(9), 1)], &open),
            Err(AllocationRefusal::NotOpen {
                installment_id: id(9)
            })
        );
        assert_eq!(
            check_manual(500, &[(id(1), 600)], &open),
            Err(AllocationRefusal::OverAmount)
        );
        assert_eq!(
            check_manual(500, &[(id(1), 0)], &open),
            Err(AllocationRefusal::NotPositive {
                installment_id: id(1)
            })
        );
    }
}
