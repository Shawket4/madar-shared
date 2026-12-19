//! The request and response bodies of the payables endpoints (Release D,
//! `/purchasing/...`: payment terms, supplier bills, debit notes, openings,
//! supplier payments, statements, aging, the due schedule, the accountant's
//! ledger and the purchasing reports). Money is `i64` piastres; quantities and
//! exact unit prices are `f64` JSON numbers (stored `numeric(12,3)` and
//! `numeric(24,8)`); business dates are `"YYYY-MM-DD"` and instants RFC 3339,
//! both written as madar-time writes them.
//!
//! Optional request fields may be absent; optional response fields are
//! written as `null`. `SupplierDocFull` repeats `SupplierDoc`'s fields rather
//! than flattening them, so the OpenAPI schema and the generated clients see
//! one plain object. A document's `ref` (`BL-124`) is the Rust field `ref_`.
//!
//! With the `utoipa` feature each type is also the backend's OpenAPI schema,
//! and each query struct its `IntoParams`.

use madar_time::{Date, OffsetDateTime};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

/// `Option<Option<T>>` for a PATCH body: an absent field is `None` (leave it),
/// `null` is `Some(None)` (clear it), a value is `Some(Some(v))`.
pub fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// What a supplier document is: a bill (we owe more), a debit note (we owe less: goods returned or a price correction) or an opening balance (either sign).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    Bill,
    DebitNote,
    Opening,
}

impl DocKind {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            DocKind::Bill => "bill",
            DocKind::DebitNote => "debit_note",
            DocKind::Opening => "opening",
        }
    }

    /// The reference prefix: `BL-124`, `DN-9`, `OB-1`.
    pub fn ref_prefix(self) -> &'static str {
        match self {
            DocKind::Bill => "BL",
            DocKind::DebitNote => "DN",
            DocKind::Opening => "OB",
        }
    }
}

impl std::str::FromStr for DocKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "bill" => Ok(DocKind::Bill),
            "debit_note" => Ok(DocKind::DebitNote),
            "opening" => Ok(DocKind::Opening),
            other => Err(format!("unknown dockind '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for DocKind {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for DocKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A supplier document's lifecycle: draft, posted, reversed (by a counter document) or cancelled (a draft only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DocStatus {
    Draft,
    Posted,
    Reversed,
    Cancelled,
}

impl DocStatus {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            DocStatus::Draft => "draft",
            DocStatus::Posted => "posted",
            DocStatus::Reversed => "reversed",
            DocStatus::Cancelled => "cancelled",
        }
    }
}

impl std::str::FromStr for DocStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(DocStatus::Draft),
            "posted" => Ok(DocStatus::Posted),
            "reversed" => Ok(DocStatus::Reversed),
            "cancelled" => Ok(DocStatus::Cancelled),
            other => Err(format!("unknown docstatus '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for DocStatus {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for DocStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How much of a posted bill is settled, derived from its allocations and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PayState {
    NotPaid,
    Partial,
    Paid,
}

impl PayState {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            PayState::NotPaid => "not_paid",
            PayState::Partial => "partial",
            PayState::Paid => "paid",
        }
    }
}

impl std::str::FromStr for PayState {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "not_paid" => Ok(PayState::NotPaid),
            "partial" => Ok(PayState::Partial),
            "paid" => Ok(PayState::Paid),
            other => Err(format!("unknown paystate '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for PayState {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for PayState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A supplier payment's lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Draft,
    Posted,
    Reversed,
    Cancelled,
}

impl PaymentStatus {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            PaymentStatus::Draft => "draft",
            PaymentStatus::Posted => "posted",
            PaymentStatus::Reversed => "reversed",
            PaymentStatus::Cancelled => "cancelled",
        }
    }
}

impl std::str::FromStr for PaymentStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(PaymentStatus::Draft),
            "posted" => Ok(PaymentStatus::Posted),
            "reversed" => Ok(PaymentStatus::Reversed),
            "cancelled" => Ok(PaymentStatus::Cancelled),
            other => Err(format!("unknown paymentstatus '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for PaymentStatus {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for PaymentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How a supplier was paid. `till_cash` pays out of an open till and posts at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    TillCash,
    SafeCash,
    BankTransfer,
    Instapay,
    Cheque,
    Wallet,
}

impl PaymentMethod {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            PaymentMethod::TillCash => "till_cash",
            PaymentMethod::SafeCash => "safe_cash",
            PaymentMethod::BankTransfer => "bank_transfer",
            PaymentMethod::Instapay => "instapay",
            PaymentMethod::Cheque => "cheque",
            PaymentMethod::Wallet => "wallet",
        }
    }
}

