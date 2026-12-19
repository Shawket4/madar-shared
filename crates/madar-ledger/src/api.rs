//! The request and response bodies of the accounting endpoints (Release D3,
//! `/accounting/...`: settings, chart of accounts, mapping, journal entries,
//! the not-posted list, the poster, the financial statements and the exports).
//! Contract: `~/work/sweep/fixes/d-accounting.md` section F.1.
//!
//! Money is `i64` piastres; business dates are `"YYYY-MM-DD"` and instants
//! RFC 3339, written as madar-time writes them. Optional request fields may be
//! absent; optional response fields are written as `null`. A document's `ref`
//! (`JE-12`) is the Rust field `ref_` and an account's `type` the field
//! `type_`. The roles, subtypes, source types and entry kinds are the enums of
//! [`crate::types`].
//!
//! With the `utoipa` feature each type is also the backend's OpenAPI schema,
//! and each query struct its `IntoParams`.

use madar_time::{Date, OffsetDateTime};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use crate::types::{AccountType, EntryKind, Role, SourceType, Subtype};

/// `Option<Option<T>>` for a PATCH body: an absent field is `None` (leave it),
/// `null` is `Some(None)` (clear it), a value is `Some(Some(v))`.
pub fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// The same for a business date written as madar-time writes it.
mod double_date_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<Option<Date>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(inner) => madar_time::ser::date_opt::serialize(inner, s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Date>>, D::Error> {
        madar_time::ser::date_opt::deserialize(d).map(Some)
    }
}

/// Where a manual or automatic entry is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EntryStatus {
    /// Written but not in the books (manual entries only).
    Draft,
    /// In the books; immutable.
    Posted,
    /// A manual entry that was reversed by another entry.
    Reversed,
}

impl EntryStatus {
    /// The wire and Postgres text.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryStatus::Draft => "draft",
            EntryStatus::Posted => "posted",
            EntryStatus::Reversed => "reversed",
        }
    }

    /// The status of a wire / Postgres text.
    pub fn parse(s: &str) -> Option<EntryStatus> {
        match s {
            "draft" => Some(EntryStatus::Draft),
            "posted" => Some(EntryStatus::Posted),
            "reversed" => Some(EntryStatus::Reversed),
            _ => None,
        }
    }

    /// Every status.
    pub const ALL: &'static [EntryStatus] = &[
        EntryStatus::Draft,
        EntryStatus::Posted,
        EntryStatus::Reversed,
    ];
}

// ── settings ───────────────────────────────────────────────────────────────

/// `GET /accounting/orgs/{org_id}/settings`: the books' state. The first call
/// seeds the chart of accounts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AccountingSettings {
    /// The organisation.
    pub org_id: Uuid,
    /// True once a start date is set (the poster only works for set-up orgs).
    pub set_up: bool,
    /// The accounting start date: nothing before it is posted.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub start_date: Option<Date>,
    /// The lock date: no entry may be dated on or before it.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub lock_date: Option<Date>,
    /// The month (1 to 12) the fiscal year starts in.
    pub fiscal_year_start_month: i32,
    /// The chart template the books were seeded from (`eg_fnb_v1`).
    pub template: String,
    /// The last day every automatic stream is fully posted through.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub posted_through: Option<Date>,
    /// When the poster last ran for this org.
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub last_run_at: Option<OffsetDateTime>,
    /// How many documents are on the not-posted list.
    pub unposted_count: i64,
    /// How many posted or reversed entries exist.
    pub entries_count: i64,
    /// The poster's last error, if its last run failed.
    pub last_error: Option<String>,
}

/// `PUT /accounting/orgs/{org_id}/settings`. Every field optional; an absent
/// field is unchanged and `lock_date: null` clears the lock.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateAccountingSettings {
    /// The accounting start date (refused once entries exist).
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<Date>,
    /// The lock date; `null` clears it.
    #[serde(
        default,
        with = "double_date_opt",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date, nullable))]
    pub lock_date: Option<Option<Date>>,
    /// The month (1 to 12) the fiscal year starts in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fiscal_year_start_month: Option<i32>,
}

