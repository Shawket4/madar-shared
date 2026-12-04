//! The speed report: how long customers waited, from the start of the wait
//! (paid, fired, accepted) to the hand over.
//!
//! What counts:
//!
//! - **Timed** units are those HANDED OVER. Their time is `done_at -
//!   started_at`, in whole seconds (rounded down). The figures are the count,
//!   the average (rounded down), the median and the 90th percentile (both
//!   nearest-rank: the value at position `ceil(p * n)` of the sorted times).
//! - **Late** counts the timed units that took longer than their branch's
//!   threshold ([`crate::late`]).
//! - **Closed at till close** is counted on its own. Those units were never
//!   handed over, so they have no time and are not in the average.
//! - **Still open** units are counted on their own and have no time yet.
//! - **Cancelled** units (voided, fully refunded) are left out of everything.
//!
//! Three groupings of the same rows: by branch, by the hour the wait STARTED
//! (0 to 23 on the branch's own clock, the one zone rule), and by the person
//! who handed over. Units nobody handed over (closed at till close, still
//! open) belong to no person, so the by-person lines count timed units only.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::flow::{Kind, Step};
use crate::late;

/// One unit, as the report needs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Row {
    pub branch_id: String,
    pub kind: Kind,
    pub step: Step,
    pub started_at: i64,
    pub ready_at: Option<i64>,
    pub done_at: Option<i64>,
    pub done_by: Option<String>,
}

/// What the report needs to know of a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Branch {
    pub branch_id: String,
    /// The branch's late threshold; `None` is the default.
    pub late_after_minutes: Option<i32>,
    /// The branch's effective zone (an IANA name); `None` or an unknown name
    /// is the default zone.
    pub zone: Option<String>,
}

/// The figures of one group of units.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Figures {
    /// Units handed over: the ones the times are of.
    pub handed_over: u32,
    /// Average seconds from start to hand over; `None` with nothing timed.
    pub avg_seconds: Option<i64>,
    pub median_seconds: Option<i64>,
    pub p90_seconds: Option<i64>,
    /// Average seconds from start to the kitchen's "ready", over the timed
    /// units that had one; `None` where nothing set ready.
    pub avg_ready_seconds: Option<i64>,
    /// Timed units that took longer than the branch's threshold.
    pub late: u32,
    /// Units still open when the last till closed. Not timed.
    pub closed_at_till_close: u32,
    /// Units still in the queue. Not timed.
    pub open: u32,
}

/// One line of a grouping.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct Group {
    /// A branch id, or a user id (`None`: handed over by nobody recorded).
    pub key: Option<String>,
    pub figures: Figures,
}

/// One hour of the day (0 to 23, the branch's own clock).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct HourGroup {
    pub hour: u32,
    pub figures: Figures,
}

/// One kind of unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct KindGroup {
    pub kind: Kind,
    pub figures: Figures,
}

/// The whole report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct Report {
    pub total: Figures,
    /// One line per branch that has a unit, in branch id order.
    pub by_branch: Vec<Group>,
    /// One line per hour that has a unit, earliest first.
    pub by_hour: Vec<HourGroup>,
    /// One line per person who handed something over, most units first (then
    /// by id; nobody recorded comes last).
    pub by_person: Vec<Group>,
    /// One line per kind that has a unit: counter, round, online.
    pub by_kind: Vec<KindGroup>,
}

#[derive(Default)]
struct Acc {
    seconds: Vec<i64>,
    ready_seconds: Vec<i64>,
    late: u32,
    closed: u32,
    open: u32,
}

impl Acc {
    fn add(&mut self, row: &Row, setting: Option<i32>) {
        match row.step {
            Step::HandedOver => {
                let took_ms = late::waited_ms(row.started_at, row.done_at, row.started_at);
                self.seconds.push(took_ms / 1000);
                if late::is_over(took_ms, setting) {
                    self.late += 1;
                }
                if let Some(ready) = row.ready_at {
                    self.ready_seconds
                        .push(late::waited_ms(row.started_at, Some(ready), ready) / 1000);
                }
            }
            Step::ClosedAtTillClose => self.closed += 1,
            Step::Preparing | Step::Ready => self.open += 1,
            Step::Cancelled => {}
        }
    }

    fn is_empty(&self) -> bool {
        self.seconds.is_empty() && self.closed == 0 && self.open == 0
    }

