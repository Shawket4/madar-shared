//! What the pricing rule reads: one menu item as a branch sells it, and the
//! options a line may pick.
//!
//! The server builds a [`CatalogView`] from SQL (a few batched queries per
//! order); the POS core builds the same view from its menu mirror, where the
//! server ships the two halves ready-made — [`ItemView`] as the `pricing`
//! field of every `/menu-items?full=true` row and [`OptionView`] as the
//! `pricing` field of every add-on row (`/addon-items` and the `addon_item`
//! feed rows). See [`crate::feed`].
//!
//! Every list is in the order the server's SQL returns it. Where that order
//! is a text collation (a name, a size label) the server computed it; the
//! rule never re-sorts by name, so the view carries the order rather than a
//! Rust approximation of Postgres' `en_US` collation.

use serde::{Deserialize, Serialize};

/// A menu item and the options a line of it may pick.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct CatalogView {
    pub item: ItemView,
    /// The options (add-on items) a selection may name. Extra entries are
    /// harmless; a picked id that is not here is [`crate::PriceError::UnknownOption`].
    #[serde(default)]
    pub options: Vec<OptionView>,
}

impl CatalogView {
    /// The option with this id.
    #[must_use]
    pub fn option(&self, id: &str) -> Option<&OptionView> {
        self.options.iter().find(|o| o.id == id)
    }
}

/// One menu item, priced for one branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct ItemView {
    pub id: String,
    /// The branch's item-level price override (`branch_menu_overrides`):
    /// what a line with no size costs, and the fallback for a size the item
    /// no longer sells.
    #[serde(default)]
    pub branch_price: Option<i64>,
    /// Every size the item has, and every size label the branch overrides,
    /// in the item's display order (sort, then label).
    #[serde(default)]
    pub sizes: Vec<SizeView>,
    /// The recipe size a line with no size is made from: the item's first
    /// size (active first, then sort, then label) among the recipe's own
    /// labels. `None` = no recipe at all (the server then reads `one_size`).
    #[serde(default)]
    pub default_recipe_size: Option<String>,
    /// The recipe's lines, per size, in the server's order (size label, then
    /// ingredient name). Only what the rule reads: the ingredient and its
    /// category slug.
    #[serde(default)]
    pub recipe: Vec<RecipeLine>,
    /// For each ingredient of the recipe: the options that carry it (as an
    /// ingredient line, or as the ingredient they replace), in the server's
    /// order (active first, then sort — missing last — then name, then id).
    /// A swap is charged over the first candidate of the chosen option's
    /// family, the chosen option's own group first.
    #[serde(default)]
    pub bases: Vec<BaseCandidates>,
    /// The item's active optional fields.
    #[serde(default)]
    pub optionals: Vec<OptionalView>,
    /// The choice groups attached to the item (active groups only), in the
    /// server's order (attachment sort, then group name, then id; options by
    /// sort, then name, then id). Read by the staff comp's input builder
    /// ([`crate::staff`]), not by the pricing rule. Empty from a server older
    /// than v0.4.0, which did not send it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupView>,
}

/// A choice group attached to an item (`menu_item_modifier_groups` over an
/// active `modifier_groups` row), with the attachment's overrides resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct GroupView {
    pub id: String,
    /// `COALESCE(min_override, min_selections)`.
    #[serde(default)]
    pub min: i64,
    /// `COALESCE(is_required_override, is_required)`.
    #[serde(default)]
    pub is_required: bool,
    /// `none` | `adds` | `swaps`.
    #[serde(default)]
    pub effect: String,
    /// The legacy add-on type the group was made from (`milk_type`, …).
    #[serde(default)]
    pub legacy_type: Option<String>,
    /// The attachment's allow-list; `None` offers every option.
    #[serde(default)]
    pub included: Option<Vec<String>>,
    #[serde(default)]
    pub options: Vec<GroupOption>,
    /// Set when the group is a DOSE: its one option is sold in an amount the
    /// teller dials (grams of coffee), not picked from a list. See
    /// [`crate::dose`]. Absent for every ordinary group, and never serialized
    /// then, so a view without one is byte-for-byte what it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<AmountView>,
}

/// A dose group's rule: the range the amount may take, in whole steps, and
/// where it starts for each size.
///
/// **Every number here is in TICKS**: the amount times `10^decimals`. A shop
/// that doses in whole grams has `decimals` 0 and a tick is a gram; one that
/// doses to a tenth has `decimals` 1 and 17.5 g is 175. Ticks keep the rule in
/// integers, where "inside the range" and "on the step" are exact.
/// [`crate::dose`] turns ticks into the number a person reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct AmountView {
    /// The least it may be. Zero means the dose may be left out altogether.
    #[serde(default)]
    pub min: i64,
    pub max: i64,
    /// The amount moves in multiples of this, counted from `min`. At least 1.
    #[serde(default = "one_step")]
    pub step: i64,
    /// What one unit is called on the till and the chit ("g"). Display only:
    /// what one unit DEDUCTS is the option's own recipe.
    #[serde(default)]
    pub unit: Option<String>,
    /// The unit's Arabic word ("معلقة"), where the shop gave one: an Arabic
    /// line reads it in place of [`Self::unit`]; without one, [`Self::unit`]
    /// is read in every language, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_ar: Option<String>,
    /// Where the dial starts when the size names no amount of its own.
    #[serde(default)]
    pub default: i64,
    /// Where it starts for a size, by the size's label.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_size: Vec<SizeAmount>,
    /// How many decimal places an amount has: 0 (whole) or 1 (to a tenth).
    #[serde(default)]
    pub decimals: u8,
    /// The dose is OPTIONAL (sugar in a Turkish coffee): a line that says
    /// nothing about it sells NONE, not the default (the default is only
    /// where the dial opens), and a line that dials an amount sells it, zero
    /// included, so an asked-for "none" is on the chit. False for every dose
    /// made before it existed: nothing said is the default, zero is no line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Named amounts on the dial ("Mazboot", 1 tsp), least first: chips that
    /// jump the wheel, and the name a sold amount is written with. The
    /// effective list for the branch and the item: the server resolves the
    /// drink's own, else the branch's, else the group's; the till and the
    /// storefront read it as it comes. Every stop is inside the range and on
    /// the step ([`crate::dose::fits`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<DoseStop>,
}

