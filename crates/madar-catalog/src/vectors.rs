//! The vector file this crate is pinned by, as bytes, and its shape.
//!
//! `catalog_vectors.json` is written by MadarRust's
//! `tests/catalog_pricing_tests.rs` from the SERVER's behaviour: a fixture
//! catalogue seeded in Postgres, every case priced by the server's order path
//! BEFORE the pricing moved here (the backend keeps that capture as its own
//! pin), the [`CatalogView`] its loader builds, and the feed rows the server
//! serves a till for the same catalogue. The POS core reads the same bytes
//! through its menu mirror.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::price::{PriceError, PricedLine, Selection};
use crate::view::{CatalogView, ItemView, OptionView};

/// `catalog_vectors.json`.
pub const CATALOG: &str = include_str!("../vectors/catalog_vectors.json");

/// `staff_input_vectors.json`: `staff::vectors::StaffInputVector`s.
pub const STAFF_INPUT: &str = include_str!("../vectors/staff_input_vectors.json");

/// `combo_vectors.json` (hand-computed): [`crate::combo::quote`],
/// [`crate::combo::available`], [`crate::combo::resolve_sell`].
pub const COMBO: &str = include_str!("../vectors/combo_vectors.json");

/// `deal_vectors.json` (hand-computed): [`crate::deal`].
pub const DEAL: &str = include_str!("../vectors/deal_vectors.json");

/// `dose_vectors.json` (hand-computed): [`crate::dose`].
pub const DOSE: &str = include_str!("../vectors/dose_vectors.json");

/// `sale_window_vectors.json` (hand-authored): [`crate::sale_window`].
pub const SALE_WINDOW: &str = include_str!("../vectors/sale_window_vectors.json");

/// `follow_vectors.json` (hand-computed; its first case is the server's
/// capture of `latte_shot_follows_decaf`): [`crate::follow`].
pub const FOLLOW: &str = include_str!("../vectors/follow_vectors.json");

/// `combo_menu_vectors.json` (hand-computed): [`crate::combo::choice_extra`].
pub const COMBO_MENU: &str = include_str!("../vectors/combo_menu_vectors.json");

/// `menu_order_vectors.json` (hand-computed): [`crate::order`] — the name
/// resolution, the categories' order and the items' order.
pub const MENU_ORDER: &str = include_str!("../vectors/menu_order_vectors.json");

/// `category_image_vectors.json` (hand-written): [`crate::category_image`] —
/// the name gate, the contents gate and the resolution order of a menu
/// category's picture.
pub const CATEGORY_IMAGE: &str = include_str!("../vectors/category_image_vectors.json");

/// `combined_category_vectors.json` (hand-computed): [`crate::combined`] —
/// which combined categories a branch lists and is offered, their order,
/// what each contains, its picture and the till's category row.
pub const COMBINED_CATEGORY: &str = include_str!("../vectors/combined_category_vectors.json");

/// `choice_vectors.json` (hand-written): [`crate::choice`] — every problem
/// code of `check`, the templates' offers and documents, the preview sheets.
pub const CHOICE: &str = include_str!("../vectors/choice_vectors.json");

/// One case of `follow_vectors.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FollowVector {
    pub name: String,
    pub about: String,
    pub lines: Vec<crate::follow::DrinkLine>,
    pub families: Vec<String>,
    pub expect_lines: Vec<crate::follow::DrinkLine>,
    pub expect_followed: Vec<crate::follow::Followed>,
}

/// The vector file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vectors {
    pub about: String,
    /// Every option of the fixture catalogue, as the server's loader builds it.
    pub options: Vec<OptionView>,
    /// The same options as a till receives them: the `addon_item` feed rows.
    pub addon_items: Vec<Value>,
    pub items: Vec<ItemFixture>,
    pub cases: Vec<Case>,
}

/// One fixture item: its view as the server's loader builds it, and its
/// `/menu-items?full=true` row as a till receives it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemFixture {
    pub key: String,
    pub view: ItemView,
    pub menu_item: Value,
}

/// One priced line.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    pub name: String,
    /// [`ItemFixture::key`].
    pub item: String,
    /// `line` = [`crate::price_line`], the only part since combos were removed
    /// (2026-09-25; `component` priced a combo's component with
    /// [`crate::price_options`]). The field stays so no case's shape moves.
    pub part: String,
    pub selection: Selection,
    pub expected: Expected,
}