impl std::str::FromStr for PaymentMethod {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "till_cash" => Ok(PaymentMethod::TillCash),
            "safe_cash" => Ok(PaymentMethod::SafeCash),
            "bank_transfer" => Ok(PaymentMethod::BankTransfer),
            "instapay" => Ok(PaymentMethod::Instapay),
            "cheque" => Ok(PaymentMethod::Cheque),
            "wallet" => Ok(PaymentMethod::Wallet),
            other => Err(format!("unknown paymentmethod '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for PaymentMethod {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for PaymentMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A payment-term line takes a share of the total (basis points) or a fixed amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TermLineKind {
    Percent,
    Fixed,
}

impl TermLineKind {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            TermLineKind::Percent => "percent",
            TermLineKind::Fixed => "fixed",
        }
    }
}

impl std::str::FromStr for TermLineKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "percent" => Ok(TermLineKind::Percent),
            "fixed" => Ok(TermLineKind::Fixed),
            other => Err(format!("unknown termlinekind '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for TermLineKind {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for TermLineKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// When a term line falls due: N days after the document date; the end of its month plus N days; or day N of the next month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DueMode {
    DaysAfter,
    EndOfMonthPlus,
    DayOfNextMonth,
}

impl DueMode {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            DueMode::DaysAfter => "days_after",
            DueMode::EndOfMonthPlus => "end_of_month_plus",
            DueMode::DayOfNextMonth => "day_of_next_month",
        }
    }
}

impl std::str::FromStr for DueMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "days_after" => Ok(DueMode::DaysAfter),
            "end_of_month_plus" => Ok(DueMode::EndOfMonthPlus),
            "day_of_next_month" => Ok(DueMode::DayOfNextMonth),
            other => Err(format!("unknown duemode '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for DueMode {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for DueMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a bill is matched against: what was received (net of returns) or what was ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum BillControl {
    #[default]
    Received,
    Ordered,
}

impl BillControl {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            BillControl::Received => "received",
            BillControl::Ordered => "ordered",
        }
    }
}

impl std::str::FromStr for BillControl {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "received" => Ok(BillControl::Received),
            "ordered" => Ok(BillControl::Ordered),
            other => Err(format!("unknown billcontrol '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for BillControl {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for BillControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How overdue an installment is on the as-of date: not due, 1-30, 31-60, 61-90 or over 90 days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AgingBucket {
    NotDue,
    D1_30,
    D31_60,
    D61_90,
    D90Plus,
}

impl AgingBucket {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            AgingBucket::NotDue => "not_due",
            AgingBucket::D1_30 => "d1_30",
            AgingBucket::D31_60 => "d31_60",
            AgingBucket::D61_90 => "d61_90",
            AgingBucket::D90Plus => "d90_plus",
        }
    }
}

impl std::str::FromStr for AgingBucket {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "not_due" => Ok(AgingBucket::NotDue),
            "d1_30" => Ok(AgingBucket::D1_30),
            "d31_60" => Ok(AgingBucket::D31_60),
            "d61_90" => Ok(AgingBucket::D61_90),
            "d90_plus" => Ok(AgingBucket::D90Plus),
            other => Err(format!("unknown agingbucket '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for AgingBucket {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for AgingBucket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A due-schedule group. Weeks start Saturday (madar-time `week_start`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DueGroup {
    Overdue,
    ThisWeek,
    NextWeek,
    Later,
}

impl DueGroup {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            DueGroup::Overdue => "overdue",
            DueGroup::ThisWeek => "this_week",
            DueGroup::NextWeek => "next_week",
            DueGroup::Later => "later",
        }
    }
}

impl std::str::FromStr for DueGroup {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "overdue" => Ok(DueGroup::Overdue),
            "this_week" => Ok(DueGroup::ThisWeek),
            "next_week" => Ok(DueGroup::NextWeek),
            "later" => Ok(DueGroup::Later),
            other => Err(format!("unknown duegroup '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for DueGroup {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for DueGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a statement or ledger line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    Bill,
    DebitNote,
    Opening,
    Payment,
    PaymentReversal,
}

impl LedgerKind {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            LedgerKind::Bill => "bill",
            LedgerKind::DebitNote => "debit_note",
            LedgerKind::Opening => "opening",
            LedgerKind::Payment => "payment",
            LedgerKind::PaymentReversal => "payment_reversal",
        }
    }

