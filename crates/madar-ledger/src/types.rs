//! The ledger's vocabulary: account types and subtypes, mapping roles, the
//! line a rule wants (by role) and the line it becomes (by account), and what
//! posting refuses. This file is the contract the rules, the mapping, the
//! backend and the vectors are written against.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The five account types. The normal side follows the type (asset and
/// expense: debit; liability, equity and income: credit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
}

/// What an account is for, inside its type. Drives the statements' sections
/// and which mapping role may point at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Subtype {
    // asset
    Cash,
    Bank,
    Clearing,
    Receivable,
    Inventory,
    VatInput,
    CurrentAsset,
    FixedAsset,
    // liability
    Payable,
    Grni,
    VatOutput,
    CurrentLiability,
    LongTermLiability,
    // equity
    Equity,
    RetainedEarnings,
    OpeningBalance,
    // income
    Sales,
    ContraSales,
    OtherIncome,
    // expense
    CostOfSales,
    OperatingExpense,
    OtherExpense,
}

/// The mapping roles: what a rule's line is for. The org's mapping points a
/// `(role, ref)` at an account (section D of the contract).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Tender,
    TillCash,
    SafeCash,
    Inventory,
    GoodsInTransit,
    VatOutput,
    VatInput,
    Sales,
    ServiceCharge,
    DeliveryFees,
    Discounts,
    Refunds,
    TipsPayable,
    Cogs,
    Waste,
    StaffMeals,
    StockCountDiff,
    StockValuationDiff,
    TransferDifferences,
    Ppv,
    ProductionVariance,
    ProductionOverhead,
    Grni,
    Ap,
    PayMethod,
    Payout,
    PayIn,
    EmployeeAdvances,
    Expense,
    CashOverShort,
    OpeningBalance,
    RetainedEarnings,
    Rounding,
}

/// Debit or credit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Debit,
    Credit,
}

/// One line a rule wants, before accounts are known. `amount` > 0.
/// `ref_` (JSON `ref`) narrows the role: a payment method name, a branch id,
/// a pay-out type, a supplier payment method, an expense category; empty = the
/// org default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleLine {
    pub role: Role,
    #[serde(rename = "ref", default)]
    pub ref_: String,
    pub side: Side,
    pub amount: i64,
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default)]
    pub label: Option<String>,
}

/// A line with its account resolved: exactly one of `debit` / `credit` > 0
/// (after netting). `role` is the role that produced it (`None` on a manual
/// line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub account_id: Uuid,
    #[serde(default)]
    pub role: Option<Role>,
    pub debit: i64,
    pub credit: i64,
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default)]
    pub label: Option<String>,
}

/// Why a source cannot be posted. Never refuses the business document: the
/// source lands on the not-posted list with this reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PostError {
    /// No `(role, ref)` row and no `(role, "")` default (JSON code
    /// `ACC_MAPPING_MISSING` on the wire, see [`PostError::code`]).
    MappingMissing {
        role: Role,
        #[serde(rename = "ref")]
        ref_: String,
    },
    /// The mapped account is archived.
    AccountArchived { role: Role, account_id: Uuid },
    /// Σ debit ≠ Σ credit (a rule bug; never expected).
    Unbalanced { debit: i64, credit: i64 },
    /// A figure does not fit an `i64`.
    Overflow,
}

impl PostError {
    /// The refusal code shown on the not-posted list (`errors.codes.<CODE>`).
    pub fn code(&self) -> &'static str {
        match self {
            PostError::MappingMissing { .. } => "ACC_MAPPING_MISSING",
            PostError::AccountArchived { .. } => "ACC_ACCOUNT_ARCHIVED",
            PostError::Unbalanced { .. } | PostError::Overflow => "ACC_RULE_FAILED",
        }
    }
}

/// One mapped account as the server loads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MappedAccount {
    pub account_id: Uuid,
    pub subtype: Subtype,
    pub is_active: bool,
}

/// The org's mapping: `(role, ref)` → account. `cash_methods` are the payment
/// method names whose legs are cash (`org_payment_methods.is_cash`): an
/// unmapped cash tender falls back to the line's branch `till_cash`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mapping {
    pub rows: BTreeMap<(Role, String), MappedAccount>,
    pub cash_methods: BTreeSet<String>,
}

/// What kind of entry a delta is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// The first posting of a source.
    Original,
    /// A later change of a source (a refund day, a late replay, a receipt).
    Adjustment,
    /// The source's target became empty (a void, a reversed payment): the
    /// whole posted amount is taken back.
    Reversal,
    /// Written by hand.
    Manual,
    /// The opening balance, written by hand.
    Opening,
}

impl EntryKind {
    /// The kind of an automatic entry posting a non-empty delta.
    pub fn for_delta(nothing_posted_yet: bool, target_is_empty: bool) -> EntryKind {
        if nothing_posted_yet {
            EntryKind::Original
        } else if target_is_empty {
            EntryKind::Reversal
        } else {
            EntryKind::Adjustment
        }
    }
}

/// The source types the poster knows (contract table B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    PosDay,
    StockDay,
    Purchase,
    PurchaseReturn,
    Stocktake,
    Transfer,
    ProductionOrder,
    SupplierDoc,
    SupplierPayment,
    TillCashDay,
    TillClose,
    StockValuation,
    Manual,
}

// ── string forms (DB text columns) ─────────────────────────────────────────
// L1 implements: `AccountType::{as_str, parse}`, `Subtype::{as_str, parse,
// account_type, ALL}`, `Role::{as_str, parse, allowed, ALL}`,
// `SourceType::{as_str, parse, ALL}`, `EntryKind::{as_str, parse}` in this
// file, below this line, exactly matching the serde snake_case names.