// ── accounts ───────────────────────────────────────────────────────────────

/// `GET /accounting/orgs/{org_id}/accounts` (query).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct AccountsQuery {
    /// Also list archived accounts (default false).
    #[serde(default)]
    pub include_archived: Option<bool>,
}

/// One account of the chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Account {
    /// The account.
    pub id: Uuid,
    /// The organisation.
    pub org_id: Uuid,
    /// The account code (`1110`), unique per org.
    pub code: String,
    /// English name.
    pub name_en: String,
    /// Arabic name.
    pub name_ar: String,
    /// The name in the caller's language (`Accept-Language: ar` gives `name_ar`).
    pub name: String,
    /// The type, which follows the subtype.
    #[serde(rename = "type")]
    pub type_: AccountType,
    /// The subtype.
    pub subtype: Subtype,
    /// The parent account (display grouping only).
    pub parent_id: Option<Uuid>,
    /// The template key of a seeded account.
    pub template_key: Option<String>,
    /// False once archived.
    pub is_active: bool,
    /// True when any journal line uses the account.
    pub used: bool,
    /// The mapping roles that point at this account.
    pub mapped_roles: Vec<String>,
    /// The all-time balance, signed by the account's normal side.
    pub balance: i64,
}

/// `POST /accounting/orgs/{org_id}/accounts`. The type follows the subtype.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateAccount {
    /// The account code (1 to 16 of letters, digits, dot, dash).
    pub code: String,
    /// English name.
    pub name_en: String,
    /// Arabic name.
    pub name_ar: String,
    /// The subtype.
    pub subtype: Subtype,
    /// The parent account.
    #[serde(default)]
    pub parent_id: Option<Uuid>,
}

/// `PATCH /accounting/accounts/{id}`. Every field optional; an absent field is
/// unchanged and `parent_id: null` clears the parent.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateAccount {
    /// The new code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The new English name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    /// The new Arabic name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    /// The new subtype (refused when it changes the type of a used account).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtype: Option<Subtype>,
    /// The new parent; `null` clears it.
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Uuid>, nullable))]
    pub parent_id: Option<Option<Uuid>>,
    /// Archive (false) or restore (true) the account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

// ── mapping ────────────────────────────────────────────────────────────────

/// One row of the account mapping: a role (and what narrows it) and its account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MappingRow {
    /// The role.
    pub role: Role,
    /// What narrows the role: a payment method name, a branch id, a payout type,
    /// a supplier payment method, an expense category; empty is the org default.
    #[serde(rename = "ref", default)]
    pub ref_: String,
    /// A label for `ref` (method label, branch name, or the words key of a type).
    pub ref_label: String,
    /// The mapped account, if any.
    pub account_id: Option<Uuid>,
    /// The template's default account for this row.
    pub default_account_id: Option<Uuid>,
    /// The subtypes an account may have to be mapped here.
    pub allowed: Vec<Subtype>,
    /// True when posting cannot work without this row.
    pub required: bool,
}

/// `GET /accounting/orgs/{org_id}/mapping`: every role crossed with every ref
/// the org has today.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AccountMapping {
    /// The rows.
    pub rows: Vec<MappingRow>,
}

/// One row of a mapping change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PutMappingRow {
    /// The role.
    pub role: Role,
    /// What narrows the role (see [`MappingRow::ref_`]).
    #[serde(rename = "ref", default)]
    pub ref_: String,
    /// The account to map; `null` removes the row (it falls back to the default).
    #[serde(default)]
    pub account_id: Option<Uuid>,
}

/// `PUT /accounting/orgs/{org_id}/mapping`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PutAccountMapping {
    /// The rows to set or remove.
    pub rows: Vec<PutMappingRow>,
}

// ── journal ────────────────────────────────────────────────────────────────

