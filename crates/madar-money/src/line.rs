//! What one sale line comes to, before any reward, staff comp or discount.
//!
//! `(unit_price + Σ add-on price × add-on qty + Σ optional price) × quantity`:
//! the server's `ResolvedItem::charged_subtotal` (MadarRust
//! `orders/handlers.rs`) and the till's (madar-core `pricing.rs` / `cart.rs`)
//! are this one copy.
//!
//! Combos (bundle lines, whose fixed price plus per-component extras this
//! module also priced) were removed on 2026-09-25; a new combos module will
//! be designed from scratch.
//!
//! Pinned by `vectors/line_total_vectors.json`.
//!
//! Every figure here saturates at the i64 bounds instead of wrapping (a till
//! keeps any quantity it is given, so a product can leave i64 offline). For
//! every input whose arithmetic stays inside i64 at each step the result is
//! exactly what it always was. A caller that must refuse rather than
//! saturate uses the `checked_*` twin (`None` past i64).

use serde::{Deserialize, Serialize};

use crate::Minor;

/// A selected add-on: its CHARGED delta per unit (already resolved at
/// selection time — swap families clamp upstream) and how many.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct Addon {
    pub price_modifier: Minor,
    pub quantity: i64,
}

/// A sale line as both sides state it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct LineShape {
    pub quantity: i64,
    /// The size-resolved unit price.
    pub unit_price: Minor,
    pub addons: Vec<Addon>,
    /// Optional-field prices.
    pub optionals: Vec<Minor>,
}

/// The extras on ONE unit: every add-on's delta × its quantity, plus every
/// optional's price. (The server's `charged_addon_per_unit +
/// optional_per_unit`.)
pub fn extras_per_unit(addons: &[Addon], optionals: &[Minor]) -> Minor {
    let addons = addons.iter().fold(Minor::ZERO, |sum: Minor, a| {
        sum.saturating_add(a.price_modifier.saturating_times(a.quantity))
    });
    optionals
        .iter()
        .fold(addons, |sum, &o| sum.saturating_add(o))
}

/// [`extras_per_unit`], or `None` when a step leaves i64.
pub fn checked_extras_per_unit(addons: &[Addon], optionals: &[Minor]) -> Option<Minor> {
    let addons = addons.iter().try_fold(Minor::ZERO, |sum: Minor, a| {
        sum.checked_add(a.price_modifier.checked_times(a.quantity)?)
    })?;
    optionals
        .iter()
        .try_fold(addons, |sum, &o| sum.checked_add(o))
}

/// A line as charged, before any reward: the charged price of one unit ×
/// quantity. The server's `ResolvedItem::charged_subtotal`.
pub fn charged_subtotal(charged_per_unit: Minor, quantity: i64) -> Minor {
    charged_per_unit.saturating_times(quantity)
}

/// [`charged_subtotal`], or `None` past i64.
pub fn checked_charged_subtotal(charged_per_unit: Minor, quantity: i64) -> Option<Minor> {
    charged_per_unit.checked_times(quantity)
}

/// What `line` comes to, before any reward, staff comp or discount.
pub fn line_total(line: &LineShape) -> Minor {
    charged_subtotal(
        line.unit_price
            .saturating_add(extras_per_unit(&line.addons, &line.optionals)),
        line.quantity,
    )
}

/// [`line_total`], or `None` when a step leaves i64.
pub fn checked_line_total(line: &LineShape) -> Option<Minor> {
    checked_charged_subtotal(
        line.unit_price
            .checked_add(checked_extras_per_unit(&line.addons, &line.optionals)?)?,
        line.quantity,
    )
}

// The TypeScript name of `Minor`, which the declarations below refer to.
#[cfg(feature = "tsify")]
#[wasm_bindgen::prelude::wasm_bindgen(typescript_custom_section)]
const MINOR_TS: &str = "/** Whole piastres. */\nexport type Minor = number;";

/// One pick of a combo line, per ONE combo unit: madar-catalog's
/// `combo::PartQuote` figures the line is charged by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct PickShape {
    /// Units of the pick per combo unit.
    pub quantity: i64,
    /// What one unit of it adds to the combo's price: its choice's surcharge
    /// plus a bigger size's extra (`PartQuote::surcharge_unit`).
    pub surcharge_unit: Minor,
    /// Its add-ons and optional fields, per unit (`PartQuote::extras_unit`);
    /// 0 for a pick without any.
    #[serde(default)]
    pub extras_unit: Minor,
}

