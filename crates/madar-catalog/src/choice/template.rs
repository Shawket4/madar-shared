//! The five starting points of a new choice (design §4 step 1, D10): which of
//! them fit the shop (and the drink the editor was opened from), and the
//! document each one starts.

use serde::{Deserialize, Serialize};

use super::context::{CategoryFacts, DrinkFacts, TemplateContext};
use super::doc::{
    AmountRule, ChoiceDoc, ChoiceKind, ChoiceOption, Level, PickRule, RecipeLine, StockEffect,
    StockRule, TemplateKey, Untouched, UsedOn,
};
use crate::dose;

/// One template as the editor offers it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TemplateOffer {
    pub key: TemplateKey,
    pub kind: ChoiceKind,
    /// It can be used here.
    pub fits: bool,
    /// Why not, as a code the clients word (`choices.template.why.<code>`):
    /// `no_milk_category`, `no_bean_category`, `drink_has_no_milk`,
    /// `drink_has_no_beans`. Absent when it fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The new document it starts (no id, no revision, no `used_on` unless
    /// opened from a drink: then that drink). Absent when it does not fit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<ChoiceDoc>,
}

/// Every template, in [`TemplateKey::ALL`] order, with whether it fits.
#[must_use]
pub fn offers(ctx: &TemplateContext) -> Vec<TemplateOffer> {
    TemplateKey::ALL
        .into_iter()
        .map(|key| {
            let (fits, reason, doc) = match build(key, ctx) {
                Ok(doc) => (true, None, Some(doc)),
                Err(why) => (false, Some(why.to_string()), None),
            };
            TemplateOffer {
                key,
                kind: key.kind(),
                fits,
                reason,
                doc,
            }
        })
        .collect()
}

/// The document `key` starts, or `None` when it does not fit.
#[must_use]
pub fn fill(key: TemplateKey, ctx: &TemplateContext) -> Option<ChoiceDoc> {
    build(key, ctx).ok()
}

/// The first category with this slug that has an ingredient.
fn category<'a>(ctx: &'a TemplateContext, slug: &str) -> Option<&'a CategoryFacts> {
    ctx.categories
        .iter()
        .find(|c| c.slug == slug && !c.ingredients.is_empty())
}

/// The document `key` starts here, or the reason it does not fit.
fn build(key: TemplateKey, ctx: &TemplateContext) -> Result<ChoiceDoc, &'static str> {
    let mut doc = match key {
        TemplateKey::Milk => swap(
            ctx,
            "milk",
            "Milk",
            "اللبن",
            key,
            "no_milk_category",
            "drink_has_no_milk",
        )?,
        TemplateKey::Beans => swap(
            ctx,
            "coffee_bean",
            "Coffee beans",
            "البن",
            key,
            "no_bean_category",
            "drink_has_no_beans",
        )?,
        TemplateKey::Extras => {
            let mut d = blank(key, "Extras", "إضافات", ChoiceKind::List);
            d.pick = Some(PickRule { min: 0, max: None });
            d.stock = StockRule {
                effect: StockEffect::Recipe,
                category_id: None,
            };
            d
        }
        TemplateKey::Sugar => sugar(),
        TemplateKey::Espresso => espresso(ctx)?,
    };
    if let Some(drink) = &ctx.drink {
        doc.used_on.push(used_on(drink));
    }
    Ok(doc)
}

fn blank(key: TemplateKey, name: &str, name_ar: &str, kind: ChoiceKind) -> ChoiceDoc {
    ChoiceDoc {
        id: None,
        revision: None,
        name: name.to_string(),
        name_ar: Some(name_ar.to_string()),
        kind,
        template: Some(key),
        owner_item_id: None,
        is_active: true,
        sort: 0,
        pick: None,
        amount: None,
        stock: StockRule {
            effect: StockEffect::None,
            category_id: None,
        },
        options: Vec::new(),
        used_on: Vec::new(),
        branches: Vec::new(),
        prices: Vec::new(),
        facts: None,
    }
}

fn used_on(drink: &DrinkFacts) -> UsedOn {
    UsedOn {
        item_id: drink.item_id.clone(),
        sort: 0,
        offers_all: true,
        offered_option_ids: Vec::new(),
        pick: None,
        sizes: Vec::new(),
        stops: None,
        item_name: Some(drink.name.clone()),
        item_name_ar: None,
        category_id: None,
        size_labels: drink.size_labels.clone(),
    }
}

/// Milk and beans: one option per ingredient of the category, each pouring
/// its own in place of the drink's. Option ids are left empty: the server
/// makes them (this crate has no rng).
fn swap(
    ctx: &TemplateContext,
    slug: &str,
    name: &str,
    name_ar: &str,
    key: TemplateKey,
    no_category: &'static str,
    no_line: &'static str,
) -> Result<ChoiceDoc, &'static str> {
    let cat = category(ctx, slug).ok_or(no_category)?;
    if let Some(drink) = &ctx.drink {
        if !drink
            .recipe
            .iter()
            .any(|l| l.category_id.as_deref() == Some(cat.id.as_str()))
        {
            return Err(no_line);
        }
    }
    let mut d = blank(key, name, name_ar, ChoiceKind::List);
    d.pick = Some(PickRule {
        min: 0,
        max: Some(1),
    });
    d.stock = StockRule {
        effect: StockEffect::Replace,
        category_id: Some(cat.id.clone()),
    };
    d.options = cat
        .ingredients
        .iter()
        .map(|i| ChoiceOption {
            id: String::new(),
            name: i.name.clone(),
            name_ar: i.name_ar.clone(),
            price: 0,
            is_active: true,
            staff_default: false,
            pours_ingredient_id: Some(i.id.clone()),
            takes_out_ingredient_id: None,
            recipe: Vec::new(),
            sale_record: None,
        })
        .collect();
    Ok(d)
}

