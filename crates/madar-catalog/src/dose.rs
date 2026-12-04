//! The dose: an option sold in an amount the teller dials.
//!
//! A specialty coffee shop sells a drink at a size and, under the size, a dose
//! of coffee in grams: 14 for a small, 18 for a large, and whatever the
//! customer asks for in between. The dose decides what leaves stock.
//!
//! It is built on what an option already is. A DOSE GROUP is a choice group
//! with an [`AmountView`]; its one option's own recipe is what ONE unit
//! deducts (1 g of coffee), and the line picks that option in a QUANTITY: the
//! dose. Everything downstream already multiplies an option's recipe and price
//! by its quantity (the server's `component_resolve`, the till's cart,
//! refunds, costing), and an option's coffee line already follows the drink's
//! bean choice ([`crate::follow`]). So this module only decides the number:
//!
//! - a sale that says NOTHING about the dose (an older till, an online order)
//!   is made at the size's own amount, else the group's default;
//! - a dialled amount is held to the group's range and step, and to the
//!   size's own ceiling where it has one ([`max_for`]). **Zero is an
//!   answer**, not a missing one: where the range allows it, the drink is made
//!   without, and nothing is deducted;
//! - a line that was ALREADY MADE (an offline sale replayed,
//!   `Selection::as_dialled`) keeps the dose it dialled even where the range
//!   has since moved, and [`outside`] names it for the owner's review;
//! - off the step, the amount snaps DOWN: a customer is never charged for, or
//!   stock deducted by, more than was dialled.
//!
//! The server, the POS core and the dashboards run this one copy
//! ([`apply`] before [`crate::price::price_line`]). Pinned by
//! `vectors/dose_vectors.json`. Nothing here does I/O.
//!
//! The drink's OWN recipe must not also hold the coffee, or it is deducted
//! twice; [`doubles_up`] is the question an editor asks before saving.

use crate::price::{Pick, Selection};
use crate::view::{AmountView, GroupView, ItemView};

/// `10^decimals`: how many ticks one whole unit is.
pub fn scale(decimals: u8) -> i64 {
    10_i64.pow(u32::from(decimals.min(3)))
}

/// A number a person typed or dialled (17.5), in the rule's ticks (175).
/// Anything finer than the rule's decimals is rounded to the nearest tick;
/// what is not a number at all is zero.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "bounded to ±1e12 before the cast; a dose is a few thousand ticks at most"
)]
pub fn to_ticks(decimals: u8, amount: f64) -> i64 {
    if !amount.is_finite() {
        return 0;
    }
    // Bounded well inside i64 before the cast: a dose is never astronomical.
    let ticks = (amount * scale(decimals) as f64).round();
    ticks.clamp(-1.0e12, 1.0e12) as i64
}

/// Ticks as the number they stand for (175 at one decimal is 17.5).
#[allow(clippy::cast_precision_loss, reason = "ticks are far below 2^53")]
pub fn from_ticks(decimals: u8, ticks: i64) -> f64 {
    ticks as f64 / scale(decimals) as f64
}

/// Ticks as a person reads them: `18` at no decimals, `17.5` at one, and
/// `18.0` at one too, so a column of doses lines up and "18" is never
/// mistaken for a different precision.
pub fn format(decimals: u8, ticks: i64) -> String {
    let s = scale(decimals);
    if s == 1 {
        return ticks.to_string();
    }
    let sign = if ticks < 0 { "-" } else { "" };
    let t = ticks.abs();
    format!(
        "{sign}{}.{:0width$}",
        t / s,
        t % s,
        width = decimals as usize
    )
}