/// One line of a journal entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct JournalLine {
    /// The line.
    pub id: Uuid,
    /// Its order in the entry.
    pub position: i32,
    /// The account.
    pub account_id: Uuid,
    /// The account's code.
    pub account_code: String,
    /// The account's name in the caller's language.
    pub account_name: String,
    /// The debit amount (0 on a credit line).
    pub debit: i64,
    /// The credit amount (0 on a debit line).
    pub credit: i64,
    /// The location the line belongs to.
    pub branch_id: Option<Uuid>,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The supplier the line belongs to.
    pub supplier_id: Option<Uuid>,
    /// The supplier's name.
    pub supplier_name: Option<String>,
    /// A line note.
    pub label: Option<String>,
    /// The mapping role that produced the line (absent on manual lines).
    pub role: Option<Role>,
}

/// A journal entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct JournalEntry {
    /// The entry.
    pub id: Uuid,
    /// The organisation.
    pub org_id: Uuid,
    /// The number, minted at posting (absent on a draft).
    pub number: Option<i32>,
    /// The reference (`JE-12`), absent on a draft.
    #[serde(rename = "ref")]
    pub ref_: Option<String>,
    /// The accounting date.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// When the event happened, if the entry was moved past the lock date.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub event_date: Option<Date>,
    /// What kind of entry.
    pub kind: EntryKind,
    /// Where it is in its life.
    pub status: EntryStatus,
    /// The source type of an automatic entry.
    pub source_type: Option<SourceType>,
    /// The source document or day stream.
    pub source_id: Option<Uuid>,
    /// Which posting of the source this is (1, 2, ...).
    pub source_version: Option<i32>,
    /// The source's display reference (`BL-124`, `Branch A · 2026-12-19`).
    pub source_ref: Option<String>,
    /// The location of a day-stream entry.
    pub branch_id: Option<Uuid>,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The memo.
    pub memo: Option<String>,
    /// The entry this one reverses.
    pub reverses_id: Option<Uuid>,
    /// That entry's reference.
    pub reverses_ref: Option<String>,
    /// The entry that reversed this one.
    pub reversed_by_id: Option<Uuid>,
    /// That entry's reference.
    pub reversed_by_ref: Option<String>,
    /// The sum of the debits.
    pub total: i64,
    /// The lines (empty in lists).
    pub lines: Vec<JournalLine>,
    /// When it was created.
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub created_at: OffsetDateTime,
    /// Who created it (absent for the poster).
    pub created_by: Option<Uuid>,
    /// That person's name.
    pub created_by_name: Option<String>,
    /// When it was posted.
    #[serde(default, with = "madar_time::ser::instant_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = DateTime))]
    pub posted_at: Option<OffsetDateTime>,
    /// Who posted it.
    pub posted_by: Option<Uuid>,
    /// That person's name.
    pub posted_by_name: Option<String>,
}

/// `GET /accounting/orgs/{org_id}/entries` (query). `limit` defaults to 50
/// (max 500).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct EntriesQuery {
    /// Entries dated on or after this day.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub from: Option<Date>,
    /// Entries dated on or before this day.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub to: Option<Date>,
    /// Only this source type.
    pub source_type: Option<SourceType>,
    /// Only this kind.
    pub kind: Option<EntryKind>,
    /// Only this status.
    pub status: Option<EntryStatus>,
    /// Only entries with a line on this account.
    pub account_id: Option<Uuid>,
    /// Only this location.
    pub branch_id: Option<Uuid>,
    /// Search the reference, memo and source reference.
    pub q: Option<String>,
    /// Page size (default 50, max 500).
    pub limit: Option<i64>,
    /// Rows to skip.
    pub offset: Option<i64>,
}

/// A page of journal entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct JournalEntryPage {
    /// The entries (without lines).
    pub items: Vec<JournalEntry>,
    /// How many entries match in all.
    pub total: i64,
}

/// One line of a manual entry: exactly one of `debit` / `credit` above 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct JournalLineInput {
    /// The account.
    pub account_id: Uuid,
    /// The debit amount.
    #[serde(default)]
    pub debit: Option<i64>,
    /// The credit amount.
    #[serde(default)]
    pub credit: Option<i64>,
    /// The location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    /// The supplier.
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    /// A line note.
    #[serde(default)]
    pub label: Option<String>,
}

