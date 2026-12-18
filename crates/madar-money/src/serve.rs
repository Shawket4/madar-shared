//! Who's serving, split across the items of one sale.
//!
//! A branch can ask who is serving right before payment
//! (`branches.pick_teller_at_checkout`). One tap credits the whole sale to one
//! person (`orders.sold_by`). This module is the rule for the other case: some
//! units of some lines served by one person, others by another (owner,
//! 2026-12-04).
//!
//! Attribution only. Nothing here decides whether a sale is taken: the till
//! holds the tender until a split is whole ([`check`]), and the server keeps
//! what is valid of a split it is sent and falls back to the order's one
//! person for the rest ([`repair`]), because a refusal would dead-letter an
//! offline sale over a label.
//!
//! The rule, in order:
//!
//! 1. **A line's units.** Each line names people and how many of its units
//!    each served. The units of a whole split add up to the line's quantity.
//! 2. **A person's items** ([`people`]). A line's value (what it adds to the
//!    subtotal) goes to its people by their units ([`crate::alloc::split`],
//!    people in id order), so the line's value is given out exactly. A
//!    person's value is the sum over the lines.
//! 3. **The order's figures** ([`shares`]). The subtotal, the discount, the
//!    tax, the service charge, the delivery fee and the total are each given
//!    out over the people by their value (the same allocator, people in id
//!    order). Every figure adds up to the order's, to the piastre. When no
//!    line is worth anything the units are the weights.
//! 4. **The tip.** Pre-filled by the same weights ([`tip_prefill`]); the till
//!    may state other amounts, which stand when they name only people of the
//!    split and add up to the tip ([`tips_add_up`]).
//! 5. **The lead** ([`lead`]): the person with the largest value, then the
//!    most units, then the lowest id. It is what `orders.sold_by` holds for a
//!    split sale, so everything that reads one person still has one.
//! 6. **A refund** ([`refunded`]) is charged to the people by their share of
//!    the total, cumulatively, so the people's refunds add up to the money
//!    returned.
//!
//! The remainder rule is the allocator's: cumulative pro-rata, half away from
//! zero, people in ascending id order. Ids are compared as the strings given:
//! both sides pass lowercase hyphenated UUIDs.
//!
//! Pinned by `vectors/serve_vectors.json` (hand-computed).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Minor units (piastres).
pub use crate::Minor;

/// Units of one line served by one person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Served {
    pub person: String,
    pub units: i64,
}

/// One line of the sale, as the split sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// The line's units (a combo line: how many combos).
    pub quantity: i64,
    /// What the line adds to the subtotal, modifiers in, comps and rewards out.
    pub value: Minor,
    #[serde(default)]
    pub served_by: Vec<Served>,
}

impl Line {
    /// Units given to someone (a share below one unit counts as none).
    pub fn assigned(&self) -> i64 {
        self.served_by.iter().map(|s| s.units.max(0)).sum()
    }
    /// Units still without a person; 0 when the line is whole or over.
    pub fn unassigned(&self) -> i64 {
        (self.quantity.max(0) - self.assigned()).max(0)
    }
}

/// Why a split is not whole. `line` is the line's position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fault", rename_all = "snake_case")]
pub enum Fault {
    /// A share of less than one unit.
    Units { line: usize },
    /// The same person twice on one line.
    Twice { line: usize },
    /// More units given out than the line has.
    Over { line: usize },
    /// Units still without a person.
    Under { line: usize },
}

/// The strict check, the till's: every unit of every line has a person. The
/// first fault, in line order.
pub fn check(lines: &[Line]) -> Result<(), Fault> {
    for (i, l) in lines.iter().enumerate() {
        if l.served_by.iter().any(|s| s.units < 1) {
            return Err(Fault::Units { line: i });
        }
        let mut seen: Vec<&str> = l.served_by.iter().map(|s| s.person.as_str()).collect();
        seen.sort_unstable();
        if seen.windows(2).any(|w| w[0] == w[1]) {
            return Err(Fault::Twice { line: i });
        }
        let given = l.assigned();
        let quantity = l.quantity.max(0);
        if given > quantity {
            return Err(Fault::Over { line: i });
        }
        if given < quantity {
            return Err(Fault::Under { line: i });
        }
    }
    Ok(())
}