/// How a sold dose is written after its option's name, in `lang`: the amount
/// with its unit, and what the size's standard is, so nobody reads the amount
/// as something added on top of the drink (owner, 2026-12-04):
///
/// - at the standard for the size: `7.0 g (standard)`;
/// - dialled away from it: `9.5 g (standard 7.0 g)`;
/// - none: `0.0 g`.
///
/// The server writes it into the sale's add-on line and the till onto the
/// cart line, the chit and a receipt printed offline: one copy, so they read
/// alike. `lang` is a language tag; Arabic has its own word, every other
/// language reads the English.
pub fn written(rule: &AmountView, size: Option<&str>, ticks: i64, lang: &str) -> String {
    let unit = rule
        .unit
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty());
    let amount = |t: i64| match unit {
        Some(u) => format!("{} {u}", format(rule.decimals, t)),
        None => format(rule.decimals, t),
    };
    if ticks == 0 {
        return amount(0);
    }
    let word = if lang.to_ascii_lowercase().starts_with("ar") {
        "المعتاد"
    } else {
        "standard"
    };
    let standard = default_for(rule, size);
    if ticks == standard {
        format!("{} ({word})", amount(ticks))
    } else {
        format!("{} ({word} {})", amount(ticks), amount(standard))
    }
}

/// What a dose costs: the option's price is for ONE whole unit, so this is
/// `price × amount`, rounded half up to a whole minor unit. A free dose is
/// free at any amount.
pub fn charge(price_per_unit: i64, ticks: i64, decimals: u8) -> i64 {
    let s = scale(decimals);
    let total = price_per_unit.saturating_mul(ticks.max(0));
    (total + s / 2).div_euclid(s)
}

/// The amount `asked` for, held to the rule: inside `min..=max`, on a step
/// counted from `min`, snapping down. A rule whose `max` is below its `min`
/// answers `min`.
pub fn clamp(rule: &AmountView, asked: i64) -> i64 {
    if rule.max <= rule.min {
        return rule.min;
    }
    let step = rule.step.max(1);
    let held = asked.clamp(rule.min, rule.max);
    rule.min + (held - rule.min) / step * step
}

/// The most a line of `size` may be dialled to: the size's own ceiling where
/// it has one, never above the group's `max` and never below its `min`; else
/// the group's `max`. A size can only narrow the range: a till that does not
/// know about a size's ceiling still dials inside the group's, and the sale
/// is then held to the size's here.
pub fn max_for(rule: &AmountView, size: Option<&str>) -> i64 {
    size_of(rule, size)
        .and_then(|s| s.max)
        .map_or(rule.max, |m| m.clamp(rule.min, rule.max.max(rule.min)))
}

/// [`clamp`] for a line of `size`: inside `min..=max_for(size)`.
pub fn clamp_for(rule: &AmountView, size: Option<&str>, asked: i64) -> i64 {
    let max = max_for(rule, size);
    if max == rule.max {
        return clamp(rule, asked);
    }
    if max <= rule.min {
        return rule.min;
    }
    let step = rule.step.max(1);
    let held = asked.clamp(rule.min, max);
    rule.min + (held - rule.min) / step * step
}

fn size_of<'a>(rule: &'a AmountView, size: Option<&str>) -> Option<&'a crate::view::SizeAmount> {
    size.and_then(|label| rule.by_size.iter().find(|s| s.label == label))
}

/// Where the dose starts for a line of `size`: the size's own amount, else the
/// group's default, held to the size's range.
pub fn default_for(rule: &AmountView, size: Option<&str>) -> i64 {
    let own = size_of(rule, size);
    clamp_for(rule, size, own.map_or(rule.default, |s| s.amount))
}

/// What is sold for a dose: `asked` when the sale named one, else the
/// default for the size. Either way held to the size's range.
pub fn amount(rule: &AmountView, size: Option<&str>, asked: Option<i64>) -> i64 {
    match asked {
        Some(a) => clamp_for(rule, size, a),
        None => default_for(rule, size),
    }
}

/// The option a dose group sells: its first active one the item includes.
/// `None` for a group that is not a dose, or one with no option to sell.
pub fn option_of(group: &GroupView) -> Option<&str> {
    group.amount.as_ref()?;
    group
        .options
        .iter()
        .filter(|o| o.is_active)
        .find(|o| {
            group
                .included
                .as_ref()
                .is_none_or(|inc| inc.contains(&o.id))
        })
        .map(|o| o.id.as_str())
}