/// `POST /accounting/orgs/{org_id}/entries`: a manual entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreateJournalEntry {
    /// The accounting date.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// The memo.
    #[serde(default)]
    pub memo: Option<String>,
    /// `manual` (default) or `opening`.
    #[serde(default)]
    pub kind: Option<EntryKind>,
    /// The lines.
    pub lines: Vec<JournalLineInput>,
    /// Post it now (needs `accounting.entries.post`); otherwise it stays a draft.
    #[serde(default)]
    pub post: Option<bool>,
    /// A client reference that makes a retried create harmless.
    #[serde(default)]
    pub client_ref: Option<Uuid>,
}

/// `PATCH /accounting/entries/{id}`: a draft only; `lines` replace the old ones.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UpdateJournalEntry {
    /// The new date.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<Date>,
    /// The new memo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    /// The new lines (replace the old ones).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<JournalLineInput>>,
}

/// `POST /accounting/entries/{id}/reverse`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReverseJournalEntry {
    /// The reversal's date (default today in the branch's zone).
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub date: Option<Date>,
    /// Why (not blank).
    pub reason: String,
}

// ── not posted, poster ─────────────────────────────────────────────────────

/// `GET /accounting/orgs/{org_id}/unposted` (query).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct UnpostedQuery {
    /// Only this location.
    pub branch_id: Option<Uuid>,
    /// Only this source type.
    pub source_type: Option<SourceType>,
}

/// A document the poster could not post, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UnpostedDocument {
    /// The source type.
    pub source_type: SourceType,
    /// The source document or day stream.
    pub source_id: Uuid,
    /// Its display reference.
    pub source_ref: String,
    /// The location.
    pub branch_id: Option<Uuid>,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The business date.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub business_date: Option<Date>,
    /// `ACC_MAPPING_MISSING`, `ACC_ACCOUNT_ARCHIVED` or `ACC_RULE_FAILED`.
    pub reason_code: String,
    /// The reason's variables (`{role, ref}`...).
    #[cfg_attr(feature = "utoipa", schema(value_type = Object))]
    pub reason_vars: serde_json::Value,
    /// When the poster first saw it.
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub first_seen_at: OffsetDateTime,
    /// When it last tried.
    #[serde(with = "madar_time::ser::instant")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = DateTime))]
    pub last_checked_at: OffsetDateTime,
    /// How many times it tried.
    pub attempts: i32,
}

/// `POST /accounting/orgs/{org_id}/post-now`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PostNowRequest {
    /// Only these sources; empty or absent is the whole org.
    #[serde(default)]
    pub source_ids: Option<Vec<Uuid>>,
}

/// What a poster run did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PosterRunResult {
    /// How many entries it posted.
    pub entries_posted: i64,
    /// How many documents remain unposted.
    pub unposted: i64,
    /// The day the books are posted through.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub through: Option<Date>,
    /// How long it took, in milliseconds.
    pub took_ms: i64,
}

// ── reports ────────────────────────────────────────────────────────────────

/// `GET .../reports/trial-balance` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct TrialBalanceQuery {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
}

/// `GET .../reports/profit-loss` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ProfitLossQuery {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    /// First day of the comparison period.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub compare_from: Option<Date>,
    /// Last day of the comparison period.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub compare_to: Option<Date>,
    /// Split every row by location.
    #[serde(default)]
    pub by_branch: Option<bool>,
}

/// `GET .../reports/balance-sheet` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct BalanceSheetQuery {
    /// The day the balance sheet is as of.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub as_of: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
}

/// `GET .../reports/general-ledger` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct GeneralLedgerQuery {
    /// The account.
    pub account_id: Uuid,
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    /// Only this supplier.
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
}

/// `GET .../reports/vat` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct VatQuery {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
}

/// `GET .../export/journal` and `.../export/general-ledger` (query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams))]
#[cfg_attr(feature = "utoipa", into_params(parameter_in = Query))]
pub struct ExportQuery {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", param(value_type = String, format = Date))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// Only this location.
    #[serde(default)]
    pub branch_id: Option<Uuid>,
    /// Only this account (general-ledger export).
    #[serde(default)]
    pub account_id: Option<Uuid>,
}