    /// The accountant's category for this kind.
    pub fn category(self) -> LedgerCategory {
        match self {
            LedgerKind::Bill => LedgerCategory::Bill,
            LedgerKind::DebitNote => LedgerCategory::DebitNote,
            LedgerKind::Opening => LedgerCategory::Opening,
            LedgerKind::Payment => LedgerCategory::Payment,
            LedgerKind::PaymentReversal => LedgerCategory::PaymentReversal,
        }
    }
}

impl std::str::FromStr for LedgerKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "bill" => Ok(LedgerKind::Bill),
            "debit_note" => Ok(LedgerKind::DebitNote),
            "opening" => Ok(LedgerKind::Opening),
            "payment" => Ok(LedgerKind::Payment),
            "payment_reversal" => Ok(LedgerKind::PaymentReversal),
            other => Err(format!("unknown ledgerkind '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for LedgerKind {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for LedgerKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The ledger CSV's category column: `AP_BILL`, `AP_DEBIT_NOTE`, `AP_OPENING`, `AP_PAYMENT`, `AP_PAYMENT_REVERSAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum LedgerCategory {
    #[serde(rename = "AP_BILL")]
    Bill,
    #[serde(rename = "AP_DEBIT_NOTE")]
    DebitNote,
    #[serde(rename = "AP_OPENING")]
    Opening,
    #[serde(rename = "AP_PAYMENT")]
    Payment,
    #[serde(rename = "AP_PAYMENT_REVERSAL")]
    PaymentReversal,
}

impl LedgerCategory {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            LedgerCategory::Bill => "AP_BILL",
            LedgerCategory::DebitNote => "AP_DEBIT_NOTE",
            LedgerCategory::Opening => "AP_OPENING",
            LedgerCategory::Payment => "AP_PAYMENT",
            LedgerCategory::PaymentReversal => "AP_PAYMENT_REVERSAL",
        }
    }
}

impl std::str::FromStr for LedgerCategory {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "AP_BILL" => Ok(LedgerCategory::Bill),
            "AP_DEBIT_NOTE" => Ok(LedgerCategory::DebitNote),
            "AP_OPENING" => Ok(LedgerCategory::Opening),
            "AP_PAYMENT" => Ok(LedgerCategory::Payment),
            "AP_PAYMENT_REVERSAL" => Ok(LedgerCategory::PaymentReversal),
            other => Err(format!("unknown ledgercategory '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for LedgerCategory {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for LedgerCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a price warning compares the bill price with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PriceAgainst {
    Order,
    Receipt,
}

impl PriceAgainst {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            PriceAgainst::Order => "order",
            PriceAgainst::Receipt => "receipt",
        }
    }
}

impl std::str::FromStr for PriceAgainst {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "order" => Ok(PriceAgainst::Order),
            "receipt" => Ok(PriceAgainst::Receipt),
            other => Err(format!("unknown priceagainst '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for PriceAgainst {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for PriceAgainst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where an allocation's money comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AllocationSource {
    Payment,
    DebitNote,
    Opening,
}

impl AllocationSource {
    /// The wire and Postgres label.
    pub fn as_str(self) -> &'static str {
        match self {
            AllocationSource::Payment => "payment",
            AllocationSource::DebitNote => "debit_note",
            AllocationSource::Opening => "opening",
        }
    }
}

impl std::str::FromStr for AllocationSource {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "payment" => Ok(AllocationSource::Payment),
            "debit_note" => Ok(AllocationSource::DebitNote),
            "opening" => Ok(AllocationSource::Opening),
            other => Err(format!("unknown allocationsource '{other}'",)),
        }
    }
}

/// So a backend can read the column as text.
impl TryFrom<String> for AllocationSource {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl std::fmt::Display for AllocationSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A match warning on a bill line or on the whole bill. Warnings never block
/// by themselves: the organization's `bill_match_blocks` setting decides
/// whether posting needs an approver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MatchWarning {
    /// Billed more than the base quantity.
    QtyOver {
        base: BillControl,
        billed_qty: f64,
        base_qty: f64,
        over_qty: f64,
    },
    /// The bill's unit price is off by more than the tolerance.
    PriceOff {
        against: PriceAgainst,
        /// Signed, basis points of the base price.
        diff_bp: i32,
        tolerance_bp: i32,
        /// Signed piastres: bill minus base, at the line's quantity.
        amount: i64,
    },
    /// Another posted or reversed bill of the supplier has this number.
    DuplicateNumber {
        other_doc_id: Uuid,
        other_ref: String,
    },
}

