//! A numeric leaf and a neighbouring currency do not establish an amount.
//! Declare legacy scalar semantics by schema and canonical path. Structured
//! Money, Quantity and MonetaryAmount carry their own unit declarations.
use super::{Catalog, Document, Measure, currency, non_monetary_unit};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

enum Binding<'a> {
    Money(String),
    Fixed(&'a str),
    // Legacy invoice quantities and custom plan limits have no unit field.
    Quantity,
}

fn path(pointer: &str) -> String {
    pointer
        .split('/')
        .skip(1)
        .filter(|s| !s.bytes().all(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(".")
}

fn binding<'a>(slug: &str, pointer: &str, parent: &'a Value) -> Result<Binding<'a>> {
    use Binding::{Fixed, Money, Quantity};
    let (prefix, _) = pointer
        .rsplit_once('/')
        .context("Expected a numeric field.")?;
    let field = path(pointer);
    let at = field.as_str();
    let local = |key| Money(format!("{prefix}/{key}"));
    let bill = || Money("/currency".into());
    Ok(match (slug, at) {
        ("journal", "lines.original_amount") => local("original_currency"),
        ("cash-position", "balances.ledger_balance") => local("ledger_currency"),
        ("cash-position", "balances.reporting_balance") => local("reporting_currency"),
        ("roadmap-initiative", "budget_amount" | "actual_spend") => {
            Money("/budget_currency".into())
        }
        ("invoice-issued" | "invoice-received", "lines.quantity") => Quantity,
        ("invoice-issued" | "invoice-received", "lines.vat_rate") => Fixed("1"),
        (
            "invoice-issued" | "invoice-received",
            "total_net" | "total_gross" | "total_vat" | "lines.unit_price" | "lines.total_net"
            | "lines.vat_amount" | "payments.amount",
        )
        | ("journal", "lines.debit" | "lines.credit")
        | ("opportunity" | "bank-transaction", "amount")
        | (
            "pricing-plan",
            "base_price_per_period" | "brackets.unit_price" | "usage_limits.overage_price_per_unit",
        ) => bill(),
        (
            "financial-model",
            "income_statement.revenue"
            | "income_statement.cost_of_revenue"
            | "income_statement.gross_profit"
            | "income_statement.operating_income"
            | "income_statement.net_income"
            | "income_statement.operating_expenses.research_and_development"
            | "income_statement.operating_expenses.sales_and_marketing"
            | "income_statement.operating_expenses.general_and_administrative"
            | "balance_sheet.assets.accounts_receivable"
            | "balance_sheet.assets.cash_and_equivalents"
            | "balance_sheet.assets.total_assets"
            | "balance_sheet.equity.total_equity"
            | "balance_sheet.liabilities.accounts_payable"
            | "balance_sheet.liabilities.total_liabilities"
            | "cash_flow.operating"
            | "cash_flow.investing"
            | "cash_flow.financing"
            | "cash_flow.net_change",
        ) => bill(),
        ("pricing-plan", "usage_limits.hard_limit" | "usage_limits.soft_limit") => Quantity,
        ("opportunity", "probability") | ("cohort", "retention.retention_rate") => Fixed("1"),
        ("cohort", "size" | "retention.retained")
        | ("channel", "statistics.subscriber_count" | "statistics.video_count")
        | ("video", "statistics.like_count" | "statistics.comment_count") => Fixed("count"),
        ("channel", "statistics.view_count_lifetime") | ("video", "statistics.view_count") => {
            Fixed("view")
        }
        ("video", "duration_seconds") => Fixed("second"),
        ("cash-position", "runway_months_at_position") => Fixed("month"),
        // Straight-line schedules count the number of monthly instalments.
        ("fixed-asset", "useful_life_months") => Fixed("1"),
        (
            "okr",
            "objectives.key_results.start_value"
            | "objectives.key_results.current_value"
            | "objectives.key_results.target_value",
        ) => Fixed(
            parent["unit"]
                .as_str()
                .context("Missing key result unit.")?,
        ),
        ("emissions-inventory", "lines.activity_quantity") => Fixed(
            parent["activity_unit"]
                .as_str()
                .context("Missing activity unit.")?,
        ),
        ("emissions-inventory", "lines.tco2e") => Fixed("tCO2e"),
        _ => bail!(
            "Unsupported scalar source. Select a registered money or quantity object, or a supported numeric field."
        ),
    })
}

