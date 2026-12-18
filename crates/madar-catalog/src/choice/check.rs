//! Every problem of a choice document, each naming the editor step to fix it
//! on. One copy of the rules: the server runs it on every save (the blocking
//! problems refuse it, 422 `CHOICE_INVALID`) and shows the rest; the editors
//! show its answer.
//!
//! The amount rule mirrors the server's dose validation (MadarRust
//! `menu/dose.rs`, `GroupAmount::validated`, `put_item_dose`) and this crate's
//! [`crate::dose::stops_problem`], so a rule the old dose endpoint accepts is
//! accepted here and the other way round. Two places where the old endpoint
//! is looser than the editor's wording suggests, kept as the endpoint has
//! them: a rule's `max` may equal its `min`, and a start (or a size's start
//! and ceiling) only has to be INSIDE the range, not on the step (the dial
//! snaps down). Levels (stops) must be on the step, as `stops_problem` says.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::context::{CheckContext, DrinkFacts};
use super::doc::{
    AmountRule, ChoiceDoc, ChoiceKind, Level, PickRule, RecipeLine, StockEffect, Untouched,
};
use crate::dose;
use crate::view::AmountView;

/// The editor step a problem belongs to (the rail shows a dot there).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// `ChoiceStep` in TypeScript: madar-flow and madar-inventory export a `Step` of their own.
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(rename = "ChoiceStep"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Step {
    /// 1. What kind of choice (name, kind, template).
    Kind,
    /// 2a. The options and the pick rule (list).
    Options,
    /// 2b. The amount (amount).
    Amount,
    /// 3. Prices.
    Prices,
    /// 4. Stock.
    Stock,
    /// 5. Where it is used.
    UsedOn,
}

/// One problem of a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Problem {
    #[cfg_attr(feature = "tsify", tsify(type = "ChoiceStep"))]
    pub step: Step,
    /// Where, as a path into the document: `name`, `options[2].name`,
    /// `amount.step`, `used_on[0].sizes[1].max`, `prices[3].price`.
    pub field: String,
    /// A stable code the clients word (`choices.problem.<code>` in both
    /// dashboards' strings). See the list in the M3 brief.
    pub code: String,
    /// Blocking problems refuse a save; the others are warnings.
    pub blocking: bool,
}

/// The longest a choice's name may be, in characters.
const LONGEST_NAME: usize = 80;
/// The longest a unit word may be (the server's rule).
const LONGEST_UNIT: usize = 12;
/// The most any dose is, in ticks (the server's `MAX_TICKS`).
const MOST_TICKS: i64 = 100_000;
/// The dearest an option may be, piastres (madar-menu `LIMITS.max_price`).
const MOST_PRICE: i64 = 10_000_000;
/// The channels a price may name.
const CHANNELS: [&str; 4] = ["in_mall", "outside", "umbrella", "pickup"];

struct Out(Vec<Problem>);

impl Out {
    fn add(&mut self, step: Step, field: impl Into<String>, code: &str, blocking: bool) {
        self.0.push(Problem {
            step,
            field: field.into(),
            code: code.to_string(),
            blocking,
        });
    }

    fn block(&mut self, step: Step, field: impl Into<String>, code: &str) {
        self.add(step, field, code, true);
    }

    fn warn(&mut self, step: Step, field: impl Into<String>, code: &str) {
        self.add(step, field, code, false);
    }
}

/// Every problem of `doc`, blocking ones first, then in step order, then in
/// document order. Empty = nothing to say.
#[must_use]
pub fn check(doc: &ChoiceDoc, ctx: &CheckContext) -> Vec<Problem> {
    let mut out = Out(Vec::new());
    kind_step(doc, ctx, &mut out);
    let amount_rule = match doc.kind {
        ChoiceKind::List => {
            list_step(doc, ctx, &mut out);
            None
        }
        ChoiceKind::Amount => amount_step(doc, &mut out),
    };
    stock_step(doc, ctx, &mut out);
    prices_step(doc, &mut out);
    used_on_step(doc, ctx, amount_rule.as_ref(), &mut out);
    let mut problems = out.0;
    problems.sort_by_key(|p| (!p.blocking, p.step));
    problems
}