impl MatchWarning {
    /// The duplicate-number warning (found by a lookup the server makes).
    pub fn duplicate_number(other_doc_id: Uuid, other_ref: impl Into<String>) -> Self {
        MatchWarning::DuplicateNumber {
            other_doc_id,
            other_ref: other_ref.into(),
        }
    }
}

/// A purchase order a document refers to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PoRef {
    pub id: Uuid,
    pub reference: Option<String>,
}

/// `GET/PUT /purchasing/orgs/{org_id}/settings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchasingSettings {
    pub po_approve_over: Option<i64>,
    pub bill_control: BillControl,
    pub bill_price_tolerance_bp: i32,
    pub bill_match_blocks: bool,
}

/// `PUT /purchasing/orgs/{org_id}/settings`. Every field optional; an absent
/// field is unchanged and `po_approve_over: null` clears the threshold.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdatePurchasingSettings {
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<i64>, nullable))]
    pub po_approve_over: Option<Option<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill_control: Option<BillControl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill_price_tolerance_bp: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill_match_blocks: Option<bool>,
}

/// One line of a payment term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PaymentTermLine {
    pub id: Uuid,
    pub seq: i32,
    pub kind: TermLineKind,
    pub percent_bp: Option<i32>,
    pub amount: Option<i64>,
    pub due_mode: DueMode,
    pub days: i32,
    pub day_of_month: Option<i32>,
}

/// A payment term ("half in 30 days, the rest in 60").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PaymentTerm {
    pub id: Uuid,
    pub org_id: Uuid,
    pub name: String,
    pub note: Option<String>,
    pub is_active: bool,
    pub lines: Vec<PaymentTermLine>,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub updated_at: OffsetDateTime,
}

/// A payment-term line in a request. The LAST line takes the remainder whatever its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PaymentTermLineInput {
    pub kind: TermLineKind,
    pub percent_bp: Option<i32>,
    pub amount: Option<i64>,
    pub due_mode: DueMode,
    pub days: Option<i32>,
    pub day_of_month: Option<i32>,
}

/// `POST/PATCH` a payment term; `lines` replace all, at least one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PaymentTermInput {
    pub name: String,
    pub note: Option<String>,
    pub is_active: Option<bool>,
    pub lines: Vec<PaymentTermLineInput>,
}

/// A supplier document in a list (a bill, debit note or opening balance).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierDoc {
    pub id: Uuid,
    pub org_id: Uuid,
    pub kind: DocKind,
    pub number: i32,
    /// `BL-124`, `DN-9`, `OB-1`.
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub branch_id: Option<Uuid>,
    pub branch_name: Option<String>,
    pub status: DocStatus,
    pub on_hold: bool,
    pub hold_note: Option<String>,
    /// The supplier's own number for it.
    pub supplier_number: Option<String>,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub doc_date: Date,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    pub payment_term_id: Option<Uuid>,
    pub subtotal: i64,
    pub vat: i64,
    /// An opening may be negative.
    pub total: i64,
    pub allocated: i64,
    /// For a debit note or negative opening: the credit not yet set against a bill (on account).
    pub residual: i64,
    /// Posted bills and positive openings only.
    pub pay_state: Option<PayState>,
    pub purchase_orders: Vec<PoRef>,
    pub delivered_to: Vec<String>,
    pub reverses_id: Option<Uuid>,
    pub reverses_ref: Option<String>,
    pub reversed_by_id: Option<Uuid>,
    pub return_id: Option<Uuid>,
    pub applies_to_doc_id: Option<Uuid>,
    pub applies_to_ref: Option<String>,
    pub eta_uuid: Option<String>,
    pub note: Option<String>,
    pub match_warning_count: i32,
    pub approved_by: Option<Uuid>,
    #[serde(with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub posted_at: Option<OffsetDateTime>,
    pub posted_by: Option<Uuid>,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
}

/// One line of a supplier document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierDocLine {
    pub id: Uuid,
    pub position: i32,
    pub purchase_order_line_id: Option<Uuid>,
    pub purchase_order_id: Option<Uuid>,
    pub goods_receipt_line_id: Option<Uuid>,
    pub org_ingredient_id: Option<Uuid>,
    pub item_name: Option<String>,
    pub expense_category: Option<String>,
    pub description: Option<String>,
    pub quantity: f64,
    pub purchase_unit: Option<String>,
    pub unit_price_exact: f64,
    pub line_subtotal: i64,
    pub vat_rate_bp: i32,
    pub vat: i64,
    pub line_total: i64,
}