/// Every unit of every line has a person.
pub fn whole(lines: &[Line]) -> bool {
    check(lines).is_ok()
}

/// A line's shares in id order, one per person, shares below one unit dropped.
fn tidy(served_by: &[Served]) -> Vec<Served> {
    let mut by: BTreeMap<&str, i64> = BTreeMap::new();
    for s in served_by.iter().filter(|s| s.units >= 1) {
        *by.entry(s.person.as_str()).or_insert(0) += s.units;
    }
    by.into_iter()
        .map(|(person, units)| Served {
            person: person.to_string(),
            units,
        })
        .collect()
}

/// What [`repair`] made of a split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repaired {
    /// The lines, every unit with a person, each line's shares in id order.
    pub lines: Vec<Line>,
    /// Something was dropped, merged or filled in: worth a warning.
    pub changed: bool,
}

/// The lenient reading, the server's: keep what is valid and give the rest to
/// the order's one person.
///
/// - A share of less than one unit, or of a person `allowed` refuses, is
///   dropped.
/// - The same person twice on a line is one share.
/// - Units left without a person go to `fallback` (the order-level person).
///   With no fallback the split cannot be made whole: `None`.
/// - A line given more units than it has cannot be read: `None`.
///
/// `None` means "no split": the sale is credited as a sale without one.
pub fn repair(
    lines: &[Line],
    allowed: &dyn Fn(&str) -> bool,
    fallback: Option<&str>,
) -> Option<Repaired> {
    let mut changed = false;
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        let kept: Vec<Served> = l
            .served_by
            .iter()
            .filter(|s| s.units >= 1 && allowed(&s.person))
            .cloned()
            .collect();
        let mut served_by = tidy(&kept);
        if served_by.len() != l.served_by.len() {
            changed = true;
        }
        let quantity = l.quantity.max(0);
        let given: i64 = served_by.iter().map(|s| s.units).sum();
        if given > quantity {
            return None;
        }
        if given < quantity {
            let who = fallback?;
            changed = true;
            served_by.push(Served {
                person: who.to_string(),
                units: quantity - given,
            });
            served_by = tidy(&served_by);
        }
        out.push(Line {
            quantity: l.quantity,
            value: l.value,
            served_by,
        });
    }
    Some(Repaired {
        lines: out,
        changed,
    })
}

// ── Named at the handover ─────────────────────────────────────
//
// A branch may ask "Who's serving?" when an order is handed over instead of
// at Charge (owner, 2026-12-09). The sale is taken first, with nobody named;
// each handover then names who served what it hands over (a counter sale's
// one handover, or each round of a dine-in bill), and the sale's credit is
// worked out again from every pick it has so far.

/// One line of a sale whose people are named at the handover: the sale's
/// "serve basis", stored with it so the credit can be worked out again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasisLine {
    /// What names the line in a pick: a counter sale's position in its lines
    /// (`"0"`, `"1"`, …), a dine-in bill's line id.
    pub key: String,
    /// The order-flow unit whose handover names this line's people: the
    /// counter sale's unit, or its round's. `None`: no handover asks about it,
    /// and it is whoever charged's.
    #[serde(default)]
    pub unit: Option<String>,
    /// The line's units (a combo line: how many combos).
    pub quantity: i64,
    /// What the line adds to the subtotal, as in [`Line::value`].
    pub value: Minor,
}

/// The lines of one pick that name people, by [`BasisLine::key`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickLine {
    pub key: String,
    #[serde(default)]
    pub served_by: Vec<Served>,
}

/// Who one handover named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// "Who charged": the sale's own person, whoever took the money.
    Charger,
    /// One person served everything this handover hands over.
    Person(String),
    /// Split by item: who served each line (lines left out, and units left
    /// without a person, are whoever charged's).
    Lines(Vec<PickLine>),
}

/// The wire form of a [`Pick`] (a tap's `serve`, `order_flow_events.serve`):
/// exactly one of the three fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charger: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<PickLine>>,
}

