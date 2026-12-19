//! Payment terms: a total and a document date become the bill's frozen
//! installments.
//!
//! A percent line takes `round_half_away(total × bp, 10000)`, a fixed line its
//! amount; each line takes at most what is left, and THE LAST LINE ALWAYS
//! TAKES THE REMAINDER (whatever its own value), so the installments sum to the
//! total exactly. Zero-amount installments are dropped (at least one is always
//! kept) and the rest are numbered 1.. in order. The bill's due date is the
//! latest installment's date ([`due_date_of`]).

use madar_money::alloc::round_half_away;
use madar_time::{Date, Duration, Month};
use serde::{Deserialize, Serialize};

use crate::api::{DueMode, TermLineKind};
use crate::error::PayablesError;

/// One payment-term line, as the math needs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermLineSpec {
    pub kind: TermLineKind,
    /// Basis points of the total (a `percent` line).
    pub percent_bp: Option<i32>,
    /// Piastres (a `fixed` line).
    pub amount: Option<i64>,
    pub due_mode: DueMode,
    /// The days of `days_after` / `end_of_month_plus`.
    pub days: i32,
    /// The day of `day_of_next_month`.
    pub day_of_month: Option<i32>,
}

/// One installment to freeze on a posted bill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallmentPlan {
    /// 1.. in order.
    pub seq: i32,
    #[serde(with = "madar_time::ser::date")]
    pub due_date: Date,
    pub amount: i64,
}

/// The date one line falls due for a document dated `doc_date`.
pub fn due_date(
    doc_date: Date,
    mode: DueMode,
    days: i32,
    day_of_month: Option<i32>,
) -> Result<Date, PayablesError> {
    match mode {
        DueMode::DaysAfter => add_days(doc_date, days),
        DueMode::EndOfMonthPlus => add_days(end_of_month(doc_date), days),
        DueMode::DayOfNextMonth => {
            let day = day_of_month
                .filter(|d| (1..=31).contains(d))
                .ok_or_else(|| {
                    PayablesError::BadTerm("day_of_next_month needs a day_of_month 1-31".into())
                })?;
            let next = madar_time::add_months(doc_date, 1).ok_or(PayablesError::Overflow)?;
            let day = u8::try_from(day)
                .expect("checked 1..=31 above")
                .min(next.month().length(next.year()));
            Date::from_calendar_date(next.year(), next.month(), day)
                .map_err(|_| PayablesError::Overflow)
        }
    }
}

fn add_days(date: Date, days: i32) -> Result<Date, PayablesError> {
    date.checked_add(Duration::days(i64::from(days)))
        .ok_or(PayablesError::Overflow)
}

/// The last day of `date`'s month.
pub fn end_of_month(date: Date) -> Date {
    let month: Month = date.month();
    // The month's own length is always a valid day of it.
    Date::from_calendar_date(date.year(), month, month.length(date.year())).unwrap_or(date)
}