/// The item's dose groups, each with the option it sells.
pub fn doses(item: &ItemView) -> impl Iterator<Item = (&GroupView, &AmountView, &str)> {
    item.groups
        .iter()
        .filter_map(|g| Some((g, g.amount.as_ref()?, option_of(g)?)))
}

/// The line's selection with every dose settled: each dose option carries the
/// amount that is sold ([`amount`]), in ticks, zero included (a pick of zero
/// is how a settled selection says "none"). Every other pick is untouched, in
/// its place. A line with no dose group comes back as it was. Settling a
/// settled selection changes nothing.
pub fn apply(item: &ItemView, selection: &Selection) -> Selection {
    let size = selection.size_label.as_deref();
    let mut out = selection.clone();
    for (_, rule, option) in doses(item) {
        // The last word stands when a dose is named more than once.
        let asked = selection
            .options
            .iter()
            .rev()
            .find(|p| p.id == option)
            .map(|p| p.quantity);
        let sold = match asked {
            // Already made: what was dialled is what was poured.
            Some(a) if selection.as_dialled => a.clamp(0, MOST_TICKS),
            _ => amount(rule, size, asked),
        };
        let place = out.options.iter().position(|p| p.id == option);
        out.options.retain(|p| p.id != option);
        // The pick is KEPT at zero rather than dropped: a settled selection
        // must still say "none was dialled", or settling it a second time
        // (the price rule settles too) would read it as "nothing said" and
        // sell the default. [`crate::price::price_options`] sells no line for
        // a dose of zero.
        let pick = Pick {
            id: option.to_string(),
            quantity: sold,
        };
        match place {
            Some(i) => out.options.insert(i.min(out.options.len()), pick),
            None => out.options.push(pick),
        }
    }
    out
}

/// The most any dose is ever recorded at, in ticks: a replayed line is taken
/// as dialled, but not a number no wheel could have rested on.
pub const MOST_TICKS: i64 = 100_000;

/// A dose that was dialled outside what the rule allows its size now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outside {
    /// The dose option.
    pub option: String,
    /// What the line dialled, in ticks.
    pub asked: i64,
    /// What the rule holds that to today ([`amount`]).
    pub allowed: i64,
}

/// The doses `selection` dialled that the rule would not sell as dialled:
/// above the size's ceiling, under the least, or off the step. A line rung
/// now is simply held to the rule ([`apply`]); for one replayed from offline
/// (`as_dialled`) these are what the owner is told about, because the range
/// moved after the drink was made.
pub fn outside(item: &ItemView, selection: &Selection) -> Vec<Outside> {
    let size = selection.size_label.as_deref();
    doses(item)
        .filter_map(|(_, rule, option)| {
            let asked = selection
                .options
                .iter()
                .rev()
                .find(|p| p.id == option)?
                .quantity;
            let allowed = amount(rule, size, Some(asked));
            (allowed != asked).then(|| Outside {
                option: option.to_string(),
                asked,
                allowed,
            })
        })
        .collect()
}