impl Pick {
    /// The lenient reading. `None` is no pick: a malformed one names nobody,
    /// so its lines are whoever charged's. With more than one field set the
    /// first of `charger`, `person`, `lines` wins.
    #[must_use]
    pub fn read(wire: &PickWire) -> Option<Pick> {
        if wire.charger == Some(true) {
            return Some(Pick::Charger);
        }
        if let Some(p) = wire
            .person
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            return Some(Pick::Person(p.to_string()));
        }
        wire.lines.as_ref().map(|l| Pick::Lines(l.clone()))
    }

    #[must_use]
    pub fn wire(&self) -> PickWire {
        match self {
            Pick::Charger => PickWire {
                charger: Some(true),
                ..PickWire::default()
            },
            Pick::Person(p) => PickWire {
                person: Some(p.clone()),
                ..PickWire::default()
            },
            Pick::Lines(l) => PickWire {
                lines: Some(l.clone()),
                ..PickWire::default()
            },
        }
    }
}

/// The sale's lines with every unit given a person, from the picks of its
/// handovers so far (`picks`, by unit id).
///
/// - A line whose unit has no pick (not handed over yet, closed at the till
///   close, or no unit at all), or whose pick is [`Pick::Charger`], is
///   `charger`'s.
/// - [`Pick::Person`] gives every unit of the unit's lines to that person.
/// - [`Pick::Lines`] gives each line what it names; a line named with more
///   units than it has is read as not named.
/// - Then [`repair`] with `charger` as the fallback: a share of a person
///   `allowed` refuses, and every unit still without a person, go to
///   `charger` (who is always allowed: they took the money).
///
/// Every unit of every line has a person afterwards: [`people`], [`lead`] and
/// [`shares`] then work as for a split made at Charge. One person is a sale
/// with one person.
#[must_use]
pub fn at_handover(
    basis: &[BasisLine],
    picks: &BTreeMap<String, Pick>,
    allowed: &dyn Fn(&str) -> bool,
    charger: &str,
) -> Vec<Line> {
    let lines: Vec<Line> = basis
        .iter()
        .map(|b| {
            let named: Vec<Served> = match b.unit.as_ref().and_then(|u| picks.get(u)) {
                None | Some(Pick::Charger) => Vec::new(),
                Some(Pick::Person(p)) => vec![Served {
                    person: p.clone(),
                    units: b.quantity.max(0),
                }],
                Some(Pick::Lines(ls)) => ls
                    .iter()
                    .filter(|l| l.key == b.key)
                    .flat_map(|l| l.served_by.iter().cloned())
                    .collect(),
            };
            let given: i64 = named.iter().filter(|s| s.units >= 1).map(|s| s.units).sum();
            Line {
                quantity: b.quantity,
                value: b.value,
                served_by: if given > b.quantity.max(0) {
                    Vec::new()
                } else {
                    named
                },
            }
        })
        .collect();
    let allow = |p: &str| p == charger || allowed(p);
    // Never `None`: no line is over-given (checked above) and there is a
    // fallback for the rest.
    repair(&lines, &allow, Some(charger)).map_or(lines, |r| r.lines)
}

/// One person of a split: their units and what those units are worth.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub person: String,
    pub units: i64,
    pub value: Minor,
}

/// The people of a split, in id order, each with their units and the value of
/// those units. A line's value is given to its people by their units, exactly.
pub fn people(lines: &[Line]) -> Vec<Person> {
    let mut by: BTreeMap<String, (i64, Minor)> = BTreeMap::new();
    for l in lines {
        let served_by = tidy(&l.served_by);
        let units: Vec<i64> = served_by.iter().map(|s| s.units).collect();
        let values = l.value.split(&units);
        for (s, v) in served_by.into_iter().zip(values) {
            let e = by.entry(s.person).or_insert((0, Minor::ZERO));
            e.0 += s.units;
            e.1 = e.1.saturating_add(v);
        }
    }
    by.into_iter()
        .map(|(person, (units, value))| Person {
            person,
            units,
            value,
        })
        .collect()
}

/// More than one person: the sale is split. One person is a sale with one
/// person (`sold_by`), nothing more.
pub fn is_split(people: &[Person]) -> bool {
    people.len() > 1
}

/// What the order's figures are given out by: the people's values, or their
/// units when no line is worth anything.
pub fn weights(people: &[Person]) -> Vec<i64> {
    if people.iter().any(|p| p.value > Minor::ZERO) {
        people
            .iter()
            .map(|p| p.value.max(Minor::ZERO).get())
            .collect()
    } else {
        people.iter().map(|p| p.units.max(0)).collect()
    }
}

