//! Financial-statement roll-up from account totals: the profit and loss and
//! the balance sheet (contract section F.1, "Report rules").
//!
//! The server sums the lines of posted and reversed entries per account for
//! the period (P&L accounts from the fiscal year start, balance-sheet accounts
//! from the beginning) and hands the totals here. The roll-ups return the
//! API's own row types, so the server maps them 1:1 onto `ProfitLoss` and
//! `BalanceSheet` (adding the dates, comparison, split and `posted_through`).
//!
//! Arithmetic saturates at the `i64` limits: a ledger that large is broken
//! well before it matters, and a report must still render.

use uuid::Uuid;

use crate::api::{BsRow, PlRow, PlSection, PlSectionKey};
use crate::types::{AccountType, Side, Subtype};

/// One account's debit and credit totals for the report's period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountTotal {
    /// The account.
    pub account_id: Uuid,
    /// Its code.
    pub code: String,
    /// Its name in the caller's language.
    pub name: String,
    /// Its subtype (the type follows it).
    pub subtype: Subtype,
    /// Σ debit.
    pub debit: i64,
    /// Σ credit.
    pub credit: i64,
}

/// The balance signed by the TYPE's normal side: debit − credit for assets and
/// expenses, credit − debit for liabilities, equity and income. A
/// `contra_sales` account (income) with a debit balance is therefore negative.
pub fn signed_balance(subtype: Subtype, debit: i64, credit: i64) -> i64 {
    match subtype.account_type().normal_side() {
        Side::Debit => debit.saturating_sub(credit),
        Side::Credit => credit.saturating_sub(debit),
    }
}

/// The profit and loss roll-up (comparison, split and dates are the server's).
#[derive(Debug, Clone, PartialEq)]
pub struct PlRollup {
    /// The five sections in the order revenue, cost of sales, operating
    /// expenses, other income, other expenses (always all five).
    pub sections: Vec<PlSection>,
    /// The revenue total (sales + contra-sales shown negative).
    pub net_sales: i64,
    /// `net_sales` − cost of sales.
    pub gross_profit: i64,
    /// `gross_profit` − operating expenses.
    pub operating_profit: i64,
    /// `operating_profit` + other income − other expenses.
    pub net_profit: i64,
}

fn sorted(rows: &[AccountTotal]) -> Vec<&AccountTotal> {
    let mut v: Vec<&AccountTotal> = rows
        .iter()
        .filter(|r| r.debit != 0 || r.credit != 0)
        .collect();
    v.sort_by(|a, b| a.code.cmp(&b.code).then(a.account_id.cmp(&b.account_id)));
    v
}

fn pl_section(key: PlSectionKey, rows: &[&AccountTotal], pick: &[Subtype]) -> PlSection {
    let mut out = Vec::new();
    let mut total = 0i64;
    for r in rows.iter().filter(|r| pick.contains(&r.subtype)) {
        let amount = signed_balance(r.subtype, r.debit, r.credit);
        total = total.saturating_add(amount);
        out.push(PlRow {
            account_id: r.account_id,
            code: r.code.clone(),
            name: r.name.clone(),
            amount,
            compare_amount: None,
            by_branch: None,
        });
    }
    PlSection {
        key,
        rows: out,
        total,
        compare_total: None,
    }
}

/// Roll account totals up into the profit and loss. Accounts that are not
/// income or expense are ignored; rows with no activity are left out; rows are
/// ordered by code. Expense rows are positive (their debit balance), contra
/// sales negative.
pub fn profit_loss(rows: &[AccountTotal]) -> PlRollup {
    let rows = sorted(rows);
    let revenue = pl_section(
        PlSectionKey::Revenue,
        &rows,
        &[Subtype::Sales, Subtype::ContraSales],
    );
    let cost = pl_section(PlSectionKey::CostOfSales, &rows, &[Subtype::CostOfSales]);
    let operating = pl_section(
        PlSectionKey::OperatingExpenses,
        &rows,
        &[Subtype::OperatingExpense],
    );
    let other_income = pl_section(PlSectionKey::OtherIncome, &rows, &[Subtype::OtherIncome]);
    let other_expenses = pl_section(PlSectionKey::OtherExpenses, &rows, &[Subtype::OtherExpense]);
    let net_sales = revenue.total;
    let gross_profit = net_sales.saturating_sub(cost.total);
    let operating_profit = gross_profit.saturating_sub(operating.total);
    let net_profit = operating_profit
        .saturating_add(other_income.total)
        .saturating_sub(other_expenses.total);
    PlRollup {
        sections: vec![revenue, cost, operating, other_income, other_expenses],
        net_sales,
        gross_profit,
        operating_profit,
        net_profit,
    }
}

