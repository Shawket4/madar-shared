//! The chart-of-accounts template `eg_fnb_v1` (an Egyptian food and beverage
//! business) and its default mapping (contract section D). Seeding is
//! idempotent on the template key.

use crate::types::{Role, Subtype};

/// The template's id, stored in `acc_settings.template`.
pub const TEMPLATE_ID: &str = "eg_fnb_v1";

/// One account of the template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateAccount {
    /// The account code.
    pub code: &'static str,
    /// The stable key the default mapping points at.
    pub key: &'static str,
    /// English name.
    pub name_en: &'static str,
    /// Arabic name.
    pub name_ar: &'static str,
    /// The subtype (the type follows it).
    pub subtype: Subtype,
}

const fn acct(
    code: &'static str,
    key: &'static str,
    name_en: &'static str,
    name_ar: &'static str,
    subtype: Subtype,
) -> TemplateAccount {
    TemplateAccount {
        code,
        key,
        name_en,
        name_ar,
        subtype,
    }
}

/// The 41 accounts of `eg_fnb_v1`.
pub const TEMPLATE_EG_FNB_V1: &[TemplateAccount] = &[
    acct(
        "1110",
        "till_cash",
        "Cash in tills",
        "النقدية بالأدراج",
        Subtype::Cash,
    ),
    acct(
        "1120",
        "safe_cash",
        "Cash in safe",
        "النقدية بالخزنة",
        Subtype::Cash,
    ),
    acct("1130", "bank", "Bank", "البنك", Subtype::Bank),
    acct(
        "1140",
        "card_clearing",
        "Card payments clearing",
        "حساب وسيط مدفوعات البطاقات",
        Subtype::Clearing,
    ),
    acct(
        "1150",
        "wallet_clearing",
        "Wallets and InstaPay clearing",
        "حساب وسيط المحافظ وإنستاباي",
        Subtype::Clearing,
    ),
    acct(
        "1160",
        "platform_receivable",
        "Delivery platforms receivable",
        "مستحقات منصات التوصيل",
        Subtype::Receivable,
    ),
    acct(
        "1210",
        "employee_advances",
        "Employee advances",
        "سلف العاملين",
        Subtype::Receivable,
    ),
    acct(
        "1310",
        "inventory",
        "Inventory",
        "المخزون",
        Subtype::Inventory,
    ),
    acct(
        "1320",
        "goods_in_transit",
        "Goods in transit",
        "بضاعة بالطريق",
        Subtype::Inventory,
    ),
    acct(
        "1410",
        "vat_input",
        "VAT input",
        "ضريبة القيمة المضافة على المشتريات",
        Subtype::VatInput,
    ),
    acct(
        "2110",
        "ap",
        "Accounts payable (suppliers)",
        "الموردون (ذمم دائنة)",
        Subtype::Payable,
    ),
    acct(
        "2120",
        "grni",
        "Goods received not invoiced",
        "بضاعة مستلمة لم ترد فواتيرها",
        Subtype::Grni,
    ),
    acct(
        "2210",
        "vat_output",
        "VAT output",
        "ضريبة القيمة المضافة على المبيعات",
        Subtype::VatOutput,
    ),
    acct(
        "2310",
        "tips_payable",
        "Tips payable to staff",
        "إكراميات مستحقة للعاملين",
        Subtype::CurrentLiability,
    ),
    acct(
        "3110",
        "capital",
        "Owner's capital",
        "رأس المال",
        Subtype::Equity,
    ),
    acct(
        "3120",
        "drawings",
        "Owner's drawings",
        "المسحوبات الشخصية",
        Subtype::Equity,
    ),
    acct(
        "3210",
        "retained_earnings",
        "Retained earnings",
        "الأرباح المحتجزة",
        Subtype::RetainedEarnings,
    ),
    acct(
        "3310",
        "opening_balance",
        "Opening balance equity",
        "حساب الأرصدة الافتتاحية",
        Subtype::OpeningBalance,
    ),
    acct("4110", "sales", "Sales", "المبيعات", Subtype::Sales),
    acct(
        "4120",
        "discounts",
        "Discounts given",
        "الخصومات الممنوحة",
        Subtype::ContraSales,
    ),
    acct(
        "4130",
        "refunds",
        "Sales refunds",
        "مردودات المبيعات",
        Subtype::ContraSales,
    ),
    acct(
        "4210",
        "service_charge",
        "Service charge income",
        "إيراد خدمة",
        Subtype::Sales,
    ),
    acct(
        "4220",
        "delivery_fees",
        "Delivery fee income",
        "إيراد رسوم التوصيل",
        Subtype::Sales,
    ),
    acct(
        "4910",
        "other_income",
        "Other income",
        "إيرادات أخرى",
        Subtype::OtherIncome,
    ),
    acct(
        "5110",
        "cogs",
        "Cost of goods sold",
        "تكلفة البضاعة المباعة",
        Subtype::CostOfSales,
    ),
    acct("5210", "waste", "Waste", "الهالك", Subtype::CostOfSales),
    acct(
        "5220",
        "staff_meals",
        "Staff meals",
        "وجبات العاملين",
        Subtype::CostOfSales,
    ),
    acct(
        "5310",
        "stock_count_diff",
        "Stock count differences",
        "فروقات الجرد",
        Subtype::CostOfSales,
    ),
    acct(
        "5320",
        "stock_valuation_diff",
        "Stock valuation differences",
        "فروقات تقييم المخزون",
        Subtype::CostOfSales,
    ),
    acct(
        "5330",
        "transfer_differences",
        "Transfer differences",
        "فروقات التحويلات",
        Subtype::CostOfSales,
    ),
    acct(
        "5410",
        "ppv",
        "Purchase price differences",
        "فروقات أسعار الشراء",
        Subtype::CostOfSales,
    ),
    acct(
        "5510",
        "production_variance",
        "Production variance",
        "انحرافات الإنتاج",
        Subtype::CostOfSales,
    ),
    acct(
        "5520",
        "production_overhead",
        "Production overhead absorbed",
        "تكاليف إنتاج غير مباشرة محمّلة",
        Subtype::CostOfSales,
    ),
    acct(
        "6110",
        "salaries",
        "Salaries and wages",
        "الرواتب والأجور",
        Subtype::OperatingExpense,
    ),
    acct("6210", "rent", "Rent", "الإيجار", Subtype::OperatingExpense),
    acct(
        "6310",
        "utilities",
        "Utilities",
        "المرافق",
        Subtype::OperatingExpense,
    ),
    acct(
        "6410",
        "marketing",
        "Marketing",
        "التسويق",
        Subtype::OperatingExpense,
    ),
    acct(
        "6510",
        "maintenance",
        "Maintenance",
        "الصيانة",
        Subtype::OperatingExpense,
    ),
    acct(
        "6910",
        "general_expenses",
        "General expenses",
        "مصروفات عامة",
        Subtype::OperatingExpense,
    ),
    acct(
        "7110",
        "cash_over_short",
        "Cash over and short",
        "عجز وزيادة النقدية",
        Subtype::OtherExpense,
    ),
    acct(
        "7120",
        "rounding",
        "Rounding differences",
        "فروق التقريب",
        Subtype::OtherExpense,
    ),
];