pub(super) fn scalar(
    catalog: &Catalog<'_>,
    doc: Document<'_>,
    pointer: &str,
    value: &Value,
    unit: Option<&str>,
    code: Option<&str>,
) -> Result<Measure> {
    let (prefix, _) = pointer
        .rsplit_once('/')
        .context("Expected a numeric field.")?;
    let parent = doc.data.pointer(prefix).context("Unknown parent field.")?;
    let token = match binding(doc.slug, pointer, parent)? {
        Binding::Money(expected) => {
            ensure!(
                code == Some(&expected) && unit.is_none(),
                "Bind this amount to its declared currency at {expected}."
            );
            currency(catalog.select(doc, &expected)?)?
        }
        quantity => {
            let unit = unit.context("Specify a non-monetary unit for this field.")?;
            ensure!(
                code.is_none() && non_monetary_unit(unit) && unit != "currency",
                "A non-monetary field cannot use a currency."
            );
            if let Binding::Fixed(expected) = quantity {
                ensure!(expected == unit, "The unit disagrees with this field.");
            }
            unit
        }
    };
    Measure::decimal(value, token)
}

pub(super) fn object(
    catalog: &Catalog<'_>,
    doc: Document<'_>,
    pointer: &str,
    value: &Value,
) -> Result<()> {
    let keys: &[&str] = if value.get("minor").is_some() {
        &["minor", "scale", "currency"]
    } else if value.get("units").is_some() {
        &["units", "scale", "unit"]
    } else {
        &["amount", "currency"]
    };
    let object = value.as_object().context("Expected a structured amount.")?;
    ensure!(
        object.keys().all(|k| keys.contains(&k.as_str())
            || (doc.slug == "contract" && pointer == "/value" && k == "frequency"))
            && keys.iter().all(|k| object.contains_key(*k)),
        "Select a complete monetary amount or quantity, without additional fields."
    );
    for key in keys {
        catalog.select(doc, &format!("{pointer}/{key}"))?;
    }
    Ok(())
}

// A one-off base price can be used without a rate denominator. When
// interpreted as a rate, respect the actual item unit offered at that
// price. Usage brackets may instead count activity, such as a settled hire.
fn base_price(catalog: &Catalog<'_>, plan: Document<'_>, per: &str) -> Result<()> {
    for offer in catalog.docs.values().filter(|d| d.slug == "offer") {
        let Some(key) = offer.data["plan"].as_str() else {
            continue;
        };
        if catalog.record(key, "pricing-plan")?.path != plan.path {
            continue;
        }
        let v = offer.data;
        if v["valid_from"]
            .as_str()
            .is_some_and(|s| s > catalog.plan.end.as_str())
            || v["valid_to"]
                .as_str()
                .is_some_and(|s| s < catalog.plan.start.as_str())
        {
            continue;
        }
        catalog.owner(*offer, false)?;
        let item = catalog.record(
            v["item"].as_str().context("Missing offered item.")?,
            "item-revision",
        )?;
        catalog.owner(item, false)?;
        ensure!(
            item.data["unit"] == per,
            "The plan denominator does not agree with an active offer. Select a specific offer or calculate a conversion."
        );
    }
    Ok(())
}

pub(super) fn rate(
    catalog: &Catalog<'_>,
    doc: Document<'_>,
    pointer: &str,
    per: Option<&str>,
) -> Result<()> {
    let field = path(pointer);
    match (doc.slug, field.as_str()) {
        ("offer", "unit_price") => {
            let item = catalog.record(
                doc.data["item"].as_str().context("Missing offered item.")?,
                "item-revision",
            )?;
            catalog.owner(item, false)?;
            ensure!(
                per.is_some()
                    && item.data["unit"].as_str() == per
                    && (doc.data["minimum"].is_null()
                        || doc.data["minimum"]["unit"].as_str() == per),
                "The offer price must use the item unit as denominator."
            );
        }
        ("item-revision", "components.quantity") => ensure!(
            per.is_some() && doc.data["unit"].as_str() == per,
            "A component quantity must use the output unit as denominator."
        ),
        ("pricing-plan", "base_price_per_period") if doc.data["billing_period"] == "one_off" => {
            if let Some(per) = per {
                base_price(catalog, doc, per)?;
            }
        }
        (
            "pricing-plan",
            "base_price_per_period"
            | "brackets.unit_price"
            | "usage_limits.overage_price_per_unit"
            | "usage_limits.hard_limit"
            | "usage_limits.soft_limit",
        )
        | ("digital-product", "price")
        | ("invoice-issued" | "invoice-received", "lines.unit_price") => {}
        _ => ensure!(per.is_none(), "This field does not declare a rate."),
    }
    Ok(())
}
