//! INTERFACE STUB (coordinator). The M3 helper implements the bodies; the
//! types and signatures are the contract.

use serde::{Deserialize, Serialize};

use super::context::TemplateContext;
use super::doc::{ChoiceDoc, ChoiceKind, TemplateKey};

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
    let _ = ctx;
    todo!("M3 helper")
}

/// The document `key` starts, or `None` when it does not fit.
#[must_use]
pub fn fill(key: TemplateKey, ctx: &TemplateContext) -> Option<ChoiceDoc> {
    let _ = (key, ctx);
    todo!("M3 helper")
}