/// What the server answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expected {
    Line(PricedLine),
    Error(PriceError),
}

impl Vectors {
    pub fn load() -> Self {
        serde_json::from_str(CATALOG).expect("catalog_vectors.json parses")
    }

    pub fn item(&self, key: &str) -> &ItemFixture {
        self.items
            .iter()
            .find(|i| i.key == key)
            .unwrap_or_else(|| panic!("no fixture item {key}"))
    }

    /// The loader's view of the item `key`, with every option.
    pub fn view(&self, key: &str) -> CatalogView {
        CatalogView {
            item: self.item(key).view.clone(),
            options: self.options.clone(),
        }
    }
}

/// What the rule answers for `case` over `view`, in the vector's shape.
pub fn run(view: &CatalogView, case: &Case) -> Expected {
    crate::price_line(view, &case.selection)
        .map(Expected::Line)
        .unwrap_or_else(Expected::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_prices_as_the_server_did() {
        let v = Vectors::load();
        assert!(v.cases.len() >= 40, "{} cases", v.cases.len());
        for case in &v.cases {
            assert_eq!(
                run(&v.view(&case.item), case),
                case.expected,
                "{}",
                case.name
            );
        }
    }

    #[test]
    fn the_feed_rows_rebuild_the_loaders_view() {
        let v = Vectors::load();
        for item in &v.items {
            let from_feed = crate::feed::view_of(&item.menu_item, &v.addon_items)
                .unwrap_or_else(|| panic!("{}: the feed row has no pricing", item.key));
            assert_eq!(from_feed, v.view(&item.key), "{}", item.key);
        }
    }

    #[test]
    fn the_drift_cases_price_as_the_server_does() {
        // Discovery M4 / M5, as the vectors state them (the till used to
        // charge the figure in the comment).
        let v = Vectors::load();
        let line = |name: &str| match &v.cases.iter().find(|c| c.name == name).unwrap().expected {
            Expected::Line(l) => l.clone(),
            other => panic!("{name}: {other:?}"),
        };
        // M4a: an explicit swap group — green over the recipe's black (was 700).
        assert_eq!(line("tea_cup_green").options.option_total, 400);
        // ... and the recipe's own black costs nothing (was 300).
        assert_eq!(line("tea_cup_black_is_the_recipe").options.option_total, 0);
        // M4b: an option sharing the recipe's milk is the recipe's (was 300).
        assert_eq!(
            line("latte_barista_whole_shares_the_recipe_milk")
                .options
                .option_total,
            0
        );
        // M4c: a swap group picked twice keeps the last pick, once (was 650).
        let c = line("vlatte_two_vanilla_and_a_caramel");
        assert_eq!((c.options.options.len(), c.options.option_total), (1, 50));
        // M5: a sizeless line is the branch's item price (was the lowest size).
        assert_eq!(
            line("latte_no_size_is_the_branch_item_price").unit_price,
            3500
        );
    }
}

#[cfg(test)]
mod choice_tests {
    use std::collections::BTreeSet;

    use serde_json::{json, Value};

    use super::CHOICE;
    use crate::choice::{
        check, fill, offers, preview, CheckContext, ChoiceDoc, PreviewSheets, Problem,
        TemplateContext, TemplateOffer,
    };

    /// JSON merge patch (RFC 7386): objects merge, `null` deletes, anything
    /// else (arrays included) replaces.
    fn merge(target: &mut Value, patch: &Value) {
        let Value::Object(p) = patch else {
            *target = patch.clone();
            return;
        };
        if !target.is_object() {
            *target = json!({});
        }
        let t = target.as_object_mut().unwrap();
        for (k, v) in p {
            if v.is_null() {
                t.remove(k);
            } else {
                merge(t.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
    }

    fn file() -> Value {
        serde_json::from_str(CHOICE).expect("choice_vectors.json parses")
    }

    /// Every code the contract lists, so a vector file that drops one fails.
    const CODES: [&str; 50] = [
        "name_required",
        "name_too_long",
        "kind_locked",
        "options_empty",
        "option_name_required",
        "option_name_duplicate",
        "option_id_taken",
        "option_price_negative",
        "option_price_too_high",
        "pick_min_negative",
        "pick_max_below_one",
        "pick_min_above_max",
        "pick_min_above_options",
        "replace_needs_single",
        "amount_missing",
        "amount_range_invalid",
        "amount_step_invalid",
        "amount_start_outside",
        "amount_too_precise",
        "amount_unit_too_long",
        "level_label_required",
        "level_outside",
        "level_duplicate",
        "levels_too_many",
        "price_per_unit_negative",
        "stock_replace_on_amount",
        "stock_category_required",
        "stock_category_unknown",
        "pour_required",
        "pour_outside_category",
        "recipe_quantity_invalid",
        "recipe_line_duplicate",
        "stock_no_ingredients",
        "doubles_up",
        "drink_has_no_target",
        "untouched_sell_none_with_start",
        "used_on_duplicate",
        "used_on_offers_empty",
        "used_on_offers_unknown",
        "used_on_pick_invalid",
        "owner_mismatch",
        "size_unknown",
        "size_start_outside",
        "size_max_outside",
        "size_max_below_start",
        "prices_option_unknown",
        "prices_price_invalid",
        "prices_channel_unknown",
        "prices_scope_required",
        "prices_duplicate",
    ];

    #[test]
    fn every_check_case_answers_as_pinned() {
        let f = file();
        let mut seen = BTreeSet::new();
        for c in f["checks"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let mut doc = f["bases"][c["base"].as_str().unwrap()].clone();
            merge(&mut doc, &c["patch"]);
            let mut ctx = f["context"].clone();
            if let Some(p) = c.get("ctx_patch") {
                merge(&mut ctx, p);
            }
            let doc: ChoiceDoc =
                serde_json::from_value(doc).unwrap_or_else(|e| panic!("{name}: {e}"));
            let ctx: CheckContext =
                serde_json::from_value(ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            let want: Vec<Problem> = serde_json::from_value(c["expect"].clone()).unwrap();
            assert_eq!(check(&doc, &ctx), want, "{name}");
            seen.extend(want.into_iter().map(|p| p.code));
        }
        let missing: Vec<&str> = CODES.into_iter().filter(|c| !seen.contains(*c)).collect();
        assert!(missing.is_empty(), "no check case for {missing:?}");
        let extra: Vec<&String> = seen
            .iter()
            .filter(|c| !CODES.contains(&c.as_str()))
            .collect();
        assert!(extra.is_empty(), "codes outside the contract: {extra:?}");
    }

    #[test]
    fn every_template_case_offers_and_fills_as_pinned() {
        let f = file();
        for c in f["templates"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let ctx: TemplateContext = serde_json::from_value(c["ctx"].clone()).unwrap();
            let want: Vec<TemplateOffer> = serde_json::from_value(c["expect"].clone())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let got = offers(&ctx);
            assert_eq!(got, want, "{name}");
            // `fill` agrees with `offers`.
            for o in &got {
                assert_eq!(fill(o.key, &ctx), o.doc, "{name}: fill {:?}", o.key);
            }
            // What a template starts says only what the pinned list says.
            let check_ctx = CheckContext {
                inventory_on: true,
                categories: ctx.categories.clone(),
                drinks: ctx
                    .drink
                    .iter()
                    .map(|d| (d.item_id.clone(), d.clone()))
                    .collect(),
                ..CheckContext::default()
            };
            for o in got
                .iter()
                .filter_map(|o| o.doc.as_ref().map(|d| (o.key, d)))
            {
                let codes: Vec<String> =
                    check(o.1, &check_ctx).into_iter().map(|p| p.code).collect();
                let key = o.0.as_str();
                let pinned: Vec<String> = c["problems"]
                    .get(key)
                    .map(|v| serde_json::from_value(v.clone()).unwrap())
                    .unwrap_or_default();
                assert_eq!(codes, pinned, "{name}: the {key} template's problems");
            }
        }
    }

    #[test]
    fn every_preview_case_shows_as_pinned() {
        let f = file();
        for c in f["previews"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let doc: ChoiceDoc = serde_json::from_value(c["doc"].clone()).unwrap();
            let want: PreviewSheets = serde_json::from_value(c["expect"].clone())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(preview(&doc, c["lang"].as_str().unwrap()), want, "{name}");
        }
    }
}