/// A combo line: its price P per combo unit and its picks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
pub struct ComboShape {
    pub quantity: i64,
    /// P: the combo's own price.
    pub price: Minor,
    pub picks: Vec<PickShape>,
}

/// One line of a cart: a menu item (`{ "item": … }`) or a combo
/// (`{ "combo": … }`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[serde(rename_all = "snake_case")]
pub enum CartLineShape {
    Item(LineShape),
    Combo(ComboShape),
}

/// What a combo's picks add to ONE combo unit: Σ pick quantity × (its
/// surcharge + its extras). The server's `ComboQuote::unit_total` less P.
pub fn combo_extras(picks: &[PickShape]) -> Minor {
    picks.iter().fold(Minor::ZERO, |sum: Minor, p| {
        sum.saturating_add(
            p.surcharge_unit
                .saturating_add(p.extras_unit)
                .saturating_times(p.quantity),
        )
    })
}

/// [`combo_extras`], or `None` when a step leaves i64.
pub fn checked_combo_extras(picks: &[PickShape]) -> Option<Minor> {
    picks.iter().try_fold(Minor::ZERO, |sum: Minor, p| {
        sum.checked_add(
            p.surcharge_unit
                .checked_add(p.extras_unit)?
                .checked_times(p.quantity)?,
        )
    })
}

/// One unit of a cart line: an item's unit price and extras
/// ([`extras_per_unit`]), or a combo's P and [`combo_extras`]
/// (`ComboQuote::unit_total`).
pub fn cart_line_unit(line: &CartLineShape) -> Minor {
    match line {
        CartLineShape::Item(l) => l
            .unit_price
            .saturating_add(extras_per_unit(&l.addons, &l.optionals)),
        CartLineShape::Combo(c) => c.price.saturating_add(combo_extras(&c.picks)),
    }
}

/// [`cart_line_unit`], or `None` when a step leaves i64.
pub fn checked_cart_line_unit(line: &CartLineShape) -> Option<Minor> {
    match line {
        CartLineShape::Item(l) => l
            .unit_price
            .checked_add(checked_extras_per_unit(&l.addons, &l.optionals)?),
        CartLineShape::Combo(c) => c.price.checked_add(checked_combo_extras(&c.picks)?),
    }
}

fn quantity_of(line: &CartLineShape) -> i64 {
    match line {
        CartLineShape::Item(l) => l.quantity,
        CartLineShape::Combo(c) => c.quantity,
    }
}

/// What a cart line is charged: one unit × quantity ([`line_total`] for an
/// item, `ComboQuote::line_total` for a combo).
pub fn cart_line_total(line: &CartLineShape) -> Minor {
    charged_subtotal(cart_line_unit(line), quantity_of(line))
}

/// [`cart_line_total`], or `None` when a step leaves i64.
pub fn checked_cart_line_total(line: &CartLineShape) -> Option<Minor> {
    checked_charged_subtotal(checked_cart_line_unit(line)?, quantity_of(line))
}

/// A cart's items total: Σ [`cart_line_total`], before any deal, discount,
/// tax or fee (the server's `CartQuote::items_total`).
pub fn cart_subtotal(lines: &[CartLineShape]) -> Minor {
    lines.iter().fold(Minor::ZERO, |sum: Minor, l| {
        sum.saturating_add(cart_line_total(l))
    })
}

/// [`cart_subtotal`], or `None` when a step leaves i64.
pub fn checked_cart_subtotal(lines: &[CartLineShape]) -> Option<Minor> {
    lines.iter().try_fold(Minor::ZERO, |sum: Minor, l| {
        sum.checked_add(checked_cart_line_total(l)?)
    })
}

#[cfg(test)]
mod cart_vectors {
    //! `cart_vectors.json` (hand-computed): [`cart_line_unit`],
    //! [`cart_line_total`], [`cart_subtotal`] and [`combo_extras`]. Never
    //! regenerated; a change is a deliberate edit with its working in `why`.

    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Vectors {
        lines: Vec<LineCase>,
        carts: Vec<CartCase>,
        combo_extras: Vec<ExtrasCase>,
    }

    #[derive(Deserialize)]
    struct LineCase {
        name: String,
        line: CartLineShape,
        unit: Minor,
        total: Minor,
    }

    #[derive(Deserialize)]
    struct CartCase {
        name: String,
        lines: Vec<CartLineShape>,
        subtotal: Minor,
    }

    #[derive(Deserialize)]
    struct ExtrasCase {
        name: String,
        picks: Vec<PickShape>,
        expected: Minor,
    }