/// One frozen installment of a posted bill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DocInstallment {
    pub id: Uuid,
    pub seq: i32,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub due_date: Date,
    pub amount: i64,
    pub allocated: i64,
    pub residual: i64,
}

/// Money set against an installment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AllocationView {
    pub id: Uuid,
    pub from_kind: AllocationSource,
    pub from_id: Uuid,
    pub from_ref: String,
    pub to_doc_id: Uuid,
    pub to_ref: String,
    pub installment_id: Uuid,
    pub installment_seq: i32,
    pub amount: i64,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub allocated_on: Date,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub released_on: Option<Date>,
}

/// A supplier document with its lines, installments and allocations (to it, or from it for a credit). Repeats `SupplierDoc`'s fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierDocFull {
    pub id: Uuid,
    pub org_id: Uuid,
    pub kind: DocKind,
    pub number: i32,
    /// `BL-124`, `DN-9`, `OB-1`.
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub branch_id: Option<Uuid>,
    pub branch_name: Option<String>,
    pub status: DocStatus,
    pub on_hold: bool,
    pub hold_note: Option<String>,
    /// The supplier's own number for it.
    pub supplier_number: Option<String>,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub doc_date: Date,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    pub payment_term_id: Option<Uuid>,
    pub subtotal: i64,
    pub vat: i64,
    /// An opening may be negative.
    pub total: i64,
    pub allocated: i64,
    /// For a debit note or negative opening: the credit not yet set against a bill (on account).
    pub residual: i64,
    /// Posted bills and positive openings only.
    pub pay_state: Option<PayState>,
    pub purchase_orders: Vec<PoRef>,
    pub delivered_to: Vec<String>,
    pub reverses_id: Option<Uuid>,
    pub reverses_ref: Option<String>,
    pub reversed_by_id: Option<Uuid>,
    pub return_id: Option<Uuid>,
    pub applies_to_doc_id: Option<Uuid>,
    pub applies_to_ref: Option<String>,
    pub eta_uuid: Option<String>,
    pub note: Option<String>,
    pub match_warning_count: i32,
    pub approved_by: Option<Uuid>,
    #[serde(with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub posted_at: Option<OffsetDateTime>,
    pub posted_by: Option<Uuid>,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
    pub lines: Vec<SupplierDocLine>,
    pub installments: Vec<DocInstallment>,
    pub allocations: Vec<AllocationView>,
}

/// One page of supplier documents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierDocPage {
    pub items: Vec<SupplierDoc>,
    pub total: i64,
}

/// `GET /purchasing/orgs/{org_id}/docs`. `limit` defaults to 50 (max 500).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ListDocsQuery {
    pub kind: Option<DocKind>,
    pub status: Option<DocStatus>,
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
    pub pay_state: Option<PayState>,
    pub on_hold: Option<bool>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub from: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub to: Option<Date>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// A document line in a request. `line_subtotal` (piastres excluding VAT) is the truth; `unit_price` is used only without it (subtotal = round half away of quantity times price).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DocLineInput {
    pub purchase_order_line_id: Option<Uuid>,
    pub goods_receipt_line_id: Option<Uuid>,
    pub org_ingredient_id: Option<Uuid>,
    pub expense_category: Option<String>,
    pub description: Option<String>,
    /// Default 1.
    #[serde(default = "one")]
    pub quantity: f64,
    pub purchase_unit: Option<String>,
    pub line_subtotal: Option<i64>,
    pub unit_price: Option<f64>,
    /// Default 0.
    pub vat_rate_bp: Option<i32>,
    /// Overrides the rate.
    pub vat: Option<i64>,
}

/// `POST /purchasing/orgs/{org_id}/docs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateSupplierDoc {
    pub kind: DocKind,
    pub supplier_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub supplier_number: Option<String>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub doc_date: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    pub payment_term_id: Option<Uuid>,
    /// May be empty for an opening balance or a debit note that prefills from `return_id`.
    #[serde(default)]
    pub lines: Vec<DocLineInput>,
    /// Opening balance only, signed.
    pub total: Option<i64>,
    /// Debit note: the bill it is set against.
    pub applies_to_doc_id: Option<Uuid>,
    /// Debit note: prefills the lines when `lines` is empty.
    pub return_id: Option<Uuid>,
    pub eta_uuid: Option<String>,
    pub note: Option<String>,
    pub client_ref: Option<Uuid>,
}