/// Does the drink's own recipe already hold an ingredient category the dose
/// option also deducts? Then selling a dose deducts it twice. `recipe` is the
/// item's own lines' categories, `option` the dose option's.
pub fn doubles_up<'a>(
    recipe: impl IntoIterator<Item = &'a str>,
    option: impl IntoIterator<Item = &'a str>,
) -> bool {
    let option: Vec<&str> = option.into_iter().collect();
    recipe.into_iter().any(|c| option.contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{GroupOption, SizeAmount};

    /// `dose_vectors.json`: hand-written rules and answers.
    #[test]
    fn dose_vectors() {
        let doc: serde_json::Value = serde_json::from_str(crate::vectors::DOSE).unwrap();
        let cases = doc["cases"].as_array().unwrap();
        assert!(cases.len() >= 15);
        for c in cases {
            let rule: AmountView = serde_json::from_value(c["rule"].clone()).unwrap();
            let got = amount(&rule, c["size"].as_str(), c["asked"].as_i64());
            assert_eq!(got, c["amount"].as_i64().unwrap(), "{}", c["name"]);
        }
        for c in doc["charges"].as_array().unwrap() {
            let n = |k: &str| c[k].as_i64().unwrap();
            let decimals = u8::try_from(n("decimals")).unwrap();
            assert_eq!(
                charge(n("price"), n("ticks"), decimals),
                n("charge"),
                "{}",
                c["name"]
            );
        }
        for c in doc["formats"].as_array().unwrap() {
            let decimals = u8::try_from(c["decimals"].as_i64().unwrap()).unwrap();
            let ticks = c["ticks"].as_i64().unwrap();
            assert_eq!(format(decimals, ticks), c["text"].as_str().unwrap());
        }
    }

    /// A sale rung offline under yesterday's range: it stands as dialled,
    /// and is named for review. Rung now, it is held.
    #[test]
    fn a_line_already_made_keeps_its_dose_and_is_named() {
        let mut item = item();
        let rule = item.groups[1].amount.as_mut().unwrap();
        rule.by_size = vec![SizeAmount {
            label: "Small".into(),
            amount: 4,
            max: Some(15),
        }];
        let option = option_of(&item.groups[1]).unwrap().to_string();
        let dialled = |q: i64, as_dialled: bool| Selection {
            size_label: Some("Small".into()),
            options: vec![Pick {
                id: option.clone(),
                quantity: q,
            }],
            as_dialled,
            ..Default::default()
        };
        let sold = |s: &Selection| apply(&item, s).options[0].quantity;
        assert_eq!(
            sold(&dialled(18, false)),
            15,
            "rung now: held to the ceiling"
        );
        assert_eq!(sold(&dialled(18, true)), 18, "already made: as dialled");
        // Settling it again changes nothing, so the price rule agrees.
        let once = apply(&item, &dialled(18, true));
        assert_eq!(apply(&item, &once), once);
        assert_eq!(
            outside(&item, &dialled(18, true)),
            vec![Outside {
                option: option.clone(),
                asked: 18,
                allowed: 15
            }]
        );
        assert!(outside(&item, &dialled(12, true)).is_empty());
        // Nothing said is still the size's start, and never absurd.
        let silent = Selection {
            size_label: Some("Small".into()),
            as_dialled: true,
            ..Default::default()
        };
        assert_eq!(sold(&silent), 4);
        assert!(outside(&item, &silent).is_empty());
        assert_eq!(sold(&dialled(9_000_000, true)), MOST_TICKS);
        assert_eq!(sold(&dialled(-3, true)), 0);
    }

    #[test]
    fn a_sold_dose_says_the_standard_beside_it() {
        // 0 to 20 g, 16 unless the size says otherwise (Small 14).
        let r = rule();
        assert_eq!(written(&r, Some("Small"), 14, "en"), "14 g (standard)");
        assert_eq!(written(&r, Some("Small"), 18, "en"), "18 g (standard 14 g)");
        assert_eq!(written(&r, Some("Large"), 18, "en"), "18 g (standard 16 g)");
        assert_eq!(written(&r, None, 16, "en-GB"), "16 g (standard)");
        assert_eq!(written(&r, Some("Small"), 18, "ar"), "18 g (المعتاد 14 g)");
        assert_eq!(written(&r, Some("Small"), 14, "ar-EG"), "14 g (المعتاد)");
        assert_eq!(
            written(&r, Some("Small"), 0, "en"),
            "0 g",
            "none is just none"
        );
        let tenths = AmountView {
            decimals: 1,
            unit: None,
            default: 70,
            max: 300,
            ..rule()
        };
        assert_eq!(written(&tenths, None, 95, "en"), "9.5 (standard 7.0)");
    }

    #[test]
    fn a_typed_amount_becomes_ticks_and_back() {
        assert_eq!(to_ticks(1, 17.5), 175);
        assert_eq!(to_ticks(0, 18.0), 18);
        assert_eq!(
            to_ticks(1, 17.54),
            175,
            "finer than a tenth: the nearest tick"
        );
        assert_eq!(to_ticks(1, 17.55), 176);
        assert_eq!(to_ticks(0, 17.5), 18);
        assert_eq!(to_ticks(1, f64::NAN), 0);
        assert_eq!(to_ticks(1, f64::INFINITY), 0);
        assert_eq!(from_ticks(1, 175), 17.5);
        assert_eq!(from_ticks(0, 18), 18.0);
        assert_eq!(scale(0), 1);
        assert_eq!(scale(1), 10);
    }

    #[test]
    fn a_dose_is_priced_as_one_line_for_its_whole_amount() {
        use crate::price::{price_options, SoldDose};
        use crate::view::{CatalogView, OptionView};
        let mut item = item();
        item.groups[1].amount = Some(AmountView {
            max: 200,
            default: 160,
            decimals: 1,
            ..rule()
        });
        let view = CatalogView {
            item,
            options: vec![
                OptionView {
                    id: "coffee".into(),
                    price: 50,
                    ..Default::default()
                },
                OptionView {
                    id: "oat".into(),
                    price: 700,
                    ..Default::default()
                },
            ],
        };
        let priced =
            price_options(&view, &sel(None, vec![pick("coffee", 175), pick("oat", 2)])).unwrap();
        let coffee = &priced.options[0];
        assert_eq!(
            (coffee.quantity, coffee.unit_price),
            (1, 875),
            "17.5 at 50, as one line"
        );
        assert_eq!(
            coffee.dose,
            Some(SoldDose {
                ticks: 175,
                decimals: 1
            })
        );
        assert_eq!(priced.options[1].dose, None);
        assert_eq!(priced.option_total, 875 + 2 * 700);
        // A line that says nothing is priced at the default, by the rule itself.
        let priced = price_options(&view, &sel(None, vec![])).unwrap();
        assert_eq!(
            priced.options[0].dose,
            Some(SoldDose {
                ticks: 160,
                decimals: 1
            })
        );
        assert_eq!(priced.option_total, 800);
        // Zero: no line at all.
        let priced = price_options(&view, &sel(None, vec![pick("coffee", 0)])).unwrap();
        assert!(priced.options.is_empty());
        // The figure a sheet shows beside ONE option is that option's own:
        // the default dose riding on the line is not what was asked about.
        assert_eq!(crate::price::option_charge(&view, None, "oat"), Some(700));
        // …and beside the dose option itself, the price of one whole unit.
        assert_eq!(crate::price::option_charge(&view, None, "coffee"), Some(50));
        assert!(!crate::price::is_recipe_choice(&view, None, "oat"));
    }

    fn rule() -> AmountView {
        AmountView {
            min: 0,
            max: 20,
            step: 1,
            unit: Some("g".into()),
            default: 16,
            by_size: vec![SizeAmount {
                label: "Small".into(),
                amount: 14,
                max: None,
            }],
            decimals: 0,
        }
    }

    fn option(id: &str, active: bool) -> GroupOption {
        GroupOption {
            id: id.into(),
            price: 0,
            branch_price: None,
            is_default: false,
            is_active: active,
        }
    }

    fn item() -> ItemView {
        ItemView {
            id: "latte".into(),
            groups: vec![
                GroupView {
                    id: "milk".into(),
                    effect: "swaps".into(),
                    options: vec![option("oat", true)],
                    ..Default::default()
                },
                GroupView {
                    id: "dose".into(),
                    effect: "adds".into(),
                    options: vec![option("retired", false), option("coffee", true)],
                    amount: Some(rule()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    fn pick(id: &str, quantity: i64) -> Pick {
        Pick {
            id: id.into(),
            quantity,
        }
    }

    fn sel(size: Option<&str>, options: Vec<Pick>) -> Selection {
        Selection {
            size_label: size.map(str::to_string),
            options,
            optionals: vec![],
            as_dialled: false,
        }
    }

    #[test]
    fn a_dose_group_sells_its_first_live_option() {
        let item = item();
        assert_eq!(option_of(&item.groups[0]), None, "not a dose group");
        assert_eq!(
            option_of(&item.groups[1]),
            Some("coffee"),
            "the retired one is skipped"
        );
        assert_eq!(doses(&item).count(), 1);
        // An item that leaves the option out of the group has no dose to sell.
        let mut narrowed = item;
        narrowed.groups[1].included = Some(vec!["something-else".into()]);
        assert_eq!(doses(&narrowed).count(), 0);
    }

    #[test]
    fn a_line_that_says_nothing_is_made_at_the_sizes_amount() {
        let item = item();
        assert_eq!(
            apply(&item, &sel(Some("Small"), vec![])).options,
            vec![pick("coffee", 14)]
        );
        assert_eq!(
            apply(&item, &sel(Some("Large"), vec![])).options,
            vec![pick("coffee", 16)]
        );
        assert_eq!(
            apply(&item, &sel(None, vec![])).options,
            vec![pick("coffee", 16)]
        );
        // Settling twice is settling once, whatever was said.
        for s in [
            sel(Some("Small"), vec![]),
            sel(None, vec![pick("coffee", 99)]),
            sel(None, vec![pick("coffee", 0)]),
        ] {
            let once = apply(&item, &s);
            assert_eq!(apply(&item, &once), once);
        }
    }

    #[test]
    fn a_dialled_amount_is_kept_in_range_and_other_picks_are_untouched() {
        let item = item();
        let got = apply(
            &item,
            &sel(Some("Small"), vec![pick("oat", 1), pick("coffee", 19)]),
        );
        assert_eq!(got.options, vec![pick("oat", 1), pick("coffee", 19)]);
        assert_eq!(got.size_label.as_deref(), Some("Small"));
        let got = apply(&item, &sel(None, vec![pick("coffee", 99), pick("oat", 1)]));
        assert_eq!(
            got.options,
            vec![pick("coffee", 20), pick("oat", 1)],
            "in its place"
        );
    }

    #[test]
    fn zero_is_an_answer_and_leaves_the_option_out() {
        let item = item();
        let got = apply(
            &item,
            &sel(Some("Small"), vec![pick("oat", 1), pick("coffee", 0)]),
        );
        assert_eq!(
            got.options,
            vec![pick("oat", 1), pick("coffee", 0)],
            "none, and NOT the default"
        );
        assert_eq!(
            apply(&item, &got),
            got,
            "and it stays none when settled again"
        );
    }

    #[test]
    fn a_dose_named_twice_is_sold_once() {
        let item = item();
        let got = apply(
            &item,
            &sel(None, vec![pick("coffee", 12), pick("coffee", 15)]),
        );
        assert_eq!(
            got.options,
            vec![pick("coffee", 15)],
            "the last word stands"
        );
    }

    #[test]
    fn a_line_with_no_dose_group_is_returned_as_it_was() {
        let mut item = item();
        item.groups.remove(1);
        let s = sel(Some("Small"), vec![pick("oat", 1), pick("coffee", 0)]);
        assert_eq!(apply(&item, &s), s);
    }

    #[test]
    fn a_recipe_that_already_holds_the_coffee_doubles_up() {
        assert!(doubles_up(["milk", "coffee_bean"], ["coffee_bean"]));
        assert!(!doubles_up(["milk", "cup"], ["coffee_bean"]));
        assert!(!doubles_up([], ["coffee_bean"]));
    }

    #[test]
    fn an_ordinary_group_serializes_as_it_always_did() {
        let g = GroupView {
            id: "milk".into(),
            ..Default::default()
        };
        assert!(!serde_json::to_string(&g).unwrap().contains("amount"));
        let back: GroupView = serde_json::from_str(r#"{"id":"milk"}"#).unwrap();
        assert_eq!(back, g, "and an older view still reads");
        // A rule from JSON that names only its ends moves in ones.
        let a: AmountView = serde_json::from_str(r#"{"max":20}"#).unwrap();
        assert_eq!((a.min, a.step, a.default), (0, 1, 0));
    }
}