/// The people largest first: by value, then units, then the lowest id. The
/// order a receipt names them in.
pub fn by_size(people: &[Person]) -> Vec<&Person> {
    let mut v: Vec<&Person> = people.iter().collect();
    v.sort_by(|a, b| {
        b.value
            .cmp(&a.value)
            .then_with(|| b.units.cmp(&a.units))
            .then_with(|| a.person.cmp(&b.person))
    });
    v
}

/// The person with the largest share: what `orders.sold_by` holds for a split
/// sale.
pub fn lead(people: &[Person]) -> Option<&Person> {
    by_size(people).into_iter().next()
}

/// The order's figures a split gives out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figures {
    pub subtotal: Minor,
    pub discount: Minor,
    pub tax: Minor,
    pub service_charge: Minor,
    pub delivery_fee: Minor,
    pub total: Minor,
    pub tip: Minor,
}

/// A tip amount for one person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tip {
    pub person: String,
    pub amount: Minor,
}

/// One person's part of a split sale. Each figure, added over the people, is
/// the order's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub person: String,
    #[serde(default)]
    pub units: i64,
    #[serde(default)]
    pub subtotal: Minor,
    #[serde(default)]
    pub discount: Minor,
    #[serde(default)]
    pub tax: Minor,
    #[serde(default)]
    pub service_charge: Minor,
    #[serde(default)]
    pub delivery_fee: Minor,
    #[serde(default)]
    pub total: Minor,
    #[serde(default)]
    pub tip: Minor,
    /// Their part of the money refunded against the sale so far ([`refunded`]).
    #[serde(default)]
    pub refunded: Minor,
}

/// The tip over the people by their weights, in id order.
pub fn tip_prefill(tip: Minor, people: &[Person]) -> Vec<Tip> {
    let amounts = tip.split(&weights(people));
    people
        .iter()
        .zip(amounts)
        .map(|(p, amount)| Tip {
            person: p.person.clone(),
            amount,
        })
        .collect()
}

/// Stated tip amounts stand when they name only people of the split, each at
/// most once, none below zero, and add up to the tip. A person not named gets
/// nothing.
pub fn tips_add_up(tip: Minor, people: &[Person], tips: &[Tip]) -> bool {
    let mut seen: Vec<&str> = Vec::with_capacity(tips.len());
    for t in tips {
        if t.amount.is_negative()
            || seen.contains(&t.person.as_str())
            || !people.iter().any(|p| p.person == t.person)
        {
            return false;
        }
        seen.push(&t.person);
    }
    Minor::saturating_sum(tips.iter().map(|t| t.amount)) == tip.max(Minor::ZERO)
}

/// Each person's part of the sale, in id order. `tips` are the amounts the
/// till stated; when they do not add up ([`tips_add_up`]) the pre-fill is
/// used instead.
pub fn shares(people: &[Person], figures: &Figures, tips: &[Tip]) -> Vec<Share> {
    let w = weights(people);
    let subtotal = figures.subtotal.split(&w);
    let discount = figures.discount.split(&w);
    let tax = figures.tax.split(&w);
    let service_charge = figures.service_charge.split(&w);
    let delivery_fee = figures.delivery_fee.split(&w);
    let total = figures.total.split(&w);
    let tip: Vec<Minor> = if !tips.is_empty() && tips_add_up(figures.tip, people, tips) {
        people
            .iter()
            .map(|p| {
                tips.iter()
                    .find(|t| t.person == p.person)
                    .map_or(Minor::ZERO, |t| t.amount)
            })
            .collect()
    } else {
        figures.tip.split(&w)
    };
    people
        .iter()
        .enumerate()
        .map(|(i, p)| Share {
            person: p.person.clone(),
            units: p.units,
            subtotal: subtotal[i],
            discount: discount[i],
            tax: tax[i],
            service_charge: service_charge[i],
            delivery_fee: delivery_fee[i],
            total: total[i],
            tip: tip[i],
            refunded: Minor::ZERO,
        })
        .collect()
}