// ── 1. kind ─────────────────────────────────────────────────────────────

fn kind_step(doc: &ChoiceDoc, ctx: &CheckContext, out: &mut Out) {
    let name = doc.name.trim();
    if name.is_empty() {
        out.block(Step::Kind, "name", "name_required");
    } else if name.chars().count() > LONGEST_NAME {
        out.block(Step::Kind, "name", "name_too_long");
    }
    if ctx.sold && ctx.saved_kind.is_some_and(|k| k != doc.kind) {
        out.block(Step::Kind, "kind", "kind_locked");
    }
}

// ── 2a. options and the pick rule (list) ────────────────────────────────

fn pick_problem(pick: PickRule, active: usize) -> Option<&'static str> {
    if pick.min < 0 {
        return Some("pick_min_negative");
    }
    if pick.max.is_some_and(|m| m < 1) {
        return Some("pick_max_below_one");
    }
    if pick.max.is_some_and(|m| pick.min > m) {
        return Some("pick_min_above_max");
    }
    if usize::try_from(pick.min).is_ok_and(|m| m > active) {
        return Some("pick_min_above_options");
    }
    None
}

fn list_step(doc: &ChoiceDoc, ctx: &CheckContext, out: &mut Out) {
    if doc.options.is_empty() {
        out.block(Step::Options, "options", "options_empty");
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (i, o) in doc.options.iter().enumerate() {
        let name = o.name.trim();
        if name.is_empty() {
            out.block(
                Step::Options,
                format!("options[{i}].name"),
                "option_name_required",
            );
        } else if !seen.insert(name.to_lowercase()) {
            out.block(
                Step::Options,
                format!("options[{i}].name"),
                "option_name_duplicate",
            );
        }
        if ctx.foreign_option_ids.contains(&o.id) {
            out.block(Step::Options, format!("options[{i}].id"), "option_id_taken");
        }
        if o.price < 0 {
            out.block(
                Step::Options,
                format!("options[{i}].price"),
                "option_price_negative",
            );
        } else if o.price > MOST_PRICE {
            out.block(
                Step::Options,
                format!("options[{i}].price"),
                "option_price_too_high",
            );
        }
    }
    let active = doc.options.iter().filter(|o| o.is_active).count();
    let pick = doc.pick.unwrap_or(PickRule { min: 0, max: None });
    if let Some(code) = pick_problem(pick, active) {
        out.block(Step::Options, "pick", code);
    }
    if doc.stock.effect == StockEffect::Replace && !(pick.max == Some(1) && pick.min <= 1) {
        out.block(Step::Options, "pick", "replace_needs_single");
    }
}

// ── 2b. the amount ──────────────────────────────────────────────────────

/// `x` is exactly a whole number of ticks at `decimals`.
fn exact(decimals: u8, x: f64) -> bool {
    let back = dose::from_ticks(decimals, dose::to_ticks(decimals, x));
    x.is_finite() && (back - x).abs() < 1e-9
}

/// A number the rule's decimals cannot hold (a hundredth, at most a tenth
/// allowed).
fn too_fine(decimals: u8, x: f64) -> bool {
    x.is_finite() && !exact(decimals, x)
}

/// Decimals are 1 iff any number of the document has a tenth, else 0.
pub(super) fn decimals_of(doc: &ChoiceDoc, a: &AmountRule) -> u8 {
    let mut nums = vec![a.min, a.max, a.step, a.start];
    nums.extend(a.stops.iter().map(|l| l.amount));
    for u in &doc.used_on {
        for s in &u.sizes {
            nums.extend(s.start);
            nums.extend(s.max);
        }
        if let Some(stops) = &u.stops {
            nums.extend(stops.iter().map(|l| l.amount));
        }
    }
    for b in &doc.branches {
        nums.extend(b.stops.iter().map(|l| l.amount));
    }
    u8::from(nums.iter().any(|&x| x.is_finite() && !exact(0, x)))
}

/// Levels of a dial: at most [`dose::MOST_STOPS`], each named, on the dial
/// and on the step, none twice.
fn levels_step(
    out: &mut Out,
    step: Step,
    field: &str,
    levels: &[Level],
    rule: Option<&AmountView>,
    decimals: u8,
) {
    if levels.len() > dose::MOST_STOPS {
        out.block(step, field, "levels_too_many");
    }
    let mut taken: Vec<i64> = Vec::new();
    for (j, l) in levels.iter().enumerate() {
        if l.label.trim().is_empty() {
            out.block(step, format!("{field}[{j}].label"), "level_label_required");
        }
        if too_fine(decimals, l.amount) {
            out.block(step, format!("{field}[{j}].amount"), "amount_too_precise");
        }
        let Some(rule) = rule else { continue };
        let ticks = dose::to_ticks(decimals, l.amount);
        if !l.amount.is_finite() || !dose::fits(rule, ticks) {
            out.block(step, format!("{field}[{j}].amount"), "level_outside");
        } else if taken.contains(&ticks) {
            out.block(step, format!("{field}[{j}].amount"), "level_duplicate");
        }
        taken.push(ticks);
    }
}

/// Checks the amount rule; returns the rule in ticks when its range holds
/// (the used-on checks need it).
fn amount_step(doc: &ChoiceDoc, out: &mut Out) -> Option<AmountView> {
    let Some(a) = &doc.amount else {
        out.block(Step::Amount, "amount", "amount_missing");
        return None;
    };
    let d = decimals_of(doc, a);
    for (name, x) in [
        ("min", a.min),
        ("max", a.max),
        ("step", a.step),
        ("start", a.start),
    ] {
        if too_fine(d, x) {
            out.block(Step::Amount, format!("amount.{name}"), "amount_too_precise");
        }
    }
    let (min, max, step, start) = (
        dose::to_ticks(d, a.min),
        dose::to_ticks(d, a.max),
        dose::to_ticks(d, a.step),
        dose::to_ticks(d, a.start),
    );
    let range_ok =
        a.min.is_finite() && a.max.is_finite() && min >= 0 && max >= min && max <= MOST_TICKS;
    if !range_ok {
        out.block(Step::Amount, "amount.min", "amount_range_invalid");
    }
    let step_ok = a.step.is_finite() && step >= 1;
    if !step_ok {
        out.block(Step::Amount, "amount.step", "amount_step_invalid");
    }
    if range_ok && (!a.start.is_finite() || start < min || start > max) {
        out.block(Step::Amount, "amount.start", "amount_start_outside");
    }
    for (name, unit) in [("unit", &a.unit), ("unit_ar", &a.unit_ar)] {
        if unit
            .as_deref()
            .is_some_and(|u| u.trim().chars().count() > LONGEST_UNIT)
        {
            out.block(
                Step::Amount,
                format!("amount.{name}"),
                "amount_unit_too_long",
            );
        }
    }
    let rule = (range_ok && step_ok).then(|| AmountView {
        min,
        max,
        step,
        default: start,
        decimals: d,
        ..AmountView::default()
    });
    levels_step(
        out,
        Step::Amount,
        "amount.stops",
        &a.stops,
        rule.as_ref(),
        d,
    );
    if a.price_per_unit < 0 {
        out.block(
            Step::Amount,
            "amount.price_per_unit",
            "price_per_unit_negative",
        );
    }
    if doc.stock.effect == StockEffect::Replace {
        out.block(Step::Stock, "stock.effect", "stock_replace_on_amount");
    }
    if a.if_untouched == Untouched::SellNone && range_ok && start > 0 {
        out.warn(
            Step::Amount,
            "amount.if_untouched",
            "untouched_sell_none_with_start",
        );
    }
    // The used-on checks read the rule even when its step is off.
    rule.or_else(|| {
        range_ok.then(|| AmountView {
            min,
            max,
            step: 1,
            default: start,
            decimals: d,
            ..AmountView::default()
        })
    })
}

// ── 4. stock ────────────────────────────────────────────────────────────

fn recipe_lines(out: &mut Out, field: &str, lines: &[RecipeLine]) {
    for (j, l) in lines.iter().enumerate() {
        if !l.quantity.is_finite() || l.quantity <= 0.0 {
            out.block(
                Step::Stock,
                format!("{field}[{j}].quantity"),
                "recipe_quantity_invalid",
            );
        }
        if lines[..j]
            .iter()
            .any(|o| o.ingredient_id == l.ingredient_id && o.size_label == l.size_label)
        {
            out.block(
                Step::Stock,
                format!("{field}[{j}].ingredient_id"),
                "recipe_line_duplicate",
            );
        }
    }
}

fn stock_step(doc: &ChoiceDoc, ctx: &CheckContext, out: &mut Out) {
    let list = doc.kind == ChoiceKind::List;
    let category = doc
        .stock
        .category_id
        .as_deref()
        .and_then(|id| ctx.categories.iter().find(|c| c.id == id));
    if doc.stock.effect == StockEffect::Replace {
        match (&doc.stock.category_id, category) {
            (None, _) => out.block(Step::Stock, "stock.category_id", "stock_category_required"),
            (Some(_), None) => {
                out.block(Step::Stock, "stock.category_id", "stock_category_unknown");
            }
            _ => {}
        }
        if list {
            for (i, o) in doc.options.iter().enumerate().filter(|(_, o)| o.is_active) {
                match (&o.pours_ingredient_id, category) {
                    (None, _) => out.block(
                        Step::Stock,
                        format!("options[{i}].pours_ingredient_id"),
                        "pour_required",
                    ),
                    (Some(p), Some(c)) if !c.ingredients.iter().any(|g| &g.id == p) => out.block(
                        Step::Stock,
                        format!("options[{i}].pours_ingredient_id"),
                        "pour_outside_category",
                    ),
                    _ => {}
                }
            }
        }
    }
    if list {
        for (i, o) in doc.options.iter().enumerate() {
            recipe_lines(out, &format!("options[{i}].recipe"), &o.recipe);
        }
    }
    if let Some(a) = doc.amount.as_ref().filter(|_| !list) {
        recipe_lines(out, "amount.unit_recipe", &a.unit_recipe);
    }
    if !ctx.inventory_on {
        return;
    }
    if doc.stock.effect == StockEffect::Recipe {
        let none = if list {
            doc.options.iter().all(|o| o.recipe.is_empty())
        } else {
            doc.amount.as_ref().is_none_or(|a| a.unit_recipe.is_empty())
        };
        if none {
            out.warn(Step::Stock, "stock.effect", "stock_no_ingredients");
        }
    }
    for (i, u) in doc.used_on.iter().enumerate() {
        let Some(drink) = ctx.drinks.get(&u.item_id) else {
            continue;
        };
        if !list && doubles_up(doc, drink) {
            out.warn(Step::UsedOn, format!("used_on[{i}]"), "doubles_up");
        }
        if list && doc.stock.effect == StockEffect::Replace {
            if let Some(c) = category {
                if !drink
                    .recipe
                    .iter()
                    .any(|l| l.category_id.as_deref() == Some(c.id.as_str()))
                {
                    out.warn(Step::UsedOn, format!("used_on[{i}]"), "drink_has_no_target");
                }
            }
        }
    }
}

/// The drink's own recipe holds an ingredient the unit recipe also deducts.
fn doubles_up(doc: &ChoiceDoc, drink: &DrinkFacts) -> bool {
    doc.amount.as_ref().is_some_and(|a| {
        a.unit_recipe.iter().any(|u| {
            drink
                .recipe
                .iter()
                .any(|l| l.ingredient_id == u.ingredient_id)
        })
    })
}

// ── 3. prices ───────────────────────────────────────────────────────────

fn prices_step(doc: &ChoiceDoc, out: &mut Out) {
    let mut ids: BTreeSet<&str> = doc.options.iter().map(|o| o.id.as_str()).collect();
    if let Some(u) = doc
        .amount
        .as_ref()
        .and_then(|a| a.unit_option_id.as_deref())
    {
        ids.insert(u);
    }
    for (i, p) in doc.prices.iter().enumerate() {
        if !ids.contains(p.option_id.as_str()) {
            out.block(
                Step::Prices,
                format!("prices[{i}].option_id"),
                "prices_option_unknown",
            );
        }
        if p.price.is_some_and(|v| !(0..=MOST_PRICE).contains(&v)) {
            out.block(
                Step::Prices,
                format!("prices[{i}].price"),
                "prices_price_invalid",
            );
        }
        if p.channel.as_deref().is_some_and(|c| !CHANNELS.contains(&c)) {
            out.block(
                Step::Prices,
                format!("prices[{i}].channel"),
                "prices_channel_unknown",
            );
        }
        if p.branch_id.is_none() && p.channel.is_none() {
            out.block(
                Step::Prices,
                format!("prices[{i}]"),
                "prices_scope_required",
            );
        }
        if doc.prices[..i].iter().any(|o| {
            o.option_id == p.option_id && o.branch_id == p.branch_id && o.channel == p.channel
        }) {
            out.block(Step::Prices, format!("prices[{i}]"), "prices_duplicate");
        }
    }
}

// ── 5. used on ──────────────────────────────────────────────────────────

fn used_on_step(doc: &ChoiceDoc, ctx: &CheckContext, rule: Option<&AmountView>, out: &mut Out) {
    let list = doc.kind == ChoiceKind::List;
    let option_ids: BTreeSet<&str> = doc.options.iter().map(|o| o.id.as_str()).collect();
    let active = doc.options.iter().filter(|o| o.is_active).count();
    let d = rule.map_or(0, |r| r.decimals);
    for (i, u) in doc.used_on.iter().enumerate() {
        if doc.used_on[..i].iter().any(|o| o.item_id == u.item_id) {
            out.block(
                Step::UsedOn,
                format!("used_on[{i}].item_id"),
                "used_on_duplicate",
            );
        }
        if doc.owner_item_id.as_ref().is_some_and(|o| o != &u.item_id) {
            out.block(
                Step::UsedOn,
                format!("used_on[{i}].item_id"),
                "owner_mismatch",
            );
        }
        if list {
            let offered = if u.offers_all {
                active
            } else {
                if u.offered_option_ids.is_empty() {
                    out.block(
                        Step::UsedOn,
                        format!("used_on[{i}].offered_option_ids"),
                        "used_on_offers_empty",
                    );
                }
                for (j, id) in u.offered_option_ids.iter().enumerate() {
                    if !option_ids.contains(id.as_str()) {
                        out.block(
                            Step::UsedOn,
                            format!("used_on[{i}].offered_option_ids[{j}]"),
                            "used_on_offers_unknown",
                        );
                    }
                }
                u.offered_option_ids
                    .iter()
                    .filter(|id| option_ids.contains(id.as_str()))
                    .count()
            };
            if let Some(p) = u.pick {
                if pick_problem(p, offered).is_some() {
                    out.block(
                        Step::UsedOn,
                        format!("used_on[{i}].pick"),
                        "used_on_pick_invalid",
                    );
                }
            }
        }
        if list || doc.amount.is_none() {
            continue;
        }
        let drink = ctx.drinks.get(&u.item_id);
        for (k, s) in u.sizes.iter().enumerate() {
            let at = format!("used_on[{i}].sizes[{k}]");
            if drink.is_some_and(|dr| !dr.size_labels.contains(&s.label)) {
                out.block(Step::UsedOn, format!("{at}.label"), "size_unknown");
            }
            for (name, x) in [("start", s.start), ("max", s.max)] {
                if x.is_some_and(|x| too_fine(d, x)) {
                    out.block(Step::UsedOn, format!("{at}.{name}"), "amount_too_precise");
                }
            }
            let Some(r) = rule else { continue };
            let inside = |x: f64| x.is_finite() && (r.min..=r.max).contains(&dose::to_ticks(d, x));
            if s.start.is_some_and(|x| !inside(x)) {
                out.block(Step::UsedOn, format!("{at}.start"), "size_start_outside");
            }
            if s.max.is_some_and(|x| !inside(x)) {
                out.block(Step::UsedOn, format!("{at}.max"), "size_max_outside");
            }
            let begins = s.start.map_or(r.default, |x| dose::to_ticks(d, x));
            if s.max
                .is_some_and(|x| inside(x) && dose::to_ticks(d, x) < begins)
            {
                out.block(Step::UsedOn, format!("{at}.max"), "size_max_below_start");
            }
        }
        if let Some(stops) = &u.stops {
            levels_step(
                out,
                Step::UsedOn,
                &format!("used_on[{i}].stops"),
                stops,
                rule,
                d,
            );
        }
    }
    if doc.amount.is_some() && !list {
        for (b, br) in doc.branches.iter().enumerate() {
            levels_step(
                out,
                Step::UsedOn,
                &format!("branches[{b}].stops"),
                &br.stops,
                rule,
                d,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choice::doc::{ChoiceOption, StockRule, UsedOn};

    fn option(id: &str, name: &str) -> ChoiceOption {
        ChoiceOption {
            id: id.into(),
            name: name.into(),
            name_ar: None,
            price: 0,
            is_active: true,
            staff_default: false,
            pours_ingredient_id: None,
            takes_out_ingredient_id: None,
            recipe: Vec::new(),
            sale_record: None,
        }
    }

    fn list_doc() -> ChoiceDoc {
        ChoiceDoc {
            id: None,
            revision: None,
            name: "Syrup".into(),
            name_ar: None,
            kind: ChoiceKind::List,
            template: None,
            owner_item_id: None,
            is_active: true,
            sort: 0,
            pick: Some(PickRule {
                min: 0,
                max: Some(1),
            }),
            amount: None,
            stock: StockRule {
                effect: StockEffect::None,
                category_id: None,
            },
            options: vec![option("o1", "Vanilla"), option("o2", "Caramel")],
            used_on: Vec::new(),
            branches: Vec::new(),
            prices: Vec::new(),
            facts: None,
        }
    }

    fn codes(doc: &ChoiceDoc) -> Vec<String> {
        check(doc, &CheckContext::default())
            .into_iter()
            .map(|p| p.code)
            .collect()
    }

    #[test]
    fn a_plain_list_has_nothing_to_say() {
        assert!(check(&list_doc(), &CheckContext::default()).is_empty());
    }

    #[test]
    fn duplicate_option_names_ignore_case_and_blame_the_later_one() {
        let mut d = list_doc();
        d.options[1].name = " vanilla ".into();
        let p = check(&d, &CheckContext::default());
        assert_eq!(p.len(), 1);
        assert_eq!(
            (p[0].code.as_str(), p[0].field.as_str()),
            ("option_name_duplicate", "options[1].name")
        );
    }

    #[test]
    fn blocking_problems_come_before_warnings() {
        let mut d = list_doc();
        d.stock.effect = StockEffect::Recipe;
        d.name = String::new();
        let ctx = CheckContext {
            inventory_on: true,
            ..CheckContext::default()
        };
        let p = check(&d, &ctx);
        assert_eq!(p[0].code, "name_required");
        assert!(p[0].blocking);
        assert_eq!(p[1].code, "stock_no_ingredients");
        assert!(!p[1].blocking);
    }

    #[test]
    fn a_replace_choice_needs_a_single_pick() {
        let mut d = list_doc();
        d.stock = StockRule {
            effect: StockEffect::Replace,
            category_id: None,
        };
        d.pick = Some(PickRule { min: 0, max: None });
        let c = codes(&d);
        assert!(c.contains(&"replace_needs_single".to_string()), "{c:?}");
        assert!(c.contains(&"stock_category_required".to_string()), "{c:?}");
    }

    #[test]
    fn a_size_ceiling_under_its_start_is_named() {
        let mut d = list_doc();
        d.kind = ChoiceKind::Amount;
        d.options.clear();
        d.pick = None;
        d.amount = Some(AmountRule {
            min: 0.0,
            max: 30.0,
            step: 1.0,
            start: 18.0,
            unit: Some("g".into()),
            unit_ar: None,
            if_untouched: Untouched::SellStart,
            stops: Vec::new(),
            price_per_unit: 0,
            unit_recipe: Vec::new(),
            unit_option_id: None,
        });
        d.used_on.push(UsedOn {
            item_id: "i1".into(),
            sort: 0,
            offers_all: true,
            offered_option_ids: Vec::new(),
            pick: None,
            sizes: vec![crate::choice::doc::SizeSetting {
                label: "Single".into(),
                start: None,
                max: Some(10.0),
            }],
            stops: None,
            item_name: None,
            item_name_ar: None,
            category_id: None,
            size_labels: Vec::new(),
        });
        assert_eq!(codes(&d), vec!["size_max_below_start".to_string()]);
    }
}