/// One named amount on a dose dial.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct DoseStop {
    /// What the stop is called ("Mazboot"): English, and every language
    /// without a word of its own.
    pub label: String,
    /// Its Arabic name ("مظبوط"), where the shop gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_ar: Option<String>,
    /// The amount, in the rule's ticks like every number of it.
    pub amount: i64,
}

fn one_step() -> i64 {
    1
}

/// One size's starting amount, and its own ceiling where it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct SizeAmount {
    pub label: String,
    pub amount: i64,
    /// The most this size may be dialled to, where it is less than the
    /// group's `max` (a single takes up to 15 g, a double up to 30). Absent:
    /// the group's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
}

/// One option of a choice group, priced for the branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct GroupOption {
    pub id: String,
    /// The catalogue price (`addon_items.default_price`).
    pub price: i64,
    /// The branch's price (`branch_addon_overrides.price_override`).
    #[serde(default)]
    pub branch_price: Option<i64>,
    #[serde(default)]
    pub is_default: bool,
    /// The option, its add-on item and the branch's availability all on.
    #[serde(default)]
    pub is_active: bool,
}

/// A size and what it costs at the branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct SizeView {
    pub label: String,
    /// The catalogue price (`menu_item_sizes.price`); `None` when only a
    /// branch override names this label.
    #[serde(default)]
    pub price: Option<i64>,
    #[serde(default)]
    pub is_active: bool,
    /// The branch's price for this size (`branch_menu_size_overrides`).
    #[serde(default)]
    pub branch_price: Option<i64>,
}

/// One recipe line, as far as the swap rule reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct RecipeLine {
    pub size_label: String,
    /// The ingredient's category slug (`milk`, `coffee_bean`, …); `None`
    /// for a line with no ingredient.
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub ingredient_id: Option<String>,
}

/// The options carrying one recipe ingredient, in the server's order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct BaseCandidates {
    pub ingredient_id: String,
    #[serde(default)]
    pub candidates: Vec<BaseCandidate>,
}

/// An option a swap may be charged over.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct BaseCandidate {
    pub option_id: String,
    pub name: String,
    /// The add-on type (`milk_type`, `coffee_type`, `extra`, …).
    pub kind: String,
    /// Its branch-effective price.
    pub price: i64,
    #[serde(default)]
    pub group_id: Option<String>,
    /// Its group's swap category (whatever the group's effect).
    #[serde(default)]
    pub swap_category_id: Option<String>,
}

/// An option (add-on item) as the rule reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct OptionView {
    pub id: String,
    pub name: String,
    /// The add-on type (`milk_type`, `coffee_type`, `extra`, …).
    pub kind: String,
    /// The branch-effective price.
    pub price: i64,
    #[serde(default)]
    pub group_id: Option<String>,
    /// The group's effect (`none` | `adds` | `swaps`); `None` when the
    /// option belongs to no group.
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub swap_category_id: Option<String>,
    #[serde(default)]
    pub swap_category_slug: Option<String>,
    /// The ingredient an explicit swap option names as its replacement.
    #[serde(default)]
    pub replaces: Option<IngredientRef>,
    /// The ingredient picking this option takes out of the drink ("Without
    /// cashews"): the item's own recipe lines of it are not deducted. Lines an
    /// add-on brought stay. Any group effect may carry one. Absent for every
    /// other option, and never serialized then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes: Option<IngredientRef>,
    /// Its ingredient lines, in the server's order (ingredient name, then id).
    #[serde(default)]
    pub ingredients: Vec<IngredientLine>,
    /// Per-size ingredient lines (menu modeling B9).
    #[serde(default)]
    pub sized: Vec<SizedLine>,
}

/// An ingredient an option names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct IngredientRef {
    pub id: String,
    pub name: String,
    pub unit: String,
}

/// One ingredient line of an option (`addon_item_ingredients`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct IngredientLine {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub unit: String,
}

/// One per-size ingredient line of an option (`recipe_lines`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct SizedLine {
    pub size_label: String,
    pub id: String,
    pub name: String,
    pub unit: String,
}

/// An optional field of the item.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
pub struct OptionalView {
    pub id: String,
    pub price: i64,
    /// Offered on this size only.
    #[serde(default)]
    pub size_label: Option<String>,
}