/// What each person carries of the money refunded against the sale so far
/// (`refunded_total`, never more than the sale's total): by their share of the
/// total, in the shares' order. Call it again with the new running total after
/// each refund; the parts always add up to it.
pub fn refunded(shares: &[Share], refunded_total: Minor) -> Vec<Minor> {
    let totals: Vec<i64> = shares
        .iter()
        .map(|s| s.total.max(Minor::ZERO).get())
        .collect();
    let cap = Minor::saturating_sum(shares.iter().map(|s| s.total.max(Minor::ZERO)));
    // A sale worth nothing has nothing to return.
    refunded_total.clamp(Minor::ZERO, cap).split(&totals)
}

/// A sum (a tender, a tip) over shares that say what each person took of it,
/// when the two may disagree by a rounding: the sum is given out by the
/// stated amounts, so the parts always add up to `amount`. With the amounts
/// already adding up to it, they come back unchanged.
pub fn over(amount: Minor, stated: &[Minor]) -> Vec<Minor> {
    let weights: Vec<i64> = stated.iter().map(|m| m.get()).collect();
    amount.split(&weights)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Vectors {
        cases: Vec<Case>,
        repairs: Vec<RepairCase>,
        refunds: Vec<RefundCase>,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        lines: Vec<Line>,
        figures: Figures,
        #[serde(default)]
        tips: Vec<Tip>,
        /// `null` when the split is whole.
        fault: Option<Fault>,
        people: Vec<Person>,
        lead: Option<String>,
        named: Vec<String>,
        tip_prefill: Vec<Minor>,
        tips_add_up: bool,
        shares: Vec<Share>,
    }

    #[derive(Deserialize)]
    struct RepairCase {
        name: String,
        lines: Vec<Line>,
        refused: Vec<String>,
        fallback: Option<String>,
        /// `null`: no split.
        expected: Option<Vec<Vec<Served>>>,
        #[serde(default)]
        changed: bool,
    }

    #[derive(Deserialize)]
    struct RefundCase {
        name: String,
        totals: Vec<Minor>,
        refunded_total: Minor,
        expected: Vec<Minor>,
    }

    fn vectors() -> Vectors {
        serde_json::from_str(crate::vectors::SERVE).unwrap()
    }

    #[test]
    fn serve_vectors() {
        let v = vectors();
        assert!(v.cases.len() >= 10);
        for c in &v.cases {
            assert_eq!(check(&c.lines).err(), c.fault, "{}: fault", c.name);
            let ppl = people(&c.lines);
            assert_eq!(ppl, c.people, "{}: people", c.name);
            assert_eq!(
                lead(&ppl).map(|p| p.person.clone()),
                c.lead,
                "{}: lead",
                c.name
            );
            assert_eq!(
                by_size(&ppl)
                    .iter()
                    .map(|p| p.person.clone())
                    .collect::<Vec<_>>(),
                c.named,
                "{}: named",
                c.name
            );
            assert_eq!(
                tip_prefill(c.figures.tip, &ppl)
                    .iter()
                    .map(|t| t.amount)
                    .collect::<Vec<_>>(),
                c.tip_prefill,
                "{}: tip pre-fill",
                c.name
            );
            assert_eq!(
                tips_add_up(c.figures.tip, &ppl, &c.tips),
                c.tips_add_up,
                "{}: tips add up",
                c.name
            );
            assert_eq!(shares(&ppl, &c.figures, &c.tips), c.shares, "{}", c.name);
        }
    }

    #[test]
    fn repair_vectors() {
        let v = vectors();
        assert!(v.repairs.len() >= 8);
        for c in &v.repairs {
            let got = repair(
                &c.lines,
                &|p| !c.refused.iter().any(|r| r == p),
                c.fallback.as_deref(),
            );
            assert_eq!(
                got.as_ref().map(|r| r
                    .lines
                    .iter()
                    .map(|l| l.served_by.clone())
                    .collect::<Vec<_>>()),
                c.expected,
                "{}",
                c.name
            );
            if let Some(r) = got {
                assert_eq!(r.changed, c.changed, "{}: changed", c.name);
                assert!(whole(&r.lines), "{}: a repaired split is whole", c.name);
            }
        }
    }

    #[test]
    fn refund_vectors() {
        let v = vectors();
        assert!(v.refunds.len() >= 5);
        for c in &v.refunds {
            let shares: Vec<Share> = c
                .totals
                .iter()
                .map(|&total| Share {
                    total,
                    ..Share::default()
                })
                .collect();
            assert_eq!(
                refunded(&shares, c.refunded_total),
                c.expected,
                "{}",
                c.name
            );
        }
    }

    fn line(quantity: i64, value: i64, served: &[(&str, i64)]) -> Line {
        Line {
            quantity,
            value: Minor::new(value),
            served_by: served
                .iter()
                .map(|(p, u)| Served {
                    person: (*p).to_string(),
                    units: *u,
                })
                .collect(),
        }
    }

    #[test]
    fn every_figure_adds_up_to_the_orders_to_the_piastre() {
        // A deterministic sweep (no randomness in this crate).
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let names = ["a", "b", "c", "d"];
        for _ in 0..3000 {
            let n_lines = (next() % 5) as usize + 1;
            let mut lines = Vec::new();
            for _ in 0..n_lines {
                let quantity = i64::try_from(next() % 6).unwrap() + 1;
                let value = i64::try_from(next() % 90_000).unwrap();
                // Give the units out one at a time.
                let mut units = [0i64; 4];
                for _ in 0..quantity {
                    units[(next() % 4) as usize] += 1;
                }
                let served: Vec<(&str, i64)> = names
                    .iter()
                    .zip(units)
                    .filter(|(_, u)| *u > 0)
                    .map(|(n, u)| (*n, u))
                    .collect();
                lines.push(line(quantity, value, &served));
            }
            assert!(whole(&lines));
            let ppl = people(&lines);
            assert_eq!(
                Minor::saturating_sum(ppl.iter().map(|p| p.value)),
                Minor::saturating_sum(lines.iter().map(|l| l.value)),
                "the lines' value is given out exactly"
            );
            assert_eq!(
                ppl.iter().map(|p| p.units).sum::<i64>(),
                lines.iter().map(|l| l.quantity).sum::<i64>()
            );
            let subtotal = Minor::saturating_sum(lines.iter().map(|l| l.value));
            let discount = Minor::new(i64::try_from(next() % 5000).unwrap()).min(subtotal);
            let tax = Minor::new(i64::try_from(next() % 9000).unwrap());
            let service_charge = Minor::new(i64::try_from(next() % 7000).unwrap());
            let f = Figures {
                subtotal,
                discount,
                tax,
                service_charge,
                delivery_fee: Minor::new(i64::try_from(next() % 3000).unwrap()),
                total: subtotal
                    .saturating_sub(discount)
                    .saturating_add(tax)
                    .saturating_add(service_charge),
                tip: Minor::new(i64::try_from(next() % 4000).unwrap()),
            };
            let s = shares(&ppl, &f, &[]);
            let sum = |g: fn(&Share) -> Minor| Minor::saturating_sum(s.iter().map(g));
            assert_eq!(sum(|x| x.subtotal), f.subtotal);
            assert_eq!(sum(|x| x.discount), f.discount);
            assert_eq!(sum(|x| x.tax), f.tax);
            assert_eq!(sum(|x| x.service_charge), f.service_charge);
            assert_eq!(sum(|x| x.delivery_fee), f.delivery_fee);
            assert_eq!(sum(|x| x.total), f.total);
            assert_eq!(sum(|x| x.tip), f.tip);
            assert!(s
                .iter()
                .all(|x| !x.total.is_negative() && !x.tip.is_negative()));
            // A person's subtotal is their own units' value when the lines
            // are the subtotal.
            for (p, x) in ppl.iter().zip(&s) {
                assert_eq!(p.value, x.subtotal);
            }
            // Refunds, cumulatively: the parts are the money returned.
            let back = Minor::new(
                i64::try_from(next())
                    .unwrap_or(0)
                    .rem_euclid(f.total.get() + 1),
            );
            assert_eq!(
                Minor::saturating_sum(refunded(&s, back).iter().copied()),
                back
            );
        }
    }

    #[test]
    fn one_person_is_not_a_split() {
        let lines = [line(2, 9000, &[("a", 2)]), line(1, 4000, &[("a", 1)])];
        let ppl = people(&lines);
        assert!(!is_split(&ppl));
        assert_eq!(lead(&ppl).map(|p| p.person.as_str()), Some("a"));
    }

    #[test]
    fn stated_tips_stand_only_when_they_add_up() {
        let lines = [line(1, 6000, &[("a", 1)]), line(1, 2000, &[("b", 1)])];
        let ppl = people(&lines);
        let f = Figures {
            subtotal: Minor::new(8000),
            total: Minor::new(8000),
            tip: Minor::new(1000),
            ..Figures::default()
        };
        let tip = |p: &str, amount: i64| Tip {
            person: p.into(),
            amount: Minor::new(amount),
        };
        // The pre-fill follows the items: 750 / 250.
        assert_eq!(shares(&ppl, &f, &[])[0].tip, Minor::new(750));
        // The teller's own split stands.
        let stated = [tip("a", 400), tip("b", 600)];
        let s = shares(&ppl, &f, &stated);
        assert_eq!((s[0].tip, s[1].tip), (Minor::new(400), Minor::new(600)));
        // One that does not add up, names a stranger, or goes below zero is
        // not used: the pre-fill is.
        for bad in [
            vec![tip("a", 400), tip("b", 500)],
            vec![tip("a", 400), tip("z", 600)],
            vec![tip("a", 1100), tip("b", -100)],
            vec![tip("a", 500), tip("a", 500)],
        ] {
            assert!(!tips_add_up(f.tip, &ppl, &bad));
            let s = shares(&ppl, &f, &bad);
            assert_eq!((s[0].tip, s[1].tip), (Minor::new(750), Minor::new(250)));
        }
        // Everything to one person is a tip that adds up.
        assert!(tips_add_up(f.tip, &ppl, &[tip("b", 1000)]));
    }

    #[test]
    fn a_sum_is_given_out_by_what_the_shares_state() {
        let m = |v: &[i64]| v.iter().map(|&x| Minor::new(x)).collect::<Vec<_>>();
        let over_i = |amount: i64, stated: &[i64]| over(Minor::new(amount), &m(stated));
        assert_eq!(over_i(1500, &[1000, 500]), m(&[1000, 500]));
        assert_eq!(over_i(1501, &[1000, 500]), m(&[1001, 500]));
        assert_eq!(over_i(0, &[1000, 500]), m(&[0, 0]));
    }

    fn basis(key: &str, unit: Option<&str>, quantity: i64, value: i64) -> BasisLine {
        BasisLine {
            key: key.into(),
            unit: unit.map(Into::into),
            quantity,
            value: Minor::new(value),
        }
    }

    fn served(person: &str, units: i64) -> Served {
        Served {
            person: person.into(),
            units,
        }
    }

    fn picks(of: &[(&str, Pick)]) -> BTreeMap<String, Pick> {
        of.iter()
            .map(|(u, p)| ((*u).to_string(), p.clone()))
            .collect()
    }

    const ANYONE: &dyn Fn(&str) -> bool = &|_| true;

    #[test]
    fn with_no_pick_yet_the_sale_is_whoever_charged() {
        let b = [
            basis("0", Some("u"), 2, 3000),
            basis("1", Some("u"), 1, 1000),
        ];
        let lines = at_handover(&b, &BTreeMap::new(), ANYONE, "c");
        assert!(whole(&lines));
        let ppl = people(&lines);
        assert_eq!(ppl.len(), 1);
        assert_eq!(
            (ppl[0].person.as_str(), ppl[0].units, ppl[0].value.get()),
            ("c", 3, 4000)
        );
        // "Who charged" reads the same.
        let lines = at_handover(&b, &picks(&[("u", Pick::Charger)]), ANYONE, "c");
        assert_eq!(people(&lines), ppl);
    }

    #[test]
    fn one_person_takes_every_unit_of_their_handover() {
        let b = [
            basis("0", Some("u"), 2, 3000),
            basis("1", Some("u"), 1, 1000),
        ];
        let lines = at_handover(&b, &picks(&[("u", Pick::Person("p".into()))]), ANYONE, "c");
        let ppl = people(&lines);
        assert_eq!(ppl.len(), 1);
        assert_eq!((ppl[0].person.as_str(), ppl[0].value.get()), ("p", 4000));
        assert!(!is_split(&ppl));
    }

    #[test]
    fn a_bill_is_credited_round_by_round() {
        // Round 1 handed over by p, round 2 by q, round 3 not yet.
        let b = [
            basis("l1", Some("r1"), 2, 4000),
            basis("l2", Some("r2"), 1, 1500),
            basis("l3", Some("r3"), 1, 500),
        ];
        let p = picks(&[
            ("r1", Pick::Person("p".into())),
            ("r2", Pick::Person("q".into())),
        ]);
        let lines = at_handover(&b, &p, ANYONE, "c");
        assert!(whole(&lines));
        let ppl = people(&lines);
        let by: Vec<(&str, i64)> = ppl
            .iter()
            .map(|x| (x.person.as_str(), x.value.get()))
            .collect();
        assert_eq!(by, vec![("c", 500), ("p", 4000), ("q", 1500)]);
        assert_eq!(lead(&ppl).map(|x| x.person.as_str()), Some("p"));
    }

    #[test]
    fn a_split_at_the_handover_names_units_and_the_rest_is_whoever_charged() {
        let b = [
            basis("0", Some("u"), 3, 3000),
            basis("1", Some("u"), 1, 1000),
        ];
        let split = Pick::Lines(vec![PickLine {
            key: "0".into(),
            served_by: vec![served("p", 2)],
        }]);
        let lines = at_handover(&b, &picks(&[("u", split)]), ANYONE, "c");
        assert!(whole(&lines));
        assert_eq!(lines[0].served_by, vec![served("c", 1), served("p", 2)]);
        assert_eq!(lines[1].served_by, vec![served("c", 1)]);
    }

    #[test]
    fn a_line_named_with_too_many_units_is_not_named() {
        let b = [
            basis("0", Some("u"), 1, 1000),
            basis("1", Some("u"), 1, 1000),
        ];
        let split = Pick::Lines(vec![
            PickLine {
                key: "0".into(),
                served_by: vec![served("p", 5)],
            },
            PickLine {
                key: "1".into(),
                served_by: vec![served("q", 1)],
            },
        ]);
        let lines = at_handover(&b, &picks(&[("u", split)]), ANYONE, "c");
        assert_eq!(lines[0].served_by, vec![served("c", 1)]);
        assert_eq!(lines[1].served_by, vec![served("q", 1)]);
    }

    #[test]
    fn a_person_not_allowed_is_whoever_charged_and_the_charger_always_is() {
        let b = [basis("0", Some("u"), 2, 2000)];
        let only_q: &dyn Fn(&str) -> bool = &|p| p == "q";
        let lines = at_handover(&b, &picks(&[("u", Pick::Person("x".into()))]), only_q, "c");
        assert_eq!(lines[0].served_by, vec![served("c", 2)]);
        let none: &dyn Fn(&str) -> bool = &|_| false;
        let lines = at_handover(&b, &BTreeMap::new(), none, "c");
        assert_eq!(lines[0].served_by, vec![served("c", 2)]);
    }

    #[test]
    fn a_line_with_no_unit_is_whoever_charged() {
        let b = [basis("0", None, 1, 1000), basis("1", Some("u"), 1, 1000)];
        let lines = at_handover(&b, &picks(&[("u", Pick::Person("p".into()))]), ANYONE, "c");
        assert_eq!(lines[0].served_by, vec![served("c", 1)]);
        assert_eq!(lines[1].served_by, vec![served("p", 1)]);
    }

    #[test]
    fn a_pick_reads_leniently_and_round_trips() {
        let read = |j: &str| Pick::read(&serde_json::from_str::<PickWire>(j).unwrap());
        assert_eq!(read(r#"{"charger": true}"#), Some(Pick::Charger));
        assert_eq!(read(r#"{"person": " p "}"#), Some(Pick::Person("p".into())));
        assert_eq!(read(r#"{"charger": false, "person": ""}"#), None);
        assert_eq!(read(r#"{}"#), None);
        assert_eq!(
            read(r#"{"charger": true, "person": "p"}"#),
            Some(Pick::Charger),
            "the first field wins"
        );
        let split = Pick::Lines(vec![PickLine {
            key: "0".into(),
            served_by: vec![served("p", 1)],
        }]);
        for p in [Pick::Charger, Pick::Person("p".into()), split] {
            let json = serde_json::to_string(&p.wire()).unwrap();
            assert_eq!(read(&json), Some(p));
        }
        assert_eq!(
            serde_json::to_string(&Pick::Person("p".into()).wire()).unwrap(),
            r#"{"person":"p"}"#
        );
    }
}
