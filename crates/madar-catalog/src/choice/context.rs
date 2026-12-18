//! What the server knows about the shop that the pure rules need: the
//! ingredient categories, the drinks' sizes and recipes, whether inventory is
//! on. The server builds these from SQL; nothing here does I/O.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::doc::ChoiceKind;

/// One ingredient, as a template or a check needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct IngredientFacts {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    /// The ingredient's stock unit (`g`, `ml`, `pcs`).
    pub unit: String,
}

/// One ingredient category and its live ingredients.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CategoryFacts {
    pub id: String,
    /// `milk`, `coffee_bean`, … (the swap family key reads it).
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub ingredients: Vec<IngredientFacts>,
}

/// One line of a drink's own recipe (sizeless or one size's).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
// `ChoiceDrinkLine` in TypeScript: `follow`'s `DrinkLine` is exported too.
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(missing_as_null, rename = "ChoiceDrinkLine")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DrinkLine {
    pub ingredient_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
    pub quantity: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_label: Option<String>,
}

/// One drink, as the checks of step 5 and the templates' drink test read it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DrinkFacts {
    pub item_id: String,
    pub name: String,
    #[serde(default)]
    pub size_labels: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(type = "ChoiceDrinkLine[]"))]
    pub recipe: Vec<DrinkLine>,
}

/// Everything [`super::check`] reads besides the document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CheckContext {
    /// The org tracks stock (inventory on its plan). Off: stock problems
    /// are not raised.
    #[serde(default)]
    pub inventory_on: bool,
    /// The org's ingredient categories with their live ingredients.
    #[serde(default)]
    pub categories: Vec<CategoryFacts>,
    /// The drinks the document names in `used_on` (and the owner drink).
    #[serde(default)]
    pub drinks: BTreeMap<String, DrinkFacts>,
    /// The kind the choice was saved with; absent for a new choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_kind: Option<ChoiceKind>,
    /// An option of the saved choice has been sold (D3: the kind is fixed).
    #[serde(default)]
    pub sold: bool,
    /// Ids of options that exist in ANOTHER choice of the org: a document
    /// may not claim them.
    #[serde(default)]
    pub foreign_option_ids: Vec<String>,
}

/// Everything [`super::template`] reads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TemplateContext {
    #[serde(default)]
    pub categories: Vec<CategoryFacts>,
    /// The drink the editor was opened from (Studio), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drink: Option<DrinkFacts>,
}