    fn figures(mut self) -> Figures {
        self.seconds.sort_unstable();
        let n = self.seconds.len();
        Figures {
            handed_over: count(n),
            avg_seconds: average(&self.seconds),
            median_seconds: nearest_rank(&self.seconds, 50),
            p90_seconds: nearest_rank(&self.seconds, 90),
            avg_ready_seconds: average(&self.ready_seconds),
            late: self.late,
            closed_at_till_close: self.closed,
            open: self.open,
        }
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn average(xs: &[i64]) -> Option<i64> {
    let n = i64::try_from(xs.len()).ok().filter(|n| *n > 0)?;
    Some(xs.iter().sum::<i64>() / n)
}

/// The nearest-rank percentile of SORTED values: the one at position
/// `ceil(percent / 100 * n)`, counting from 1.
fn nearest_rank(sorted: &[i64], percent: usize) -> Option<i64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let rank = (percent * n).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// The hour (0 to 23) an instant falls in on a branch's clock.
#[must_use]
pub fn hour_of(zone: Option<&str>, at: i64) -> u32 {
    let tz = madar_time::zone_or_default(zone).tz;
    let at: DateTime<Utc> = DateTime::from_timestamp_millis(at).unwrap_or_default();
    madar_time::minutes_of_day(tz, at) / 60
}

/// The speed report over `rows`. `branches` gives each branch's threshold and
/// zone; a row whose branch is not listed uses the defaults.
#[must_use]
pub fn report(rows: &[Row], branches: &[Branch]) -> Report {
    let rules: BTreeMap<&str, &Branch> =
        branches.iter().map(|b| (b.branch_id.as_str(), b)).collect();
    let mut total = Acc::default();
    let mut by_branch: BTreeMap<&str, Acc> = BTreeMap::new();
    let mut by_hour: BTreeMap<u32, Acc> = BTreeMap::new();
    let mut by_person: BTreeMap<Option<&str>, Acc> = BTreeMap::new();
    let mut by_kind: BTreeMap<Kind, Acc> = BTreeMap::new();
    for row in rows {
        if row.step == Step::Cancelled {
            continue;
        }
        let rule = rules.get(row.branch_id.as_str());
        let setting = rule.and_then(|b| b.late_after_minutes);
        let zone = rule.and_then(|b| b.zone.as_deref());
        total.add(row, setting);
        by_branch
            .entry(row.branch_id.as_str())
            .or_default()
            .add(row, setting);
        by_hour
            .entry(hour_of(zone, row.started_at))
            .or_default()
            .add(row, setting);
        by_kind.entry(row.kind).or_default().add(row, setting);
        if row.step == Step::HandedOver {
            by_person
                .entry(row.done_by.as_deref())
                .or_default()
                .add(row, setting);
        }
    }
    let mut people: Vec<Group> = by_person
        .into_iter()
        .map(|(key, acc)| Group {
            key: key.map(str::to_owned),
            figures: acc.figures(),
        })
        .collect();
    // Most units first; then by id, with "nobody recorded" last.
    people.sort_by(|a, b| {
        b.figures
            .handed_over
            .cmp(&a.figures.handed_over)
            .then_with(|| a.key.is_none().cmp(&b.key.is_none()))
            .then_with(|| a.key.cmp(&b.key))
    });
    Report {
        total: total.figures(),
        by_branch: by_branch
            .into_iter()
            .filter(|(_, acc)| !acc.is_empty())
            .map(|(key, acc)| Group {
                key: Some(key.to_owned()),
                figures: acc.figures(),
            })
            .collect(),
        by_hour: by_hour
            .into_iter()
            .map(|(hour, acc)| HourGroup {
                hour,
                figures: acc.figures(),
            })
            .collect(),
        by_person: people,
        by_kind: by_kind
            .into_iter()
            .map(|(kind, acc)| KindGroup {
                kind,
                figures: acc.figures(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(step: Step, started: i64, done: Option<i64>, by: Option<&str>) -> Row {
        Row {
            branch_id: "b1".into(),
            kind: Kind::Counter,
            step,
            started_at: started,
            ready_at: None,
            done_at: done,
            done_by: by.map(str::to_owned),
        }
    }

    #[test]
    fn nearest_rank_is_the_value_at_ceil_p_n() {
        let xs = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        assert_eq!(nearest_rank(&xs, 50), Some(50));
        assert_eq!(nearest_rank(&xs, 90), Some(90));
        assert_eq!(nearest_rank(&[7], 90), Some(7));
        assert_eq!(nearest_rank(&[1, 2, 3], 50), Some(2));
        assert_eq!(nearest_rank(&[1, 2, 3], 90), Some(3));
        assert_eq!(nearest_rank(&[], 50), None);
    }

    #[test]
    fn cancelled_units_are_left_out_of_everything() {
        let r = report(&[row(Step::Cancelled, 0, Some(60_000), Some("u1"))], &[]);
        assert_eq!(r.total, Figures::default());
        assert!(r.by_branch.is_empty() && r.by_hour.is_empty() && r.by_person.is_empty());
    }

    #[test]
    fn closed_at_till_close_is_counted_but_not_timed() {
        let r = report(
            &[
                row(Step::HandedOver, 0, Some(120_000), Some("u1")),
                row(Step::ClosedAtTillClose, 0, Some(9_000_000), None),
                row(Step::Preparing, 0, None, None),
            ],
            &[],
        );
        assert_eq!(r.total.handed_over, 1);
        assert_eq!(r.total.avg_seconds, Some(120));
        assert_eq!(r.total.closed_at_till_close, 1);
        assert_eq!(r.total.open, 1);
        assert_eq!(r.total.late, 0);
        assert_eq!(r.by_person.len(), 1);
    }

    #[test]
    fn the_hour_is_the_branchs_own() {
        // 2026-12-04 10:30 UTC is 12:30 in Cairo and 13:30 in Riyadh.
        let at = 1_796_380_200_000;
        assert_eq!(hour_of(None, at), 12);
        assert_eq!(hour_of(Some("Asia/Riyadh"), at), 13);
        assert_eq!(hour_of(Some("not/a_zone"), at), 12);
    }
}
