//! A supplier statement's running balance, and the due schedule's groups.
//!
//! The balance is what we owe the supplier: a bill or positive opening is a
//! CREDIT (it raises the balance), a payment, debit note or negative opening
//! a DEBIT (it lowers it). `balance = previous + credit - debit`. The server
//! passes the movements in its own order (date, then posted time, then ref);
//! this module never re-sorts, it only folds.

use madar_time::{week_start, Date, Duration};
use serde::{Deserialize, Serialize};

use crate::api::DueGroup;

/// One statement movement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementMovement {
    /// Opaque: the server's handle to tie a line back to its document.
    pub key: String,
    #[serde(with = "madar_time::ser::date")]
    pub date: Date,
    pub debit: i64,
    pub credit: i64,
}

/// The figures of a statement for `from..=to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementFigures {
    /// What we owed the day before `from`: credits less debits before it.
    pub opening: i64,
    /// `(index into the input, balance after it)` for each movement in
    /// `from..=to`, in input order.
    pub lines: Vec<(usize, i64)>,
    pub total_debit: i64,
    pub total_credit: i64,
    /// `opening + total_credit - total_debit` (the last line's balance).
    pub closing: i64,
}

/// Folds `movements` (already in the server's order) into a statement:
/// movements before `from` into the opening balance, those in `from..=to`
/// into running-balance lines, those after `to` ignored. Sums saturate.
pub fn statement(from: Date, to: Date, movements: &[StatementMovement]) -> StatementFigures {
    let mut opening = 0_i64;
    let mut balance = 0_i64;
    let mut started = false;
    let mut lines = Vec::new();
    let mut total_debit = 0_i64;
    let mut total_credit = 0_i64;
    for (index, m) in movements.iter().enumerate() {
        if m.date < from {
            opening = opening.saturating_add(m.credit).saturating_sub(m.debit);
            continue;
        }
        if m.date > to {
            continue;
        }
        if !started {
            balance = opening;
            started = true;
        }
        balance = balance.saturating_add(m.credit).saturating_sub(m.debit);
        total_debit = total_debit.saturating_add(m.debit);
        total_credit = total_credit.saturating_add(m.credit);
        lines.push((index, balance));
    }
    StatementFigures {
        opening,
        lines,
        total_debit,
        total_credit,
        closing: opening
            .saturating_add(total_credit)
            .saturating_sub(total_debit),
    }
}

/// The due-schedule group of an installment due on `due_date`. Weeks start
/// SATURDAY (`madar_time::week_start`): overdue before `today`; this week up
/// to the end of today's week; next week up to a week after that; else later.
pub fn due_groups(today: Date, due_date: Date) -> DueGroup {
    if due_date < today {
        return DueGroup::Overdue;
    }
    let this_week_end = week_start(today) + Duration::days(6);
    if due_date <= this_week_end {
        DueGroup::ThisWeek
    } else if due_date <= this_week_end + Duration::days(7) {
        DueGroup::NextWeek
    } else {
        DueGroup::Later
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use madar_time::Month::{December, January};

    fn mv(day: u8, debit: i64, credit: i64) -> StatementMovement {
        StatementMovement {
            key: format!("{day}"),
            date: Date::from_calendar_date(2026, December, day).expect("a real date"),
            debit,
            credit,
        }
    }

    fn d(y: i32, m: madar_time::Month, day: u8) -> Date {
        Date::from_calendar_date(y, m, day).expect("a real date")
    }

    #[test]
    fn opening_folds_and_lines_run() {
        let ms = [mv(1, 0, 500), mv(5, 200, 0), mv(9, 0, 1000), mv(30, 50, 0)];
        let s = statement(d(2026, December, 5), d(2026, December, 20), &ms);
        assert_eq!(s.opening, 500);
        assert_eq!(s.lines, vec![(1, 300), (2, 1300)]);
        assert_eq!(s.total_debit, 200);
        assert_eq!(s.total_credit, 1000);
        assert_eq!(s.closing, 1300);
    }

    #[test]
    fn empty_period_closes_at_opening() {
        let ms = [mv(1, 0, 500)];
        let s = statement(d(2026, December, 5), d(2026, December, 20), &ms);
        assert_eq!(s.opening, 500);
        assert!(s.lines.is_empty());
        assert_eq!(s.closing, 500);
    }

    #[test]
    fn weeks_start_on_saturday() {
        let today = d(2026, December, 20);
        assert_eq!(due_groups(today, d(2026, December, 18)), DueGroup::Overdue);
        assert_eq!(due_groups(today, today), DueGroup::ThisWeek);
        assert_eq!(due_groups(today, d(2026, December, 25)), DueGroup::ThisWeek);
        assert_eq!(due_groups(today, d(2026, December, 26)), DueGroup::NextWeek);
        assert_eq!(due_groups(today, d(2027, January, 1)), DueGroup::NextWeek);
        assert_eq!(due_groups(today, d(2027, January, 2)), DueGroup::Later);
    }
}