/// `PATCH /purchasing/docs/{id}` (a draft). `lines`, when given, replaces them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateSupplierDoc {
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
    pub supplier_number: Option<String>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub doc_date: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub due_date: Option<Date>,
    pub payment_term_id: Option<Uuid>,
    pub lines: Option<Vec<DocLineInput>>,
    pub total: Option<i64>,
    pub applies_to_doc_id: Option<Uuid>,
    pub return_id: Option<Uuid>,
    pub eta_uuid: Option<String>,
    pub note: Option<String>,
}

/// `POST /purchasing/orgs/{org_id}/docs/from-orders`: a draft bill of what is left to bill on the orders.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BillFromOrders {
    pub purchase_order_ids: Vec<Uuid>,
    pub supplier_number: Option<String>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub doc_date: Option<Date>,
    pub branch_id: Option<Uuid>,
    pub client_ref: Option<Uuid>,
}

/// The three-way match of one bill line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DocMatchLine {
    pub doc_line_id: Uuid,
    pub purchase_order_id: Uuid,
    pub purchase_order_line_id: Uuid,
    pub item_name: String,
    pub purchase_unit: String,
    pub ordered_qty: f64,
    pub received_qty: f64,
    pub returned_qty: f64,
    /// All non-cancelled documents including this one, net of debit notes.
    pub billed_qty: f64,
    pub to_bill_qty: f64,
    pub po_unit_price: f64,
    pub receipt_unit_price: Option<f64>,
    pub bill_unit_price: f64,
    pub po_line_total: i64,
    pub receipt_line_total: Option<i64>,
    pub bill_line_total: i64,
    pub warnings: Vec<MatchWarning>,
}

/// `GET /purchasing/docs/{id}/match`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DocMatch {
    pub doc_id: Uuid,
    pub bill_control: BillControl,
    pub tolerance_bp: i32,
    pub match_blocks: bool,
    pub blocks_posting: bool,
    pub can_approve: bool,
    pub lines: Vec<DocMatchLine>,
    /// Document level: duplicate number.
    pub warnings: Vec<MatchWarning>,
}

/// `POST /purchasing/docs/{id}/post`. `approve` is needed when the organization blocks on warnings and the bill has some (and requires `purchasing.bills.approve`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PostDocRequest {
    pub approve: Option<bool>,
}

/// Reverse a posted document or payment. `reason` is required and not blank; `date` defaults to today.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReverseRequest {
    pub reason: String,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub date: Option<Date>,
}

/// `POST /purchasing/docs/{id}/reverse`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReverseDocResult {
    pub doc: SupplierDocFull,
    pub counter: SupplierDocFull,
}

/// `POST /purchasing/docs/{id}/hold`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct HoldRequest {
    pub on_hold: bool,
    pub note: Option<String>,
}

/// Set `amount` piastres against an installment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AllocationInput {
    pub installment_id: Uuid,
    pub amount: i64,
}

/// `PUT .../allocations`: replaces the active set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PutAllocations {
    pub allocations: Vec<AllocationInput>,
}

/// A payment to a supplier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierPayment {
    pub id: Uuid,
    pub org_id: Uuid,
    pub number: i32,
    /// `PY-44`.
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub branch_id: Option<Uuid>,
    pub branch_name: Option<String>,
    pub status: PaymentStatus,
    pub method: PaymentMethod,
    pub amount: i64,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub scheduled_for: Option<Date>,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub paid_on: Option<Date>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub till_id: Option<Uuid>,
    pub till_cash_movement_id: Option<Uuid>,
    pub allocated: i64,
    pub unallocated: i64,
    pub allocations: Vec<AllocationView>,
    #[serde(with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub posted_at: Option<OffsetDateTime>,
    pub posted_by: Option<Uuid>,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub reversed_on: Option<Date>,
    pub reverse_reason: Option<String>,
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
}

/// One page of supplier payments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierPaymentPage {
    pub items: Vec<SupplierPayment>,
    pub total: i64,
}

/// `GET /purchasing/orgs/{org_id}/payments`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ListPaymentsQuery {
    pub status: Option<PaymentStatus>,
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
    pub method: Option<PaymentMethod>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub from: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub to: Option<Date>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// `POST /purchasing/orgs/{org_id}/payments`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateSupplierPayment {
    pub supplier_id: Uuid,
    pub method: PaymentMethod,
    pub amount: i64,
    pub branch_id: Option<Uuid>,
    /// Required for `till_cash`.
    pub till_id: Option<Uuid>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub scheduled_for: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub paid_on: Option<Date>,
    pub reference: Option<String>,
    pub note: Option<String>,
    /// Default false.
    #[serde(default)]
    pub post: bool,
    pub allocations: Option<Vec<AllocationInput>>,
    /// Default true: oldest due first.
    #[serde(default = "yes")]
    pub auto_allocate: bool,
    pub client_ref: Option<Uuid>,
}

