//! INTERFACE STUB (coordinator). The M3 helper implements the body; the
//! types and the signature are the contract the server and clients use.

use serde::{Deserialize, Serialize};

use super::context::CheckContext;
use super::doc::ChoiceDoc;

/// The editor step a problem belongs to (the rail shows a dot there).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Step {
    /// 1. What kind of choice (name, kind, template).
    Kind,
    /// 2a. The options and the pick rule (list).
    Options,
    /// 2b. The amount (amount).
    Amount,
    /// 3. Prices.
    Prices,
    /// 4. Stock.
    Stock,
    /// 5. Where it is used.
    UsedOn,
}

/// One problem of a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tsify", derive(tsify::Tsify), tsify(missing_as_null))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Problem {
    pub step: Step,
    /// Where, as a path into the document: `name`, `options[2].name`,
    /// `amount.step`, `used_on[0].sizes[1].max`, `prices[3].price`.
    pub field: String,
    /// A stable code the clients word (`choices.problem.<code>` in both
    /// dashboards' strings). See the list in the M3 brief.
    pub code: String,
    /// Blocking problems refuse a save; the others are warnings.
    pub blocking: bool,
}

/// Every problem of `doc`, blocking ones first, then in step order, then in
/// document order. Empty = nothing to say.
#[must_use]
pub fn check(doc: &ChoiceDoc, ctx: &CheckContext) -> Vec<Problem> {
    let _ = (doc, ctx);
    todo!("M3 helper")
}
