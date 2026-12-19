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
    /// The source holds a kind no rule knows (a new till cash movement kind,
    /// say): the source waits on the not-posted list instead of being posted
    /// without it.
    UnknownKind { kind: String },
}

impl PostError {
    /// The refusal code shown on the not-posted list (`errors.codes.<CODE>`).
    pub fn code(&self) -> &'static str {
        match self {
            PostError::MappingMissing { .. } => "ACC_MAPPING_MISSING",
            PostError::AccountArchived { .. } => "ACC_ACCOUNT_ARCHIVED",
            PostError::Unbalanced { .. } | PostError::Overflow | PostError::UnknownKind { .. } => {
                "ACC_RULE_FAILED"
            }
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

/// Implements `as_str`, `parse` and `ALL` for a fieldless enum from its
/// variant / wire-name pairs (the serde snake_case names).
macro_rules! string_forms {
    ($ty:ident { $($variant:ident => $s:literal),+ $(,)? }) => {
        impl $ty {
            /// Every variant, in declaration order.
            pub const ALL: &'static [$ty] = &[$($ty::$variant),+];

            /// The wire and Postgres text (same as the serde name).
            pub fn as_str(self) -> &'static str {
                match self {
                    $($ty::$variant => $s),+
                }
            }

            /// The variant of a wire / Postgres text; `None` when unknown.
            pub fn parse(s: &str) -> Option<$ty> {
                match s {
                    $($s => Some($ty::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

string_forms!(AccountType {
    Asset => "asset",
    Liability => "liability",
    Equity => "equity",
    Income => "income",
    Expense => "expense",
});

string_forms!(Subtype {
    Cash => "cash",
    Bank => "bank",
    Clearing => "clearing",
    Receivable => "receivable",
    Inventory => "inventory",
    VatInput => "vat_input",
    CurrentAsset => "current_asset",
    FixedAsset => "fixed_asset",
    Payable => "payable",
    Grni => "grni",
    VatOutput => "vat_output",
    CurrentLiability => "current_liability",
    LongTermLiability => "long_term_liability",
    Equity => "equity",
    RetainedEarnings => "retained_earnings",
    OpeningBalance => "opening_balance",
    Sales => "sales",
    ContraSales => "contra_sales",
    OtherIncome => "other_income",
    CostOfSales => "cost_of_sales",
    OperatingExpense => "operating_expense",
    OtherExpense => "other_expense",
});

string_forms!(Role {
    Tender => "tender",
    TillCash => "till_cash",
    SafeCash => "safe_cash",
    Inventory => "inventory",
    GoodsInTransit => "goods_in_transit",
    VatOutput => "vat_output",
    VatInput => "vat_input",
    Sales => "sales",
    ServiceCharge => "service_charge",
    DeliveryFees => "delivery_fees",
    Discounts => "discounts",
    Refunds => "refunds",
    TipsPayable => "tips_payable",
    Cogs => "cogs",
    Waste => "waste",
    StaffMeals => "staff_meals",
    StockCountDiff => "stock_count_diff",
    StockValuationDiff => "stock_valuation_diff",
    TransferDifferences => "transfer_differences",
    Ppv => "ppv",
    ProductionVariance => "production_variance",
    ProductionOverhead => "production_overhead",
    Grni => "grni",
    Ap => "ap",
    PayMethod => "pay_method",
    Payout => "payout",
    PayIn => "pay_in",
    EmployeeAdvances => "employee_advances",
    Expense => "expense",
    CashOverShort => "cash_over_short",
    OpeningBalance => "opening_balance",
    RetainedEarnings => "retained_earnings",
    Rounding => "rounding",
});

string_forms!(SourceType {
    PosDay => "pos_day",
    StockDay => "stock_day",
    Purchase => "purchase",
    PurchaseReturn => "purchase_return",
    Stocktake => "stocktake",
    Transfer => "transfer",
    ProductionOrder => "production_order",
    SupplierDoc => "supplier_doc",
    SupplierPayment => "supplier_payment",
    TillCashDay => "till_cash_day",
    TillClose => "till_close",
    StockValuation => "stock_valuation",
    Manual => "manual",
});

string_forms!(EntryKind {
    Original => "original",
    Adjustment => "adjustment",
    Reversal => "reversal",
    Manual => "manual",
    Opening => "opening",
});

string_forms!(Side {
    Debit => "debit",
    Credit => "credit",
});

impl AccountType {
    /// The side an account of this type grows on: asset and expense debit;
    /// liability, equity and income credit.
    pub fn normal_side(self) -> Side {
        match self {
            AccountType::Asset | AccountType::Expense => Side::Debit,
            AccountType::Liability | AccountType::Equity | AccountType::Income => Side::Credit,
        }
    }
}

impl Subtype {
    /// The type this subtype belongs to (contract section D).
    pub fn account_type(self) -> AccountType {
        use Subtype::*;
        match self {
            Cash | Bank | Clearing | Receivable | Inventory | VatInput | CurrentAsset
            | FixedAsset => AccountType::Asset,
            Payable | Grni | VatOutput | CurrentLiability | LongTermLiability => {
                AccountType::Liability
            }
            Equity | RetainedEarnings | OpeningBalance => AccountType::Equity,
            Sales | ContraSales | OtherIncome => AccountType::Income,
            CostOfSales | OperatingExpense | OtherExpense => AccountType::Expense,
        }
    }
}

use Subtype as St;

const ANY_ASSET: &[Subtype] = &[
    St::Cash,
    St::Bank,
    St::Clearing,
    St::Receivable,
    St::Inventory,
    St::VatInput,
    St::CurrentAsset,
    St::FixedAsset,
];
const ANY_LIABILITY: &[Subtype] = &[
    St::Payable,
    St::Grni,
    St::VatOutput,
    St::CurrentLiability,
    St::LongTermLiability,
];
const ANY_EXPENSE: &[Subtype] = &[St::CostOfSales, St::OperatingExpense, St::OtherExpense];
const EXPENSE_OR_INCOME: &[Subtype] = &[
    St::CostOfSales,
    St::OperatingExpense,
    St::OtherExpense,
    St::Sales,
    St::ContraSales,
    St::OtherIncome,
];

impl Role {
    /// The subtypes an account may have to be mapped to this role (the
    /// "allowed" column of contract section D; "any" is every subtype).
    pub fn allowed(self) -> &'static [Subtype] {
        match self {
            Role::Tender => &[St::Cash, St::Bank, St::Clearing, St::Receivable],
            Role::TillCash => &[St::Cash],
            Role::SafeCash => &[St::Cash, St::Bank],
            Role::Inventory | Role::GoodsInTransit => &[St::Inventory],
            Role::VatOutput => &[St::VatOutput],
            Role::VatInput => &[St::VatInput],
            Role::Sales | Role::ServiceCharge | Role::DeliveryFees => &[St::Sales],
            Role::Discounts | Role::Refunds => &[St::ContraSales],
            Role::TipsPayable => ANY_LIABILITY,
            Role::Cogs
            | Role::Waste
            | Role::StaffMeals
            | Role::StockCountDiff
            | Role::StockValuationDiff
            | Role::TransferDifferences
            | Role::Ppv
            | Role::ProductionVariance
            | Role::ProductionOverhead => &[St::CostOfSales],
            Role::Grni => &[St::Grni, St::Payable],
            Role::Ap => &[St::Payable],
            Role::PayMethod => &[St::Cash, St::Bank, St::Clearing],
            Role::Payout | Role::PayIn => Subtype::ALL,
            Role::EmployeeAdvances => ANY_ASSET,
            Role::Expense => ANY_EXPENSE,
            Role::CashOverShort | Role::Rounding => EXPENSE_OR_INCOME,
            Role::OpeningBalance => &[St::OpeningBalance],
            Role::RetainedEarnings => &[St::RetainedEarnings],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_forms_round_trip_and_match_serde() {
        for t in AccountType::ALL {
            assert_eq!(AccountType::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        for t in Subtype::ALL {
            assert_eq!(Subtype::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        for t in Role::ALL {
            assert_eq!(Role::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        for t in SourceType::ALL {
            assert_eq!(SourceType::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        for t in EntryKind::ALL {
            assert_eq!(EntryKind::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        for t in Side::ALL {
            assert_eq!(Side::parse(t.as_str()), Some(*t));
            assert_eq!(
                serde_json::to_string(t).unwrap(),
                format!("\"{}\"", t.as_str())
            );
        }
        assert_eq!(Role::parse("nope"), None);
        assert_eq!(Subtype::parse(""), None);
    }

    #[test]
    fn counts_and_types() {
        assert_eq!(AccountType::ALL.len(), 5);
        assert_eq!(Subtype::ALL.len(), 22);
        assert_eq!(Role::ALL.len(), 33);
        assert_eq!(SourceType::ALL.len(), 13);
        assert_eq!(Subtype::Cash.account_type(), AccountType::Asset);
        assert_eq!(Subtype::Grni.account_type(), AccountType::Liability);
        assert_eq!(Subtype::OpeningBalance.account_type(), AccountType::Equity);
        assert_eq!(Subtype::ContraSales.account_type(), AccountType::Income);
        assert_eq!(Subtype::OtherExpense.account_type(), AccountType::Expense);
        assert_eq!(AccountType::Asset.normal_side(), Side::Debit);
        assert_eq!(AccountType::Expense.normal_side(), Side::Debit);
        assert_eq!(AccountType::Liability.normal_side(), Side::Credit);
        assert_eq!(AccountType::Equity.normal_side(), Side::Credit);
        assert_eq!(AccountType::Income.normal_side(), Side::Credit);
    }

    #[test]
    fn every_role_allows_something() {
        for r in Role::ALL {
            assert!(!r.allowed().is_empty(), "{r:?}");
        }
        assert_eq!(Role::Payout.allowed().len(), Subtype::ALL.len());
    }
}