/// One installment to schedule a payment for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ScheduleItem {
    pub installment_id: Uuid,
    pub amount: Option<i64>,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub scheduled_for: Date,
}

/// `POST /purchasing/orgs/{org_id}/payments/schedule`: one draft per (supplier, date).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SchedulePayments {
    pub items: Vec<ScheduleItem>,
    /// Default bank transfer.
    pub method: Option<PaymentMethod>,
    pub client_ref: Option<Uuid>,
}

/// `POST /purchasing/payments/{id}/post`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PostPaymentRequest {
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub paid_on: Option<Date>,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
}

/// `GET /purchasing/suppliers/{id}/statement`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct StatementQuery {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    pub branch_id: Option<Uuid>,
}

/// One line of a supplier statement; `balance` is what we owe after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StatementLine {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    pub kind: LedgerKind,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub doc_id: Option<Uuid>,
    pub payment_id: Option<Uuid>,
    pub supplier_number: Option<String>,
    pub purchase_orders: Vec<PoRef>,
    pub return_ref: Option<String>,
    pub reverses_ref: Option<String>,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub delivered_to: Vec<String>,
    pub debit: i64,
    pub credit: i64,
    pub balance: i64,
}

/// A supplier's statement for a period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierStatement {
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub supplier_tax_id: Option<String>,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    pub branch_id: Option<Uuid>,
    pub opening_balance: i64,
    pub lines: Vec<StatementLine>,
    pub total_debit: i64,
    pub total_credit: i64,
    pub closing_balance: i64,
}

/// `GET /purchasing/orgs/{org_id}/supplier-balances`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct BalancesQuery {
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub as_of: Option<Date>,
    pub branch_id: Option<Uuid>,
}

/// What we owe one supplier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierBalanceRow {
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub balance: i64,
    pub overdue: i64,
    pub on_account: i64,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub last_payment_on: Option<Date>,
    pub last_payment_amount: Option<i64>,
    pub open_bills: i32,
}

/// Supplier balances as of a date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierBalances {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub as_of: Date,
    pub rows: Vec<SupplierBalanceRow>,
    pub total_balance: i64,
    pub total_overdue: i64,
}

/// `GET /purchasing/orgs/{org_id}/aging`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct AgingQuery {
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub as_of: Option<Date>,
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
}

/// One supplier's aging; `total` = the buckets minus `on_account`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AgingRow {
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub not_due: i64,
    pub d1_30: i64,
    pub d31_60: i64,
    pub d61_90: i64,
    pub d90_plus: i64,
    pub on_account: i64,
    pub total: i64,
}

/// The aging report's totals row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AgingTotals {
    pub not_due: i64,
    pub d1_30: i64,
    pub d31_60: i64,
    pub d61_90: i64,
    pub d90_plus: i64,
    pub on_account: i64,
    pub total: i64,
}

/// Payables aging as of a date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AgingReport {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub as_of: Date,
    pub rows: Vec<AgingRow>,
    pub totals: AgingTotals,
}

/// `GET /purchasing/orgs/{org_id}/due`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct DueQuery {
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub until: Option<Date>,
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
}

/// One installment on the due schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DueLine {
    pub installment_id: Uuid,
    pub doc_id: Uuid,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub branch_name: Option<String>,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub due_date: Date,
    pub seq: i32,
    pub installments_of: i32,
    pub amount: i64,
    pub residual: i64,
    /// Sum of draft-payment allocations on it.
    pub scheduled: i64,
}

/// One group of the due schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DueGroupView {
    pub group: DueGroup,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub from: Option<Date>,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub to: Option<Date>,
    pub cash_needed: i64,
    pub lines: Vec<DueLine>,
}

/// What falls due: always the four groups, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DueSchedule {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub today: Date,
    pub groups: Vec<DueGroupView>,
}

/// `GET /purchasing/orgs/{org_id}/ledger`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct LedgerQuery {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    pub supplier_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
}

