//! The vector files this crate is pinned by, as bytes, for consumer tests that
//! pin their own code (the backend's SQL loads, the core's projection, the
//! dashboards' wasm and bridge calls) to the same files. The `expected` values
//! are hand-computed, never produced by the code under test.

/// [`crate::flow::fold`]: events in, state and applied events out.
pub const FLOW: &str = include_str!("../vectors/flow_vectors.json");
/// [`crate::map::from_online`]: an online order read as a flow unit.
pub const ONLINE: &str = include_str!("../vectors/online_vectors.json");
/// [`crate::late::is_late`] and [`crate::late::waited_ms`].
pub const LATE: &str = include_str!("../vectors/late_vectors.json");
/// [`crate::speed::report`].
pub const SPEED: &str = include_str!("../vectors/speed_vectors.json");

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use crate::flow::{fold, Event, State};
    use crate::map::{from_online, OnlineOrder, OnlineView};
    use crate::speed::{report, Branch, Report, Row};
    use crate::{late, vectors};

    #[derive(Deserialize)]
    struct File<T> {
        cases: Vec<T>,
    }

    #[derive(Deserialize)]
    struct FlowCase {
        name: String,
        started_at: i64,
        events: Vec<Event>,
        expected: State,
        applied: Vec<String>,
    }

    #[test]
    fn flow_vectors() {
        let f: File<FlowCase> = serde_json::from_str(vectors::FLOW).unwrap();
        assert!(f.cases.len() >= 20);
        for c in f.cases {
            let got = fold(c.started_at, &c.events);
            assert_eq!(got.state, c.expected, "{}", c.name);
            let applied: Vec<String> = got
                .history
                .iter()
                .filter(|e| e.applied)
                .map(|e| e.event.id.clone())
                .collect();
            assert_eq!(applied, c.applied, "{}: applied", c.name);
            // Any arrival order: reversed folds the same.
            let mut reversed = c.events.clone();
            reversed.reverse();
            assert_eq!(
                fold(c.started_at, &reversed).state,
                c.expected,
                "{}: reversed",
                c.name
            );
        }
    }

    #[derive(Deserialize)]
    struct OnlineCase {
        name: String,
        order: OnlineOrder,
        expected: Option<OnlineView>,
    }

    #[test]
    fn online_vectors() {
        let f: File<OnlineCase> = serde_json::from_str(vectors::ONLINE).unwrap();
        assert!(f.cases.len() >= 10);
        for c in f.cases {
            assert_eq!(from_online(&c.order), c.expected, "{}", c.name);
        }
    }

    #[derive(Deserialize)]
    struct LateCase {
        name: String,
        state: State,
        now: i64,
        setting: Option<i32>,
        late: bool,
        waited_ms: i64,
    }

    #[test]
    fn late_vectors() {
        let f: File<LateCase> = serde_json::from_str(vectors::LATE).unwrap();
        assert!(f.cases.len() >= 10);
        for c in f.cases {
            assert_eq!(
                late::is_late(&c.state, c.now, c.setting),
                c.late,
                "{}",
                c.name
            );
            assert_eq!(
                late::waited_ms(c.state.started_at, c.state.done_at, c.now),
                c.waited_ms,
                "{}: waited",
                c.name
            );
        }
    }

    #[derive(Deserialize)]
    struct SpeedCase {
        name: String,
        rows: Vec<Row>,
        branches: Vec<Branch>,
        expected: Report,
    }

    #[test]
    fn speed_vectors() {
        let f: File<SpeedCase> = serde_json::from_str(vectors::SPEED).unwrap();
        assert!(f.cases.len() >= 4);
        for c in f.cases {
            assert_eq!(report(&c.rows, &c.branches), c.expected, "{}", c.name);
            // The report does not depend on the order of the rows.
            let mut reversed = c.rows.clone();
            reversed.reverse();
            assert_eq!(
                report(&reversed, &c.branches),
                c.expected,
                "{}: reversed",
                c.name
            );
        }
    }
}