/// One account's totals in a report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AccountTotal {
    /// The account.
    pub account_id: Uuid,
    /// Its code.
    pub code: String,
    /// Its name in the caller's language.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub type_: AccountType,
    /// Its subtype.
    pub subtype: Subtype,
    /// The sum of the debits.
    pub debit: i64,
    /// The sum of the credits.
    pub credit: i64,
    /// The balance, signed by the account's normal side.
    pub balance: i64,
}

/// One row of the trial balance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TrialBalanceRow {
    /// The account.
    pub account_id: Uuid,
    /// Its code.
    pub code: String,
    /// Its name in the caller's language.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub type_: AccountType,
    /// Its subtype.
    pub subtype: Subtype,
    /// Debit balance carried in at `from`.
    pub opening_debit: i64,
    /// Credit balance carried in at `from`.
    pub opening_credit: i64,
    /// Debits in the period.
    pub period_debit: i64,
    /// Credits in the period.
    pub period_credit: i64,
    /// Debit balance at `to`.
    pub closing_debit: i64,
    /// Credit balance at `to`.
    pub closing_credit: i64,
}

/// The trial balance's column totals.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TrialBalanceTotals {
    /// Σ opening debit.
    pub opening_debit: i64,
    /// Σ opening credit.
    pub opening_credit: i64,
    /// Σ period debit.
    pub period_debit: i64,
    /// Σ period credit.
    pub period_credit: i64,
    /// Σ closing debit.
    pub closing_debit: i64,
    /// Σ closing credit.
    pub closing_credit: i64,
}

/// `GET .../reports/trial-balance`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TrialBalance {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// The location filter.
    pub branch_id: Option<Uuid>,
    /// One row per account with activity or a balance.
    pub rows: Vec<TrialBalanceRow>,
    /// The column totals.
    pub totals: TrialBalanceTotals,
    /// The day the books are posted through.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub posted_through: Option<Date>,
}

/// A row's amount at one location.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PlBranchAmount {
    /// The location.
    pub branch_id: Uuid,
    /// Its name.
    pub branch_name: String,
    /// The amount.
    pub amount: i64,
}

/// One account row of a profit-and-loss section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PlRow {
    /// The account.
    pub account_id: Uuid,
    /// Its code.
    pub code: String,
    /// Its name in the caller's language.
    pub name: String,
    /// The amount (expenses positive, contra-sales negative).
    pub amount: i64,
    /// The same row in the comparison period.
    pub compare_amount: Option<i64>,
    /// The split by location, when asked for.
    pub by_branch: Option<Vec<PlBranchAmount>>,
}

/// A profit-and-loss section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlSectionKey {
    /// Sales less discounts and refunds.
    Revenue,
    /// Cost of sales.
    CostOfSales,
    /// Operating expenses.
    OperatingExpenses,
    /// Other income.
    OtherIncome,
    /// Other expenses.
    OtherExpenses,
}

impl PlSectionKey {
    /// The wire text.
    pub fn as_str(self) -> &'static str {
        match self {
            PlSectionKey::Revenue => "revenue",
            PlSectionKey::CostOfSales => "cost_of_sales",
            PlSectionKey::OperatingExpenses => "operating_expenses",
            PlSectionKey::OtherIncome => "other_income",
            PlSectionKey::OtherExpenses => "other_expenses",
        }
    }
}

/// One section of the profit and loss.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PlSection {
    /// Which section.
    pub key: PlSectionKey,
    /// Its rows.
    pub rows: Vec<PlRow>,
    /// The section's total.
    pub total: i64,
    /// The comparison period's total.
    pub compare_total: Option<i64>,
}

/// A location in the profit-and-loss split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PlBranch {
    /// The location.
    pub branch_id: Uuid,
    /// Its name.
    pub branch_name: String,
}

