//! # madar-catalog
//!
//! How one sale line is priced from the catalogue: the size price, each
//! picked option — a swap charged as the difference over the recipe's own
//! choice (floored at 0; the recipe's own choice costs nothing), or an add-on
//! at its price — and the optional fields.
//!
//! **The server's rule.** Moved from MadarRust `orders/handlers.rs`
//! (`catalog_unit_price`) and `orders/component_resolve.rs` (`swap_target`,
//! `collapse_families`, `merge_sized_option_lines`, the pricing half of
//! `resolve_menu_item_configuration`); the server's results did not change.
//! The POS core priced options with its own copy (two hard-coded swap
//! families, the base found by ingredient alone, the lowest size for a
//! sizeless line) and disagreed with the server on explicit swap groups, two
//! options sharing the base ingredient, a multi-select swap group, a size
//! the item no longer sells and a branch's item price. It now runs this.
//!
//! - [`view`]: what the rule reads ([`CatalogView`]); the server builds it
//!   from SQL, the core from its menu mirror ([`feed`]).
//! - [`price`]: [`price_line`], [`price_options`] (a line's options alone),
//!   [`unit_price`], the display helpers [`option_charge`] and
//!   [`is_recipe_choice`], and the pieces the server's stock deduction shares
//!   ([`swap_target`], [`merge_sized_lines`]).
//! - [`staff`]: the staff comp's input built from the same view (the sizes
//!   and required groups a staff drink's base is judged on).
//! - [`follow`] (v0.5.2): an additive option's line follows the drink's own
//!   choice — an extra shot on a decaf latte is a decaf shot ([`follow::follow_the_drink`]).
//!
//! - [`combo`] (v0.5): a combo line — the slots, the picks, the split of the
//!   combo's price over its parts ([`combo::quote`]), availability on a
//!   channel at a branch, and the org/branch channel switches.
//! - [`deal`] (v0.5): deal rules (N for a price, buy X get Y) over a cart —
//!   the till's suggestions, the server's QR/online auto-apply, and the
//!   pricing of an application both sides run.
//! - [`sale_window`] (v0.5): the optional weekday / time / date windows of a
//!   combo or a deal.
//! - [`order`] (v0.7.2): the order a menu's categories are shown in — the
//!   POS's rule (`display_order`, then the name the reader sees, then `id`),
//!   which the public menu and the customer pages follow too.
//!   Since v0.20, the order its items are shown in too: by category under
//!   that rule, then the name the reader sees, then `id`
//!   ([`order::item_order`]).
//!
//! - [`category_image`] (v0.17): a menu category's picture — the built-in
//!   catalogue of category kinds and their art, the match of a category's
//!   name (English and Arabic) or its items against it, and the order a
//!   picture is resolved in (the shop's pick, its upload, the match, an
//!   item's picture, nothing).
//!
//! - [`combined`] (v0.20): combined categories, the POS's selling shortcut —
//!   which ones a branch's tills are offered (the organisation's, minus the
//!   ones the branch hides, plus its own), their order, what each contains
//!   under a heading per member category, when it is hidden, its picture,
//!   and where they stand in the till's category row (first).
//!
//! - [`choice`] (v0.25): the choice document a dashboard edits (one choice
//!   with its options, amount, prices, stock and the drinks it is on), the
//!   one copy of its rules ([`choice::check`]: every problem with the editor
//!   step it belongs to), the five starting templates ([`choice::offers`],
//!   [`choice::fill`]) and what it will show ([`choice::preview`]).
//!   Pinned by hand-written `vectors/choice_vectors.json`.
//!
//! Pinned by `vectors/catalog_vectors.json`, generated from the server's
//! behaviour (MadarRust `tests/catalog_pricing_tests.rs`); the combo, deal
//! and window rules by hand-computed `vectors/{combo,deal,sale_window}_vectors.json`,
//! the menu's order by hand-computed `vectors/menu_order_vectors.json`, the
//! category pictures by hand-written `vectors/category_image_vectors.json`.

pub mod category_image;
pub mod choice;
pub mod combined;
pub mod combo;
pub mod deal;
pub mod dose;
pub mod feed;
pub mod follow;
pub mod order;
pub mod price;
pub mod sale_window;
pub mod staff;
pub mod vectors;
pub mod view;

pub use price::{
    collapse_families, is_recipe_choice, merge_sized_lines, option_charge, option_lines,
    price_line, price_options, recipe_size, swap_target, target_of, unit_price, Note, Over, Pick,
    PriceError, PricedLine, PricedOption, PricedOptional, PricedOptions, Replacement, Selection,
    SwapTarget,
};
pub use view::{
    BaseCandidate, BaseCandidates, CatalogView, GroupOption, GroupView, IngredientLine,
    IngredientRef, ItemView, OptionView, OptionalView, RecipeLine, SizeView, SizedLine,
};