fn sugar() -> ChoiceDoc {
    let preset = dose::sugar_preset();
    let n = |t| dose::from_ticks(preset.decimals, t);
    let mut d = blank(TemplateKey::Sugar, "Sugar", "السكر", ChoiceKind::Amount);
    d.amount = Some(AmountRule {
        min: n(preset.min),
        max: n(preset.max),
        step: n(preset.step),
        start: n(preset.default),
        unit: preset.unit.clone(),
        unit_ar: preset.unit_ar.clone(),
        if_untouched: Untouched::SellNone,
        stops: preset
            .stops
            .iter()
            .map(|s| Level {
                label: s.label.clone(),
                label_ar: s.label_ar.clone(),
                amount: n(s.amount),
            })
            .collect(),
        price_per_unit: 0,
        unit_recipe: Vec::new(),
        unit_option_id: None,
    });
    d
}

fn espresso(ctx: &TemplateContext) -> Result<ChoiceDoc, &'static str> {
    let cat = category(ctx, "coffee_bean").ok_or("no_bean_category")?;
    let unit_recipe = cat
        .ingredients
        .first()
        .filter(|i| i.unit == "g")
        .map(|i| RecipeLine {
            ingredient_id: i.id.clone(),
            quantity: 1.0,
            size_label: None,
        })
        .into_iter()
        .collect();
    let mut d = blank(
        TemplateKey::Espresso,
        "Espresso",
        "إسبريسو",
        ChoiceKind::Amount,
    );
    d.stock = StockRule {
        effect: StockEffect::Recipe,
        category_id: None,
    };
    d.amount = Some(AmountRule {
        min: 0.0,
        max: 30.0,
        step: 0.5,
        start: 18.0,
        unit: Some("g".into()),
        unit_ar: Some("جم".into()),
        if_untouched: Untouched::SellStart,
        stops: Vec::new(),
        price_per_unit: 0,
        unit_recipe,
        unit_option_id: None,
    });
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choice::context::{DrinkLine, IngredientFacts};

    fn ing(id: &str, name: &str, unit: &str) -> IngredientFacts {
        IngredientFacts {
            id: id.into(),
            name: name.into(),
            name_ar: None,
            unit: unit.into(),
        }
    }

    fn shop() -> TemplateContext {
        TemplateContext {
            categories: vec![
                CategoryFacts {
                    id: "cm".into(),
                    slug: "milk".into(),
                    name: "Milk".into(),
                    ingredients: vec![ing("whole", "Whole", "ml"), ing("oat", "Oat", "ml")],
                },
                CategoryFacts {
                    id: "cb".into(),
                    slug: "coffee_bean".into(),
                    name: "Beans".into(),
                    ingredients: vec![ing("house", "House", "g")],
                },
            ],
            drink: None,
        }
    }

    fn drink(category: &str) -> DrinkFacts {
        DrinkFacts {
            item_id: "latte".into(),
            name: "Latte".into(),
            size_labels: vec!["Small".into()],
            recipe: vec![DrinkLine {
                ingredient_id: "x".into(),
                category_id: Some(category.into()),
                quantity: 1.0,
                size_label: None,
            }],
        }
    }

    #[test]
    fn milk_has_one_option_per_ingredient_with_empty_ids() {
        let d = fill(TemplateKey::Milk, &shop()).unwrap();
        assert_eq!(d.options.len(), 2);
        assert!(d.options.iter().all(|o| o.id.is_empty()));
        assert_eq!(d.options[1].pours_ingredient_id.as_deref(), Some("oat"));
        assert_eq!(d.stock.category_id.as_deref(), Some("cm"));
    }

    #[test]
    fn milk_does_not_fit_a_drink_without_milk() {
        let mut ctx = shop();
        ctx.drink = Some(drink("cb"));
        let o = offers(&ctx);
        assert!(!o[0].fits);
        assert_eq!(o[0].reason.as_deref(), Some("drink_has_no_milk"));
        assert!(o[1].fits, "the beans fit it");
        assert_eq!(o[1].doc.as_ref().unwrap().used_on[0].item_id, "latte");
    }

    #[test]
    fn a_shop_with_no_categories_still_gets_extras_and_sugar() {
        let o = offers(&TemplateContext::default());
        let fits: Vec<bool> = o.iter().map(|o| o.fits).collect();
        assert_eq!(fits, vec![false, false, true, true, false]);
        assert_eq!(o[0].reason.as_deref(), Some("no_milk_category"));
        assert_eq!(o[4].reason.as_deref(), Some("no_bean_category"));
    }

    #[test]
    fn sugar_is_the_preset_in_real_units() {
        let d = fill(TemplateKey::Sugar, &TemplateContext::default()).unwrap();
        let a = d.amount.unwrap();
        assert_eq!((a.min, a.max, a.step, a.start), (0.0, 4.0, 0.5, 0.0));
        assert_eq!(
            a.stops.iter().map(|l| l.amount).collect::<Vec<_>>(),
            vec![0.0, 0.5, 1.0, 2.0]
        );
        assert_eq!(a.if_untouched, Untouched::SellNone);
    }

    #[test]
    fn espresso_deducts_a_gram_of_the_first_bean_only_in_grams() {
        let d = fill(TemplateKey::Espresso, &shop()).unwrap();
        assert_eq!(d.amount.unwrap().unit_recipe[0].ingredient_id, "house");
        let mut ctx = shop();
        ctx.categories[1].ingredients[0].unit = "kg".into();
        let d = fill(TemplateKey::Espresso, &ctx).unwrap();
        assert!(d.amount.unwrap().unit_recipe.is_empty());
    }
}