/// `GET .../reports/profit-loss`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProfitLoss {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// First day of the comparison period.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub compare_from: Option<Date>,
    /// Last day of the comparison period.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub compare_to: Option<Date>,
    /// The location filter.
    pub branch_id: Option<Uuid>,
    /// The five sections in order.
    pub sections: Vec<PlSection>,
    /// Revenue total.
    pub net_sales: i64,
    /// Net sales less cost of sales.
    pub gross_profit: i64,
    /// Gross profit less operating expenses.
    pub operating_profit: i64,
    /// Operating profit plus other income less other expenses.
    pub net_profit: i64,
    /// Comparison net sales.
    pub compare_net_sales: Option<i64>,
    /// Comparison gross profit.
    pub compare_gross_profit: Option<i64>,
    /// Comparison operating profit.
    pub compare_operating_profit: Option<i64>,
    /// Comparison net profit.
    pub compare_net_profit: Option<i64>,
    /// The locations of the split, when asked for.
    pub branches: Option<Vec<PlBranch>>,
    /// The day the books are posted through.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub posted_through: Option<Date>,
}

/// One row of the balance sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BsRow {
    /// The account (absent on the two earnings lines).
    pub account_id: Option<Uuid>,
    /// Its code.
    pub code: Option<String>,
    /// Its name.
    pub name: String,
    /// The amount, signed by the account's normal side.
    pub amount: i64,
}

/// `GET .../reports/balance-sheet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BalanceSheet {
    /// The day it is as of.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub as_of: Date,
    /// The location filter.
    pub branch_id: Option<Uuid>,
    /// Asset rows.
    pub assets: Vec<BsRow>,
    /// Σ assets.
    pub total_assets: i64,
    /// Liability rows.
    pub liabilities: Vec<BsRow>,
    /// Σ liabilities.
    pub total_liabilities: i64,
    /// Equity rows, ending with the two earnings lines.
    pub equity: Vec<BsRow>,
    /// Profit of the current fiscal year to `as_of`.
    pub current_year_earnings: i64,
    /// Profit before the fiscal year (never closed to retained earnings).
    pub prior_years_earnings: i64,
    /// Σ equity including both earnings lines.
    pub total_equity: i64,
    /// Liabilities plus equity.
    pub total_liabilities_and_equity: i64,
    /// Assets = liabilities + equity (always true unless a bug).
    pub balanced: bool,
    /// The day the books are posted through.
    #[serde(default, with = "madar_time::ser::date_opt")]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>, format = Date))]
    pub posted_through: Option<Date>,
}

/// One line of an account's ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct GeneralLedgerLine {
    /// The entry.
    pub entry_id: Uuid,
    /// Its reference (`JE-12`).
    pub entry_ref: Option<String>,
    /// The date.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// The entry's kind.
    pub kind: EntryKind,
    /// The entry's source type.
    pub source_type: Option<SourceType>,
    /// The source's display reference.
    pub source_ref: Option<String>,
    /// The entry's memo.
    pub memo: Option<String>,
    /// The line note.
    pub label: Option<String>,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The supplier's name.
    pub supplier_name: Option<String>,
    /// The debit amount.
    pub debit: i64,
    /// The credit amount.
    pub credit: i64,
    /// The running balance, signed by the account's normal side.
    pub balance: i64,
}

/// `GET .../reports/general-ledger`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct GeneralLedger {
    /// The account.
    pub account: Account,
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// The balance before `from`.
    pub opening_balance: i64,
    /// The lines in date order.
    pub lines: Vec<GeneralLedgerLine>,
    /// Σ debit of the lines.
    pub total_debit: i64,
    /// Σ credit of the lines.
    pub total_credit: i64,
    /// The balance after the last line.
    pub closing_balance: i64,
}

/// One month of the VAT summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VatMonth {
    /// The month (`2026-12`).
    pub month: String,
    /// VAT charged on sales.
    pub output_vat: i64,
    /// VAT paid on purchases.
    pub input_vat: i64,
    /// Output less input.
    pub net_due: i64,
}

/// `GET .../reports/vat`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VatSummary {
    /// First day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub from: Date,
    /// Last day.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub to: Date,
    /// The location filter.
    pub branch_id: Option<Uuid>,
    /// One row per month.
    pub months: Vec<VatMonth>,
    /// Σ output VAT.
    pub output_vat: i64,
    /// Σ input VAT.
    pub input_vat: i64,
    /// Output less input.
    pub net_due: i64,
}

