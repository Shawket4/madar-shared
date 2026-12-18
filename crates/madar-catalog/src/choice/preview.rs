//! INTERFACE STUB (coordinator). The M3 helper implements the body; the
//! types and the signature are the contract.

use serde::{Deserialize, Serialize};

use super::doc::{ChoiceDoc, Level};

/// One row of a sheet: an option (list) or a level chip (amount).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PreviewRow {
    /// The option id (list) or absent (a level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
    /// In the language asked for (Arabic name when there is one and `ar`).
    pub label: String,
    /// What it adds to the line, piastres (a list option's price; for a
    /// `replace` choice the price before the drink's own is taken off).
    /// Absent for a level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    /// A level's amount, real units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
}

/// One sheet (the till's or the storefront's).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PreviewSheet {
    pub title: String,
    /// `pick_exactly_one` | `pick_one_at_most` | `pick_any` | `pick_between`
    /// | `pick_at_least` | `amount_dial`: the clients word it
    /// (`choices.preview.caption.<code>`, with `{min}` / `{max}`).
    pub caption: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
    pub required: bool,
    /// List: the active options, in order. Amount: the levels as chips.
    #[serde(default)]
    pub rows: Vec<PreviewRow>,
    /// Amount: the dial's numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial: Option<PreviewDial>,
}

/// The dial of an amount choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PreviewDial {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub start: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default)]
    pub stops: Vec<Level>,
}

/// What the document will show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PreviewSheets {
    pub till: PreviewSheet,
    pub storefront: PreviewSheet,
    /// Sample receipt lines in the language asked for ("Oat +15.00",
    /// "Sugar: Mazboot (1 tsp)", "Espresso 18.0 g"): one per active option
    /// (list, at most 3) or the start amount (amount), written by the same
    /// rule the sale writes its line names with ([`crate::dose::line_name`]).
    #[serde(default)]
    pub receipt_lines: Vec<String>,
}

/// The sheets of `doc` in `lang` (`en` | `ar`; anything else reads `en`).
#[must_use]
pub fn preview(doc: &ChoiceDoc, lang: &str) -> PreviewSheets {
    let _ = (doc, lang);
    todo!("M3 helper")
}
