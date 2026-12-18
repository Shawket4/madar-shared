//! What a choice document will show: the till's sheet, the storefront's
//! sheet and a few sample receipt lines, structured (the clients word the
//! captions).

use serde::{Deserialize, Serialize};

use super::check::decimals_of;
use super::doc::{AmountRule, ChoiceDoc, ChoiceKind, Level, PickRule, Untouched};
use crate::dose;
use crate::view::{AmountView, DoseStop};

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
    let arabic = lang == "ar";
    let title = said(&doc.name, doc.name_ar.as_deref(), arabic);
    let (sheet, receipt_lines) = match (doc.kind, &doc.amount) {
        (ChoiceKind::Amount, Some(a)) => amount_sheet(doc, a, title, arabic, lang),
        _ => list_sheet(doc, title, arabic),
    };
    PreviewSheets {
        till: sheet.clone(),
        storefront: sheet,
        receipt_lines,
    }
}

/// `own`, or its Arabic word when Arabic is asked for and there is one.
fn said(own: &str, ar: Option<&str>, arabic: bool) -> String {
    ar.map(str::trim)
        .filter(|a| arabic && !a.is_empty())
        .unwrap_or_else(|| own.trim())
        .to_string()
}

fn caption(pick: PickRule) -> &'static str {
    match (pick.min, pick.max) {
        (1, Some(1)) => "pick_exactly_one",
        (0, Some(1)) => "pick_one_at_most",
        (0, None) => "pick_any",
        (min, None) if min >= 1 => "pick_at_least",
        _ => "pick_between",
    }
}

/// Piastres as "15.00".
fn money(piastres: i64) -> String {
    let sign = if piastres < 0 { "-" } else { "" };
    let p = piastres.abs();
    format!("{sign}{}.{:02}", p / 100, p % 100)
}

fn list_sheet(doc: &ChoiceDoc, title: String, arabic: bool) -> (PreviewSheet, Vec<String>) {
    let pick = doc.pick.unwrap_or(PickRule { min: 0, max: None });
    let rows: Vec<PreviewRow> = doc
        .options
        .iter()
        .filter(|o| o.is_active)
        .map(|o| PreviewRow {
            option_id: Some(o.id.clone()),
            label: said(&o.name, o.name_ar.as_deref(), arabic),
            price: Some(o.price),
            amount: None,
        })
        .collect();
    let lines = rows
        .iter()
        .take(3)
        .map(|r| match r.price.unwrap_or(0) {
            0 => r.label.clone(),
            p => format!("{} +{}", r.label, money(p)),
        })
        .collect();
    let sheet = PreviewSheet {
        title,
        caption: caption(pick).to_string(),
        min: Some(pick.min),
        max: pick.max,
        required: pick.min >= 1,
        rows,
        dial: None,
    };
    (sheet, lines)
}

/// The rule in ticks, as the sale reads it.
fn view_of(doc: &ChoiceDoc, a: &AmountRule) -> AmountView {
    let d = decimals_of(doc, a);
    let t = |x: f64| dose::to_ticks(d, x);
    AmountView {
        min: t(a.min),
        max: t(a.max),
        step: t(a.step).max(1),
        unit: a.unit.clone(),
        unit_ar: a.unit_ar.clone(),
        default: t(a.start),
        by_size: Vec::new(),
        decimals: d,
        optional: a.if_untouched == Untouched::SellNone,
        stops: a
            .stops
            .iter()
            .map(|l| DoseStop {
                label: l.label.clone(),
                label_ar: l.label_ar.clone(),
                amount: t(l.amount),
            })
            .collect(),
    }
}

fn amount_sheet(
    doc: &ChoiceDoc,
    a: &AmountRule,
    title: String,
    arabic: bool,
    lang: &str,
) -> (PreviewSheet, Vec<String>) {
    let view = view_of(doc, a);
    let rows = a
        .stops
        .iter()
        .map(|l| PreviewRow {
            option_id: None,
            label: said(&l.label, l.label_ar.as_deref(), arabic),
            price: None,
            amount: Some(l.amount),
        })
        .collect();
    let line = dose::line_name(
        &title,
        &view,
        None,
        view.default,
        if arabic { "ar" } else { lang },
    );
    let sheet = PreviewSheet {
        title,
        caption: "amount_dial".to_string(),
        min: None,
        max: None,
        required: false,
        rows,
        dial: Some(PreviewDial {
            min: a.min,
            max: a.max,
            step: a.step,
            start: a.start,
            unit: dose::unit_in(&view, if arabic { "ar" } else { "en" }).map(str::to_string),
            stops: a.stops.clone(),
        }),
    };
    (sheet, vec![line])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caption_follows_the_pick_rule() {
        let c = |min, max| caption(PickRule { min, max });
        assert_eq!(c(1, Some(1)), "pick_exactly_one");
        assert_eq!(c(0, Some(1)), "pick_one_at_most");
        assert_eq!(c(0, None), "pick_any");
        assert_eq!(c(2, None), "pick_at_least");
        assert_eq!(c(1, Some(3)), "pick_between");
        assert_eq!(c(0, Some(3)), "pick_between");
    }

    #[test]
    fn money_is_piastres_over_a_hundred() {
        assert_eq!(money(1500), "15.00");
        assert_eq!(money(5), "0.05");
        assert_eq!(money(-250), "-2.50");
    }
}