    #[test]
    fn cart_vectors() {
        let v: Vectors = serde_json::from_str(crate::vectors::CART).unwrap();
        assert!(v.lines.len() >= 10 && !v.carts.is_empty() && !v.combo_extras.is_empty());
        for c in &v.lines {
            assert_eq!(cart_line_unit(&c.line), c.unit, "{}: unit", c.name);
            assert_eq!(cart_line_total(&c.line), c.total, "{}: total", c.name);
        }
        for c in &v.carts {
            assert_eq!(cart_subtotal(&c.lines), c.subtotal, "{}", c.name);
        }
        for c in &v.combo_extras {
            assert_eq!(combo_extras(&c.picks), c.expected, "{}", c.name);
        }
    }

    #[test]
    fn an_item_line_is_line_total() {
        let lines: Vec<vectors::LineVector> =
            serde_json::from_str(crate::vectors::LINE_TOTAL).unwrap();
        for v in lines {
            let item = CartLineShape::Item(v.line.clone());
            assert_eq!(cart_line_total(&item), v.total, "{}", v.name);
        }
    }
}

pub mod vectors {
    //! Vectors for [`line_total`](super::line_total).
    //!
    //! Generated from the rule as it moved here (the server's arithmetic;
    //! the till's was made identical by fix M3); the combo (bundle) cases
    //! left with combos on 2026-09-25. Regenerate deliberately:
    //! `MADAR_REGENERATE_LINE_VECTORS=1 cargo test -p madar-money line_total_vectors`.

    use std::path::PathBuf;

    use serde::{Deserialize, Serialize};

    use super::{line_total, Addon, LineShape, Minor};

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    pub struct LineVector {
        pub name: String,
        pub line: LineShape,
        pub total: Minor,
    }

    pub fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors/line_total_vectors.json")
    }

    fn case(name: &str, line: LineShape) -> LineVector {
        LineVector {
            name: name.to_string(),
            total: line_total(&line),
            line,
        }
    }

    pub fn generate() -> Vec<LineVector> {
        let mut out = Vec::new();
        // Normal lines: a grid over quantity, price, add-ons and optionals.
        let addon_sets: [Vec<Addon>; 5] = [
            vec![],
            vec![Addon {
                price_modifier: Minor::new(500),
                quantity: 1,
            }],
            vec![
                Addon {
                    price_modifier: Minor::new(250),
                    quantity: 2,
                },
                Addon {
                    price_modifier: Minor::new(1000),
                    quantity: 1,
                },
            ],
            // A swap priced as the base: charged at zero.
            vec![Addon {
                price_modifier: Minor::ZERO,
                quantity: 3,
            }],
            // A replayed modifier priced below nothing (the server refuses the
            // line later; the total itself is still plain arithmetic).
            vec![Addon {
                price_modifier: Minor::new(-700),
                quantity: 1,
            }],
        ];
        let optional_sets: [Vec<Minor>; 3] = [
            vec![],
            vec![Minor::new(300)],
            vec![Minor::new(150), Minor::ZERO, Minor::new(45)],
        ];
        for &qty in &[0_i64, 1, 2, 7] {
            for &unit in &[0_i64, 1, 2500, 5000] {
                for (ai, addons) in addon_sets.iter().enumerate() {
                    for (oi, optionals) in optional_sets.iter().enumerate() {
                        out.push(case(
                            &format!("line q{qty} u{unit} a{ai} o{oi}"),
                            LineShape {
                                quantity: qty,
                                unit_price: Minor::new(unit),
                                addons: addons.to_vec(),
                                optionals: optionals.to_vec(),
                            },
                        ));
                    }
                }
            }
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn line_total_vectors() {
            let generated = generate();
            if std::env::var("MADAR_REGENERATE_LINE_VECTORS").is_ok() {
                std::fs::write(
                    fixture_path(),
                    serde_json::to_string_pretty(&generated).unwrap() + "\n",
                )
                .unwrap();
                return;
            }
            let expected: Vec<LineVector> =
                serde_json::from_str(crate::vectors::LINE_TOTAL).unwrap();
            assert_eq!(generated, expected, "line_total drifted from its vectors");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_line_multiplies_every_extra_by_the_quantity() {
        let l = LineShape {
            quantity: 3,
            unit_price: Minor::new(1500),
            addons: vec![
                Addon {
                    price_modifier: Minor::new(500),
                    quantity: 1,
                },
                Addon {
                    price_modifier: Minor::new(250),
                    quantity: 2,
                },
            ],
            optionals: vec![Minor::new(300)],
        };
        assert_eq!(line_total(&l), Minor::new((1500 + 500 + 500 + 300) * 3));
    }
}