/// The installments of a bill of `total` piastres dated `doc_date`.
///
/// With no `lines` (no term) the whole total is one installment due on
/// `fallback_due` (else `doc_date`). A total of 0 is one installment of 0.
/// A negative total is refused: a negative opening is on account, not a bill.
pub fn installments(
    total: i64,
    doc_date: Date,
    lines: &[TermLineSpec],
    fallback_due: Option<Date>,
) -> Result<Vec<InstallmentPlan>, PayablesError> {
    if total < 0 {
        return Err(PayablesError::BadTerm(
            "a negative total has no installments".into(),
        ));
    }
    if lines.is_empty() {
        return Ok(vec![InstallmentPlan {
            seq: 1,
            due_date: fallback_due.unwrap_or(doc_date),
            amount: total,
        }]);
    }
    let mut plans: Vec<InstallmentPlan> = Vec::with_capacity(lines.len());
    let mut first_due = None;
    let mut left = total;
    for (i, line) in lines.iter().enumerate() {
        let due = due_date(doc_date, line.due_mode, line.days, line.day_of_month)?;
        first_due.get_or_insert(due);
        let wanted = if i + 1 == lines.len() {
            left
        } else {
            match line.kind {
                TermLineKind::Percent => {
                    let bp = line.percent_bp.ok_or_else(|| {
                        PayablesError::BadTerm("a percent line needs percent_bp".into())
                    })?;
                    let share = round_half_away(i128::from(total) * i128::from(bp), 10_000);
                    i64::try_from(share).map_err(|_| PayablesError::Overflow)?
                }
                TermLineKind::Fixed => line
                    .amount
                    .ok_or_else(|| PayablesError::BadTerm("a fixed line needs an amount".into()))?,
            }
        };
        let amount = wanted.clamp(0, left);
        left -= amount;
        if amount > 0 {
            plans.push(InstallmentPlan {
                seq: 0,
                due_date: due,
                amount,
            });
        }
    }
    if plans.is_empty() {
        plans.push(InstallmentPlan {
            seq: 0,
            due_date: first_due.unwrap_or(doc_date),
            amount: 0,
        });
    }
    for (i, plan) in plans.iter_mut().enumerate() {
        plan.seq = i32::try_from(i + 1).expect("a term has a handful of lines");
    }
    Ok(plans)
}

/// The bill's due date: the latest installment's.
pub fn due_date_of(plans: &[InstallmentPlan]) -> Option<Date> {
    plans.iter().map(|p| p.due_date).max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use madar_time::Month::{December, February, January};

    fn d(y: i32, m: Month, day: u8) -> Date {
        Date::from_calendar_date(y, m, day).expect("a real date")
    }

    fn days(days: i32, bp: i32) -> TermLineSpec {
        TermLineSpec {
            kind: TermLineKind::Percent,
            percent_bp: Some(bp),
            amount: None,
            due_mode: DueMode::DaysAfter,
            days,
            day_of_month: None,
        }
    }

    #[test]
    fn half_in_30_rest_in_60() {
        let lines = [days(30, 5000), days(60, 0)];
        let got = installments(1_200_000, d(2026, December, 3), &lines, None).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].due_date, d(2027, January, 2));
        assert_eq!(got[0].amount, 600_000);
        assert_eq!(got[1].due_date, d(2027, February, 1));
        assert_eq!(got[1].amount, 600_000);
        assert_eq!(due_date_of(&got), Some(d(2027, February, 1)));
    }

    #[test]
    fn last_line_takes_the_remainder() {
        let lines = [days(0, 3333), days(10, 3333), days(20, 1)];
        let got = installments(10_000, d(2026, December, 1), &lines, None).unwrap();
        let amounts: Vec<i64> = got.iter().map(|p| p.amount).collect();
        assert_eq!(amounts, vec![3333, 3333, 3334]);
    }

    #[test]
    fn no_term_is_one_installment() {
        let got = installments(500, d(2026, December, 1), &[], None).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].due_date, d(2026, December, 1));
        let got = installments(500, d(2026, December, 1), &[], Some(d(2026, December, 9))).unwrap();
        assert_eq!(got[0].due_date, d(2026, December, 9));
    }

    #[test]
    fn zero_total_is_one_zero_installment() {
        let lines = [days(30, 5000), days(60, 5000)];
        let got = installments(0, d(2026, December, 3), &lines, None).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].amount, 0);
        assert_eq!(got[0].seq, 1);
    }

    #[test]
    fn negative_total_is_refused() {
        assert!(installments(-1, d(2026, December, 3), &[], None).is_err());
    }

    #[test]
    fn month_modes() {
        let eom = due_date(d(2026, December, 17), DueMode::EndOfMonthPlus, 10, None).unwrap();
        assert_eq!(eom, d(2027, January, 10));
        let dom = due_date(d(2027, January, 15), DueMode::DayOfNextMonth, 0, Some(31)).unwrap();
        assert_eq!(dom, d(2027, February, 28));
        assert!(due_date(d(2027, January, 15), DueMode::DayOfNextMonth, 0, None).is_err());
    }
}
