//! `pos_day`: one branch-day of sales, tips and refunds (table B #1).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{add, balance_with, minor, neg, push_signed, sub, R};
use crate::{PostError, Role, RoleLine, Side};

/// The day's orders of one tax setup, summed (piastres).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SalesGroup {
    pub tax_inclusive: bool,
    pub tax_rate: Decimal,
    pub service_taxable: bool,
    pub orders: i64,
    pub subtotal: i64,
    pub discount: i64,
    pub service_charge: i64,
    pub delivery_fee: i64,
    pub tax: i64,
    pub total: i64,
}

/// A tender (or tip) leg summed per method.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub method: String,
    pub is_cash: bool,
    pub amount: i64,
}

/// A refund issued that day, per method.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefundGroup {
    pub method: String,
    pub is_cash: bool,
    pub amount: i64,
    pub tax: i64,
    pub service_charge: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub branch_id: Uuid,
    pub sales: Vec<SalesGroup>,
    pub legs: Vec<Leg>,
    pub tips: Vec<Leg>,
    pub refunds: Vec<RefundGroup>,
}

/// Sales side: Dr Tender per leg; Cr VatOutput Σ tax; Cr DeliveryFees Σ
/// delivery; Cr ServiceCharge Σ service ex VAT; Dr Discounts Σ discount ex
/// VAT; Cr Sales = the remainder per group (total − tax − delivery − service
/// ex + discount ex).
///
/// Inclusive group: `discount_ex = round(discount / (1 + rate))` and
/// `service_ex = round(service / (1 + rate))` when the service is taxable,
/// else the service as is. Exclusive group: both as is.
///
/// A group whose remainder would be negative puts 0 on Sales and the deficit
/// on Discounts as a debit (the only way to keep the entry balanced: the
/// Discounts line GROWS by the deficit). Σ legs ≠ Σ totals: the difference
/// goes to Rounding, labelled "legs ≠ total", never refused.
///
/// Tips: Dr Tender (tip method) / Cr TipsPayable per tip leg. Refunds: Dr
/// Refunds (amount − tax), Dr VatOutput tax, Cr Tender amount, per group.
/// Every line carries the branch. `RefundGroup.service_charge` is not used
/// (the refunded service sits inside `amount − tax`).
pub fn lines(i: &Inputs) -> R<Vec<RoleLine>> {
    let b = Some(i.branch_id);
    let mut main: Vec<RoleLine> = Vec::new();

    for leg in &i.legs {
        push_signed(
            &mut main,
            Role::Tender,
            &leg.method,
            Side::Debit,
            leg.amount,
            b,
            None,
            Some("Sales"),
        )?;
    }

    let (mut tax, mut delivery, mut service, mut discount, mut sales) =
        (0i64, 0i64, 0i64, 0i64, 0i64);
    for g in &i.sales {
        let (service_ex, mut discount_ex) = if g.tax_inclusive {
            let div = Decimal::ONE
                .checked_add(g.tax_rate)
                .ok_or(PostError::Overflow)?;
            let ex = |v: i64| -> R<i64> {
                minor(
                    Decimal::from(v)
                        .checked_div(div)
                        .ok_or(PostError::Overflow)?,
                )
            };
            let s = if g.service_taxable {
                ex(g.service_charge)?
            } else {
                g.service_charge
            };
            (s, ex(g.discount)?)
        } else {
            (g.service_charge, g.discount)
        };
        let mut s = sub(g.total, g.tax)?;
        s = sub(s, g.delivery_fee)?;
        s = sub(s, service_ex)?;
        s = add(s, discount_ex)?;
        if s < 0 {
            // Cap the remainder at 0; the deficit becomes more Discounts.
            discount_ex = add(discount_ex, neg(s)?)?;
            s = 0;
        }
        tax = add(tax, g.tax)?;
        delivery = add(delivery, g.delivery_fee)?;
        service = add(service, service_ex)?;
        discount = add(discount, discount_ex)?;
        sales = add(sales, s)?;
    }
    push_signed(
        &mut main,
        Role::VatOutput,
        "",
        Side::Credit,
        tax,
        b,
        None,
        Some("VAT"),
    )?;
    push_signed(
        &mut main,
        Role::DeliveryFees,
        "",
        Side::Credit,
        delivery,
        b,
        None,
        Some("Delivery fees"),
    )?;
    push_signed(
        &mut main,
        Role::ServiceCharge,
        "",
        Side::Credit,
        service,
        b,
        None,
        Some("Service charge"),
    )?;
    push_signed(
        &mut main,
        Role::Discounts,
        "",
        Side::Debit,
        discount,
        b,
        None,
        Some("Discounts"),
    )?;
    push_signed(
        &mut main,
        Role::Sales,
        "",
        Side::Credit,
        sales,
        b,
        None,
        Some("Sales"),
    )?;
    // legs ≠ totals: whatever is left to balance goes to Rounding.
    balance_with(&mut main, Role::Rounding, b, Some("legs ≠ total"))?;

    let mut out = main;
    for t in &i.tips {
        push_signed(
            &mut out,
            Role::Tender,
            &t.method,
            Side::Debit,
            t.amount,
            b,
            None,
            Some("Tips"),
        )?;
        push_signed(
            &mut out,
            Role::TipsPayable,
            "",
            Side::Credit,
            t.amount,
            b,
            None,
            Some("Tips"),
        )?;
    }
    for r in &i.refunds {
        let net = sub(r.amount, r.tax)?;
        push_signed(
            &mut out,
            Role::Refunds,
            "",
            Side::Debit,
            net,
            b,
            None,
            Some("Refunds"),
        )?;
        push_signed(
            &mut out,
            Role::VatOutput,
            "",
            Side::Debit,
            r.tax,
            b,
            None,
            Some("Refunds"),
        )?;
        push_signed(
            &mut out,
            Role::Tender,
            &r.method,
            Side::Credit,
            r.amount,
            b,
            None,
            Some("Refunds"),
        )?;
    }
    Ok(out)
}
