//! Choices (v0.25): the one document a dashboard edits for a choice group,
//! and the one copy of its rules.
//!
//! - [`doc`]: the document ([`ChoiceDoc`]) — the API's JSON.
//! - [`context`]: what the server knows about the shop that the rules read.
//! - [`check`]: every problem of a document, each naming the editor step to
//!   fix it on ([`Problem`]). The server runs it on every save (422
//!   `CHOICE_INVALID` with the blocking ones), the editors show its answer.
//! - [`template`]: the five starting points (D10) — which fit, and the
//!   document each fills.
//! - [`preview`]: what the till sheet, the storefront sheet and a receipt
//!   line will show for a document (structured; the clients word it).
//!
//! Nothing here changes how a sale is priced or deducted: that is
//! [`crate::price`] and [`crate::dose`] over the view the server builds from
//! the same stored rows as before. Pinned by `vectors/choice_vectors.json`.
//! Nothing here does I/O.

pub mod check;
pub mod context;
pub mod doc;
pub mod preview;
pub mod template;

pub use check::{check, Problem, Step};
pub use context::{
    CategoryFacts, CheckContext, DrinkFacts, DrinkLine, IngredientFacts, TemplateContext,
};
pub use doc::{
    AmountRule, BranchSetting, ChoiceDoc, ChoiceFacts, ChoiceKind, ChoiceOption, Level,
    OptionPrice, PickRule, RecipeLine, SaleRecord, SizeSetting, StockEffect, StockRule,
    TemplateKey, Untouched, UsedOn,
};
pub use preview::{preview, PreviewDial, PreviewRow, PreviewSheet, PreviewSheets};
pub use template::{fill, offers, TemplateOffer};