/// One default mapping row: `(role, ref)` → the template account with `key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultMapping {
    /// The role.
    pub role: Role,
    /// What narrows the role (empty = the org default).
    pub ref_: &'static str,
    /// The template key of the account.
    pub key: &'static str,
}

const fn dm(role: Role, ref_: &'static str, key: &'static str) -> DefaultMapping {
    DefaultMapping { role, ref_, key }
}

/// Every default of section D: the `(role, "")` rows plus the `pay_method`
/// and `payout` refs. Tender rows are not here: they are seeded per payment
/// method the org has ([`seed_tender_key`]).
pub const DEFAULT_MAPPING: &[DefaultMapping] = &[
    dm(Role::TillCash, "", "till_cash"),
    dm(Role::SafeCash, "", "safe_cash"),
    dm(Role::Inventory, "", "inventory"),
    dm(Role::GoodsInTransit, "", "goods_in_transit"),
    dm(Role::VatOutput, "", "vat_output"),
    dm(Role::VatInput, "", "vat_input"),
    dm(Role::Sales, "", "sales"),
    dm(Role::ServiceCharge, "", "service_charge"),
    dm(Role::DeliveryFees, "", "delivery_fees"),
    dm(Role::Discounts, "", "discounts"),
    dm(Role::Refunds, "", "refunds"),
    dm(Role::TipsPayable, "", "tips_payable"),
    dm(Role::Cogs, "", "cogs"),
    dm(Role::Waste, "", "waste"),
    dm(Role::StaffMeals, "", "staff_meals"),
    dm(Role::StockCountDiff, "", "stock_count_diff"),
    dm(Role::StockValuationDiff, "", "stock_valuation_diff"),
    dm(Role::TransferDifferences, "", "transfer_differences"),
    dm(Role::Ppv, "", "ppv"),
    dm(Role::ProductionVariance, "", "production_variance"),
    dm(Role::ProductionOverhead, "", "production_overhead"),
    dm(Role::Grni, "", "grni"),
    dm(Role::Ap, "", "ap"),
    dm(Role::PayMethod, "safe_cash", "safe_cash"),
    dm(Role::PayMethod, "bank_transfer", "bank"),
    dm(Role::PayMethod, "cheque", "bank"),
    dm(Role::PayMethod, "instapay", "wallet_clearing"),
    dm(Role::PayMethod, "wallet", "wallet_clearing"),
    dm(Role::Payout, "expense", "general_expenses"),
    dm(Role::Payout, "stock_purchase", "grni"),
    dm(Role::Payout, "owner_withdrawal", "drawings"),
    dm(Role::Payout, "staff_payment", "salaries"),
    dm(Role::Payout, "bank_deposit", "bank"),
    dm(Role::Payout, "unspecified", "general_expenses"),
    dm(Role::PayIn, "", "safe_cash"),
    dm(Role::EmployeeAdvances, "", "employee_advances"),
    dm(Role::Expense, "", "general_expenses"),
    dm(Role::CashOverShort, "", "cash_over_short"),
    dm(Role::OpeningBalance, "", "opening_balance"),
    dm(Role::RetainedEarnings, "", "retained_earnings"),
    dm(Role::Rounding, "", "rounding"),
];