/// Profit of the rows: Σ credit − Σ debit over income and expense accounts
/// (what [`profit_loss`] calls `net_profit`, computed straight from the
/// totals).
pub fn earnings(rows: &[AccountTotal]) -> i64 {
    rows.iter()
        .filter(|r| {
            matches!(
                r.subtype.account_type(),
                AccountType::Income | AccountType::Expense
            )
        })
        .fold(0i64, |acc, r| {
            acc.saturating_add(r.credit.saturating_sub(r.debit))
        })
}

/// The balance sheet roll-up (date and `posted_through` are the server's).
#[derive(Debug, Clone, PartialEq)]
pub struct BsRollup {
    /// Asset rows by code.
    pub assets: Vec<BsRow>,
    /// Σ assets.
    pub total_assets: i64,
    /// Liability rows by code.
    pub liabilities: Vec<BsRow>,
    /// Σ liabilities.
    pub total_liabilities: i64,
    /// Equity rows by code, then the two earnings lines (no account).
    pub equity: Vec<BsRow>,
    /// Current fiscal year's earnings (as passed in).
    pub current_year_earnings: i64,
    /// Earnings before the fiscal year (as passed in).
    pub prior_years_earnings: i64,
    /// Σ equity rows + both earnings lines.
    pub total_equity: i64,
    /// `total_liabilities` + `total_equity`.
    pub total_liabilities_and_equity: i64,
    /// `total_assets` = `total_liabilities_and_equity`.
    pub balanced: bool,
}

/// The name of the current-year earnings line (the dashboards translate it:
/// the line has no account id).
pub const CURRENT_YEAR_EARNINGS_NAME: &str = "Current year earnings";
/// The name of the prior-years earnings line.
pub const PRIOR_YEARS_EARNINGS_NAME: &str = "Prior years earnings";

fn bs_rows(rows: &[&AccountTotal], ty: AccountType) -> (Vec<BsRow>, i64) {
    let mut out = Vec::new();
    let mut total = 0i64;
    for r in rows.iter().filter(|r| r.subtype.account_type() == ty) {
        let amount = signed_balance(r.subtype, r.debit, r.credit);
        total = total.saturating_add(amount);
        out.push(BsRow {
            account_id: Some(r.account_id),
            code: Some(r.code.clone()),
            name: r.name.clone(),
            amount,
        });
    }
    (out, total)
}

/// Roll balance-sheet accounts up. `current_year_earnings` and
/// `prior_years_earnings` come from [`earnings`] over the P&L accounts of the
/// two periods. Income and expense rows are ignored here.
pub fn balance_sheet(
    rows: &[AccountTotal],
    current_year_earnings: i64,
    prior_years_earnings: i64,
) -> BsRollup {
    let rows = sorted(rows);
    let (assets, total_assets) = bs_rows(&rows, AccountType::Asset);
    let (liabilities, total_liabilities) = bs_rows(&rows, AccountType::Liability);
    let (mut equity, equity_rows) = bs_rows(&rows, AccountType::Equity);
    equity.push(BsRow {
        account_id: None,
        code: None,
        name: CURRENT_YEAR_EARNINGS_NAME.to_owned(),
        amount: current_year_earnings,
    });
    equity.push(BsRow {
        account_id: None,
        code: None,
        name: PRIOR_YEARS_EARNINGS_NAME.to_owned(),
        amount: prior_years_earnings,
    });
    let total_equity = equity_rows
        .saturating_add(current_year_earnings)
        .saturating_add(prior_years_earnings);
    let total_liabilities_and_equity = total_liabilities.saturating_add(total_equity);
    BsRollup {
        assets,
        total_assets,
        liabilities,
        total_liabilities,
        equity,
        current_year_earnings,
        prior_years_earnings,
        total_equity,
        total_liabilities_and_equity,
        balanced: total_assets == total_liabilities_and_equity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_by_type() {
        assert_eq!(signed_balance(Subtype::Cash, 10, 3), 7);
        assert_eq!(signed_balance(Subtype::Payable, 3, 10), 7);
        assert_eq!(signed_balance(Subtype::ContraSales, 5, 0), -5);
        assert_eq!(signed_balance(Subtype::CostOfSales, 5, 1), 4);
        assert_eq!(signed_balance(Subtype::Sales, 0, i64::MAX), i64::MAX);
        assert_eq!(signed_balance(Subtype::Cash, i64::MIN, 1), i64::MIN);
    }

    #[test]
    fn empty_rollups() {
        let p = profit_loss(&[]);
        assert_eq!(p.sections.len(), 5);
        assert_eq!(p.net_profit, 0);
        let b = balance_sheet(&[], 0, 0);
        assert!(b.balanced);
        assert_eq!(b.equity.len(), 2);
    }
}
