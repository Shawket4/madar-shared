//! The choice document: one choice (a `modifier_groups` row) with everything
//! that belongs to it, as the dashboards edit it and the server saves it in
//! ONE request (`GET|PUT /choices/{id}`, `POST /choices`,
//! `POST /choices/preview`).
//!
//! The JSON of these types IS the API's JSON: the server serves and reads
//! them as they are (`utoipa` feature: their OpenAPI schemas), the web reads
//! the same shapes through the wasm (`tsify`), and Flutter through the
//! generated client. Ids are strings (uuids), money is piastres, amounts on
//! the dial and recipe quantities are real numbers (a dose's ticks are the
//! server's business).
//!
//! Words, kept apart from the storage they map onto:
//! - [`ChoiceKind::List`] is a group without an amount (`amount_max IS NULL`),
//!   [`ChoiceKind::Amount`] a dose group;
//! - [`StockEffect`] `none` / `recipe` / `replace` is the stored `effect`
//!   `none` / `adds` / `swaps`;
//! - [`PickRule`] `{min, max}` is `min_selections` / `max_selections`; the
//!   stored `selection_type` and `is_required` are mirrors the server writes;
//! - [`ChoiceOption::staff_default`] is `modifier_options.is_default` (the
//!   staff-drink allowance of a required list; it preselects nothing);
//! - [`ChoiceOption::pours_ingredient_id`] is `replaces_ingredient_id`,
//!   [`ChoiceOption::takes_out_ingredient_id`] is `removes_ingredient_id`,
//!   [`ChoiceOption::sale_record`] is `legacy_source`.

use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}

/// What kind of choice it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum ChoiceKind {
    /// Pick from a list (milk, syrups, toppings, "no ice").
    List,
    /// An amount on a dial (espresso grams, sugar spoons): one hidden unit
    /// option sold in a quantity.
    Amount,
}

/// The template a choice was started from. Provenance only
/// (`modifier_groups.template_key`); it never changes behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum TemplateKey {
    Milk,
    Beans,
    Extras,
    Sugar,
    Espresso,
}

impl TemplateKey {
    /// Every template, in the order the editor offers them.
    pub const ALL: [TemplateKey; 5] = [
        TemplateKey::Milk,
        TemplateKey::Beans,
        TemplateKey::Extras,
        TemplateKey::Sugar,
        TemplateKey::Espresso,
    ];

    /// The stored key (`modifier_groups.template_key`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            TemplateKey::Milk => "milk",
            TemplateKey::Beans => "beans",
            TemplateKey::Extras => "extras",
            TemplateKey::Sugar => "sugar",
            TemplateKey::Espresso => "espresso",
        }
    }

    /// The kind of choice the template makes.
    #[must_use]
    pub fn kind(self) -> ChoiceKind {
        match self {
            TemplateKey::Milk | TemplateKey::Beans | TemplateKey::Extras => ChoiceKind::List,
            TemplateKey::Sugar | TemplateKey::Espresso => ChoiceKind::Amount,
        }
    }

    /// The key a stored value names; `None` for anything else.
    #[must_use]
    pub fn parse(s: &str) -> Option<TemplateKey> {
        TemplateKey::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// What leaves stock when the choice is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum StockEffect {
    /// Nothing: a note or a price only (stored `none`).
    None,
    /// Each option uses its own recipe (stored `adds`).
    Recipe,
    /// Each option replaces the drink's ingredient of one category, pouring
    /// its own (stored `swaps`). Never on an amount.
    Replace,
}

impl StockEffect {
    /// The stored `modifier_groups.effect`.
    #[must_use]
    pub fn stored(self) -> &'static str {
        match self {
            StockEffect::None => "none",
            StockEffect::Recipe => "adds",
            StockEffect::Replace => "swaps",
        }
    }

    /// The effect a stored value names; an unknown or missing one reads as
    /// [`StockEffect::Recipe`] (the column's default).
    #[must_use]
    pub fn from_stored(s: Option<&str>) -> StockEffect {
        match s {
            Some("none") => StockEffect::None,
            Some("swaps") => StockEffect::Replace,
            _ => StockEffect::Recipe,
        }
    }
}

/// Stock: the effect, and the ingredient category a `replace` swaps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockRule {
    pub effect: StockEffect,
    /// The ingredient category a `replace` choice swaps (`swap_category_id`).
    /// Required for `replace`, absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
}

/// How many options the customer may pick. Required = `min >= 1`; single =
/// `max == 1`; `max` absent = no cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PickRule {
    pub min: i32,
    #[serde(default)]
    pub max: Option<i32>,
}

impl PickRule {
    /// A stored group's rule, read exactly as the till and the staff comp
    /// read it: `min = max(min, 1 if required)`, `max = 1 if single else max`.
    #[must_use]
    pub fn from_stored(
        selection_type: &str,
        min_selections: i32,
        max_selections: Option<i32>,
        is_required: bool,
    ) -> PickRule {
        let min = if is_required {
            min_selections.max(1)
        } else {
            min_selections
        };
        let max = if selection_type == "single" {
            Some(1)
        } else {
            max_selections
        };
        PickRule { min, max }
    }

    /// The stored mirrors `(selection_type, is_required)` of this rule.
    #[must_use]
    pub fn mirrors(self) -> (&'static str, bool) {
        (
            if self.max == Some(1) {
                "single"
            } else {
                "multi"
            },
            self.min >= 1,
        )
    }
}

/// What an amount choice sells when the teller does not touch the dial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Untouched {
    /// The starting amount is sold (stored `amount_optional = false`).
    SellStart,
    /// Nothing is sold: the amount is a request (sugar). Stored
    /// `amount_optional = true`.
    SellNone,
}