/// The template key a payment method is seeded to, when the org has no tender
/// row for it yet: `cash` and `talabat_cash` → `till_cash`, `card` →
/// `card_clearing`, `digital_wallet` → `wallet_clearing`, `talabat_online` →
/// `platform_receivable`, any other cash method → `till_cash`, anything else
/// `None` (its sales are not posted until the owner maps it).
pub fn seed_tender_key(method_name: &str, is_cash: bool) -> Option<&'static str> {
    match method_name {
        "cash" | "talabat_cash" => Some("till_cash"),
        "card" => Some("card_clearing"),
        "digital_wallet" => Some("wallet_clearing"),
        "talabat_online" => Some("platform_receivable"),
        _ if is_cash => Some("till_cash"),
        _ => None,
    }
}

/// The template account with this key.
pub fn account_by_key(key: &str) -> Option<&'static TemplateAccount> {
    TEMPLATE_EG_FNB_V1.iter().find(|a| a.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn codes_and_keys_are_unique() {
        let codes: BTreeSet<_> = TEMPLATE_EG_FNB_V1.iter().map(|a| a.code).collect();
        let keys: BTreeSet<_> = TEMPLATE_EG_FNB_V1.iter().map(|a| a.key).collect();
        assert_eq!(codes.len(), TEMPLATE_EG_FNB_V1.len());
        assert_eq!(keys.len(), TEMPLATE_EG_FNB_V1.len());
        assert_eq!(TEMPLATE_EG_FNB_V1.len(), 41);
        for a in TEMPLATE_EG_FNB_V1 {
            assert!(a.code.len() <= 16 && a.code.chars().all(|c| c.is_ascii_alphanumeric()));
            assert!(!a.name_en.is_empty() && !a.name_ar.is_empty());
        }
    }

    #[test]
    fn every_default_points_at_an_allowed_account() {
        for d in DEFAULT_MAPPING {
            let a = account_by_key(d.key).unwrap_or_else(|| panic!("no account {}", d.key));
            assert!(
                d.role.allowed().contains(&a.subtype),
                "{:?}/{} -> {} ({:?})",
                d.role,
                d.ref_,
                d.key,
                a.subtype
            );
        }
    }

    #[test]
    fn defaults_are_unique_and_cover_the_roles() {
        let rows: BTreeSet<_> = DEFAULT_MAPPING.iter().map(|d| (d.role, d.ref_)).collect();
        assert_eq!(rows.len(), DEFAULT_MAPPING.len());
        // Every role but Tender has a default row of some ref.
        for r in Role::ALL {
            if *r != Role::Tender {
                assert!(DEFAULT_MAPPING.iter().any(|d| d.role == *r), "{r:?}");
            }
        }
        // Every role that rules emit with an empty ref has the "" default
        // (payout and pay_method are always narrowed).
        for r in Role::ALL {
            if !matches!(r, Role::Tender | Role::PayMethod | Role::Payout) {
                assert!(
                    DEFAULT_MAPPING
                        .iter()
                        .any(|d| d.role == *r && d.ref_.is_empty()),
                    "{r:?}"
                );
            }
        }
    }

    #[test]
    fn tender_seeds() {
        assert_eq!(seed_tender_key("cash", true), Some("till_cash"));
        assert_eq!(seed_tender_key("talabat_cash", true), Some("till_cash"));
        assert_eq!(seed_tender_key("card", false), Some("card_clearing"));
        assert_eq!(
            seed_tender_key("digital_wallet", false),
            Some("wallet_clearing")
        );
        assert_eq!(
            seed_tender_key("talabat_online", false),
            Some("platform_receivable")
        );
        assert_eq!(seed_tender_key("coupon", true), Some("till_cash"));
        assert_eq!(seed_tender_key("coupon", false), None);
        for k in [
            "till_cash",
            "card_clearing",
            "wallet_clearing",
            "platform_receivable",
        ] {
            let a = account_by_key(k).unwrap();
            assert!(Role::Tender.allowed().contains(&a.subtype));
        }
    }
}