/// One line of the journal export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct JournalExportRow {
    /// The date.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// The entry's reference.
    pub entry_ref: Option<String>,
    /// The entry's kind.
    pub kind: EntryKind,
    /// The entry's source type.
    pub source_type: Option<SourceType>,
    /// The source's display reference.
    pub source_ref: Option<String>,
    /// The entry's memo.
    pub memo: Option<String>,
    /// The account's code.
    pub account_code: String,
    /// The account's name.
    pub account_name: String,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The supplier's name.
    pub supplier_name: Option<String>,
    /// The line note.
    pub label: Option<String>,
    /// The debit amount.
    pub debit: i64,
    /// The credit amount.
    pub credit: i64,
}

/// One line of the general-ledger export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LedgerExportRow {
    /// The account's code.
    pub account_code: String,
    /// The account's name.
    pub account_name: String,
    /// The date.
    #[serde(with = "madar_time::ser::date")]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub date: Date,
    /// The entry's reference.
    pub entry_ref: Option<String>,
    /// The source's display reference.
    pub source_ref: Option<String>,
    /// The line note.
    pub label: Option<String>,
    /// The location's name.
    pub branch_name: Option<String>,
    /// The supplier's name.
    pub supplier_name: Option<String>,
    /// The debit amount.
    pub debit: i64,
    /// The credit amount.
    pub credit: i64,
    /// The running balance, signed by the account's normal side.
    pub balance: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_forms() {
        for s in EntryStatus::ALL {
            assert_eq!(EntryStatus::parse(s.as_str()), Some(*s));
            assert_eq!(
                serde_json::to_string(s).unwrap(),
                format!("\"{}\"", s.as_str())
            );
        }
    }

    #[test]
    fn section_keys_match_the_wire() {
        for k in [
            PlSectionKey::Revenue,
            PlSectionKey::CostOfSales,
            PlSectionKey::OperatingExpenses,
            PlSectionKey::OtherIncome,
            PlSectionKey::OtherExpenses,
        ] {
            assert_eq!(
                serde_json::to_string(&k).unwrap(),
                format!("\"{}\"", k.as_str())
            );
        }
    }

    #[test]
    fn settings_update_double_options() {
        let absent: UpdateAccountingSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.lock_date, None);
        let cleared: UpdateAccountingSettings =
            serde_json::from_str(r#"{"lock_date":null}"#).unwrap();
        assert_eq!(cleared.lock_date, Some(None));
        let set: UpdateAccountingSettings =
            serde_json::from_str(r#"{"lock_date":"2026-11-30","start_date":"2026-01-01"}"#)
                .unwrap();
        assert!(matches!(set.lock_date, Some(Some(_))));
        assert!(set.start_date.is_some());
        // Round trip keeps null and absence apart.
        assert_eq!(serde_json::to_string(&absent).unwrap(), "{}");
        assert_eq!(
            serde_json::to_string(&cleared).unwrap(),
            r#"{"lock_date":null}"#
        );
    }

    #[test]
    fn account_update_double_option() {
        let cleared: UpdateAccount = serde_json::from_str(r#"{"parent_id":null}"#).unwrap();
        assert_eq!(cleared.parent_id, Some(None));
        let absent: UpdateAccount = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.parent_id, None);
    }

    #[test]
    fn account_type_field_is_named_type() {
        let v = serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "org_id": "00000000-0000-0000-0000-000000000002",
            "code": "1110", "name_en": "Cash in tills", "name_ar": "x", "name": "x",
            "type": "asset", "subtype": "cash", "parent_id": null, "template_key": "till_cash",
            "is_active": true, "used": false, "mapped_roles": ["till_cash"], "balance": 0
        });
        let a: Account = serde_json::from_value(v).unwrap();
        assert_eq!(a.type_, AccountType::Asset);
        assert_eq!(serde_json::to_value(&a).unwrap()["type"], "asset");
    }
}