/// A named level on the dial ("Mazboot" at 1 tsp). Real units, like every
/// amount of the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Level {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_ar: Option<String>,
    pub amount: f64,
}

/// One ingredient line of an option's recipe (or of the amount's unit).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// `ChoiceRecipeLine` in TypeScript: the view's `RecipeLine` is exported too.
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "ChoiceRecipeLine")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecipeLine {
    pub ingredient_id: String,
    /// In the ingredient's own unit (`recipe_lines.quantity`).
    pub quantity: f64,
    /// The size this line is for; absent = every size without a line of its
    /// own (`recipe_lines.size_label`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_label: Option<String>,
}

/// The rule of an amount choice. Decimals are not stated: they follow the
/// numbers (any tenth → 1, else 0; a hundredth is an error).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AmountRule {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Where the dial starts (stored `amount_default`).
    pub start: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_ar: Option<String>,
    pub if_untouched: Untouched,
    /// The choice's own named levels (the organisation's).
    #[serde(default)]
    pub stops: Vec<Level>,
    /// The price of ONE unit, piastres (the unit option's price).
    #[serde(default)]
    pub price_per_unit: i64,
    /// What ONE unit deducts (the unit option's recipe).
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(type = "ChoiceRecipeLine[]"))]
    pub unit_recipe: Vec<RecipeLine>,
    /// The hidden unit option's id (read only; the server creates and keeps
    /// it). Absent on a choice not saved yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_option_id: Option<String>,
}

/// How an option is recorded on the sale (`legacy_source`). Set when the
/// option is made and never changed: `addon` for every new option.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum SaleRecord {
    Addon,
    Optional,
}

/// One option of a list choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ChoiceOption {
    /// The option's id. The CLIENT makes the id of a new option (a v4 uuid),
    /// so prices and allow-lists in the same document can name it. It equals
    /// the old add-on id: tills send it, history keys on it.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    /// Piastres.
    #[serde(default)]
    pub price: i64,
    #[serde(default = "yes")]
    pub is_active: bool,
    /// The staff-drink allowance of a required list (`is_default`).
    #[serde(default)]
    pub staff_default: bool,
    /// What a `replace` option pours (`replaces_ingredient_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pours_ingredient_id: Option<String>,
    /// "Without cashews": the drink's own lines of it are not deducted
    /// (`removes_ingredient_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes_out_ingredient_id: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(type = "ChoiceRecipeLine[]"))]
    pub recipe: Vec<RecipeLine>,
    /// Read only. Absent on a new option (it will be `addon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sale_record: Option<SaleRecord>,
}

/// A size's own start and ceiling on a drink (amount choices).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SizeSetting {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// One drink the choice is on, and what differs there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UsedOn {
    pub item_id: String,
    /// Where the choice sits among the drink's choices.
    #[serde(default)]
    pub sort: i32,
    /// Every live option, future ones included. False: only
    /// [`Self::offered_option_ids`].
    #[serde(default = "yes")]
    pub offers_all: bool,
    #[serde(default)]
    pub offered_option_ids: Vec<String>,
    /// The drink's own pick rule; absent = the choice's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<PickRule>,
    /// Amount choices: a size's own start and ceiling.
    #[serde(default)]
    pub sizes: Vec<SizeSetting>,
    /// Amount choices: the drink's own levels; absent = the branch's, else
    /// the choice's. `Some([])` names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<Vec<Level>>,
    /// Read only, for the editor's table: the drink's name, its Arabic name,
    /// its category and its size labels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_name_ar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
    #[serde(default)]
    pub size_labels: Vec<String>,
}

/// A branch's own levels on an amount choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BranchSetting {
    pub branch_id: String,
    pub stops: Vec<Level>,
}

/// An option's price or availability at a branch, on a channel, or both
/// (`menu_price_overrides`, `target_type = 'modifier_option'`): branch_channel
/// > branch > channel > the option's own price.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct OptionPrice {
    pub option_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_id: Option<String>,
    /// `in_mall` | `outside` | `umbrella` | `pickup`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// Piastres; absent = the option's own price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    /// Absent = available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_available: Option<bool>,
}

/// Facts the server states about a saved choice. Read only: ignored on save.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ChoiceFacts {
    /// An option of it has been sold: the kind is fixed (D3).
    #[serde(default)]
    pub sold: bool,
    /// The type old tills see (`legacy_addon_type`), written by the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub till_type: Option<String>,
    /// A drink's private "Options" set from before choices (its options are
    /// optional fields). Opens like any choice, on one drink only.
    #[serde(default)]
    pub legacy_private: bool,
}

/// One choice and everything that belongs to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ChoiceDoc {
    /// Absent on a choice not saved yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Opaque. A save that sends the revision it read is refused (409
    /// `CHOICE_CHANGED`) when someone saved in between.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    pub kind: ChoiceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<TemplateKey>,
    /// Private to one drink (D4). Set when the choice is made; never moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_item_id: Option<String>,
    #[serde(default = "yes")]
    pub is_active: bool,
    #[serde(default)]
    pub sort: i32,
    /// List choices only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<PickRule>,
    /// Amount choices only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<AmountRule>,
    pub stock: StockRule,
    /// List choices only (an amount's unit option is in [`AmountRule`]).
    #[serde(default)]
    pub options: Vec<ChoiceOption>,
    #[serde(default)]
    pub used_on: Vec<UsedOn>,
    /// Amount choices: branches with levels of their own.
    #[serde(default)]
    pub branches: Vec<BranchSetting>,
    #[serde(default)]
    pub prices: Vec<OptionPrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<ChoiceFacts>,
}