/// One row of the accountant's ledger CSV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LedgerRow {
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub supplier_tax_id: Option<String>,
    pub kind: LedgerKind,
    pub category: LedgerCategory,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_number: Option<String>,
    pub branch_name: Option<String>,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
    pub subtotal: i64,
    pub vat: i64,
    pub debit: i64,
    pub credit: i64,
    pub note: Option<String>,
}

/// The purchasing reports' query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ReportQuery {
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub from: Option<Date>,
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub to: Option<Date>,
    pub branch_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
}

/// Receipts minus returns per month, supplier, branch and item, in base units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseReportRow {
    pub month: String,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub branch_id: Uuid,
    pub branch_name: String,
    pub org_ingredient_id: Uuid,
    pub item_name: String,
    pub unit: String,
    pub qty_received: f64,
    pub qty_returned: f64,
    pub qty_net: f64,
    pub value_received: i64,
    pub value_returned: i64,
    pub value_net: i64,
}

/// One open purchase-order line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct OpenPoRow {
    pub purchase_order_id: Uuid,
    pub reference: Option<String>,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub branch_id: Uuid,
    pub branch_name: String,
    pub status: String,
    #[serde(with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub expected_at: Option<Date>,
    pub late: bool,
    pub purchase_order_line_id: Uuid,
    pub item_name: String,
    pub purchase_unit: String,
    pub ordered: f64,
    pub received: f64,
    pub returned: f64,
    pub remaining: f64,
    pub remaining_value: i64,
}

/// A supplier's delivery performance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierPerformanceRow {
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub orders: i32,
    pub qty_ordered: f64,
    pub qty_received: f64,
    pub qty_on_time: f64,
    pub on_time_bp: Option<i32>,
    pub fill_bp: Option<i32>,
    pub avg_lead_days: Option<f64>,
}

/// Purchase price variance of one billed line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PpvRow {
    pub doc_id: Uuid,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_name: String,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub doc_date: Date,
    pub purchase_order_line_id: Uuid,
    pub item_name: String,
    pub purchase_unit: String,
    pub quantity: f64,
    pub po_unit_price: f64,
    pub receipt_unit_price: Option<f64>,
    pub bill_unit_price: f64,
    /// Bill subtotal minus quantity times the receipt price, else the PO price.
    pub variance: i64,
}

/// A bill that carries match warnings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct WarnedBill {
    pub doc_id: Uuid,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub supplier_name: String,
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub doc_date: Date,
    pub status: DocStatus,
    pub warnings: Vec<MatchWarning>,
}

/// Received goods not yet billed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceivedNotBilled {
    pub purchase_order_id: Uuid,
    pub reference: Option<String>,
    pub supplier_name: Option<String>,
    pub branch_name: String,
    pub purchase_order_line_id: Uuid,
    pub item_name: String,
    pub purchase_unit: String,
    pub qty_to_bill: f64,
    pub value: i64,
}

/// Billed goods not (fully) received.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BilledNotReceived {
    pub doc_id: Uuid,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub purchase_order_id: Uuid,
    pub purchase_order_line_id: Uuid,
    pub item_name: String,
    pub billed_qty: f64,
    pub received_qty: f64,
}

/// `GET .../reports/match-exceptions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MatchExceptions {
    pub warned_bills: Vec<WarnedBill>,
    pub received_not_billed: Vec<ReceivedNotBilled>,
    pub billed_not_received: Vec<BilledNotReceived>,
}

/// Input VAT per month and branch (posted bills minus posted debit notes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InputVatRow {
    pub month: String,
    pub branch_id: Option<Uuid>,
    pub branch_name: Option<String>,
    pub bills: i32,
    pub subtotal: i64,
    pub vat: i64,
    pub total: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_categories_carry_the_ap_prefix_on_the_wire() {
        for (c, s) in [
            (LedgerCategory::Bill, "AP_BILL"),
            (LedgerCategory::DebitNote, "AP_DEBIT_NOTE"),
            (LedgerCategory::Opening, "AP_OPENING"),
            (LedgerCategory::Payment, "AP_PAYMENT"),
            (LedgerCategory::PaymentReversal, "AP_PAYMENT_REVERSAL"),
        ] {
            assert_eq!(
                serde_json::to_value(c).expect("serializes"),
                serde_json::json!(s)
            );
            assert_eq!(c.as_str(), s);
            assert_eq!(
                serde_json::from_value::<LedgerCategory>(serde_json::json!(s)).expect("reads"),
                c
            );
        }
    }
}
