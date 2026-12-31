//! Check the operational, billing and recognition sources separately.
use super::{Check, Claims, Keys, Segment, date, decimal, need, target, text};
use chrono::NaiveDate;
use corpospec_types::subscription::{Subscription, SubscriptionPeriod};
use serde_json::Value;
use std::collections::BTreeMap;

// An import must explicitly name this observation and resolve the metric's
// declared integration. The receipt alone does not establish the reported value.
fn imported(keys: &Keys<'_>, v: &Value, run: &Value, source: Option<&str>) -> Check<bool> {
    let binding = target(keys, text(run, "binding")?, "integration-binding")?;
    if let Some(source) = source {
        let expected = target(keys, source, "integration")?;
        if !std::ptr::eq(
            expected,
            target(keys, text(binding, "integration")?, "integration")?,
        ) {
            return Ok(false);
        }
    }
    let provider = target(keys, text(binding, "integration")?, "integration")?;
    if let Some(mappings) = provider["pipeline"]["mappings"].as_array()
        && !mappings.is_empty()
    {
        let metric = target(keys, text(v, "metric")?, "metric")?;
        if !mappings.iter().any(|row| {
            row["target"].as_str().is_some_and(|k| {
                target(keys, k, "metric").is_ok_and(|declared| std::ptr::eq(declared, metric))
            })
        }) {
            return Ok(false);
        }
    }
    let finished = date(text(run, "finished_on")?)?;
    Ok(binding["direction"] == "import"
        && binding["target_schema"] == "metric-observation"
        && run["outcome"] == "succeeded"
        && run["rows"].as_u64().is_some_and(|n| n > 0)
        && date(text(v, "end")?)? <= finished
        && finished <= date(text(v, "recorded_on")?)?
        && run["records"].as_array().into_iter().flatten().any(|id| {
            id.as_str().is_some_and(|k| {
                target(keys, k, "metric-observation").is_ok_and(|o| std::ptr::eq(o, v))
            })
        }))
}
fn delivered(keys: &Keys<'_>, v: &Value, doc: &Value, sub: &Subscription) -> Check<bool> {
    let order = target(keys, text(doc, "order")?, "trade-order")?;
    let item = target(keys, text(doc, "item")?, "item-revision")?;
    let day = date(text(doc, "completed_on")?)?;
    Ok(doc["kind"] == "deliver"
        && order["side"] == "sell"
        && order["status"] != "cancelled"
        && target(keys, text(order, "entity")?, "entity")?["id"] == sub.entity.0
        && target(keys, text(item, "entity")?, "entity")?["id"] == sub.entity.0
        && doc["accepted"]["units"].as_i64().is_some_and(|n| n > 0)
        && std::ptr::eq(
            target(keys, text(order, "party")?, "customer")?,
            target(keys, &sub.customer.0, "customer")?,
        )
        && std::ptr::eq(
            target(keys, text(item, "product")?, "product")?,
            target(keys, &sub.product.0, "product")?,
        )
        && date(text(v, "start")?)? <= day
        && day <= date(text(v, "end")?)?)
}

// Billing establishes a charge, never a service reading. For a sourced
// metric require its own successful import. For manual measurements accept
// an execution or a dated collection with a matching owner.
fn activity_source(keys: &Keys<'_>, v: &Value, metric: &Value, sub: &Subscription) -> Check<bool> {
    let source = metric["source"]["integration"].as_str();
    let mut supported = false;
    for key in v["evidence"].as_array().into_iter().flatten() {
        let Some(Some(r)) = key.as_str().and_then(|k| keys.get(k)) else {
            return Ok(false);
        };
        let doc = r.value;
        if target(keys, text(doc, "entity")?, "entity")?["id"] != sub.entity.0 {
            return Ok(false);
        }
        let valid = match r.slug {
            "integration-run" => imported(keys, v, doc, source)?,
            "audit-evidence" => {
                let collected = date(text(doc, "collected_on")?)?;
                doc["review_status"] != "rejected"
                    && date(text(v, "end")?)? <= collected
                    && collected <= date(text(v, "recorded_on")?)?
            }
            "execution" => delivered(keys, v, doc, sub)?,
            _ => continue,
        };
        if !valid {
            return Ok(false);
        }
        if source.is_none() || r.slug == "integration-run" {
            supported = true;
        }
    }
    Ok(supported)
}

fn recognition_source(
    keys: &Keys<'_>,
    sub: &Subscription,
    period: &SubscriptionPeriod,
    schedule: &Value,
    filed: NaiveDate,
) -> Check {
    let customer = target(keys, &sub.customer.0, "customer")?;
    if let Some(id) = schedule["counterparty"].as_str() {
        need(
            std::ptr::eq(target(keys, id, "customer")?, customer),
            "the named recognition counterparty must match the service customer",
        )?;
    }
    let Some(id) = schedule["source_document"].as_str() else {
        return Ok(());
    };
    let matching = match keys.get(id) {
        Some(Some(r)) if r.slug == "contract" => {
            std::ptr::eq(r.value, target(keys, &sub.contract.0, "contract")?)
        }
        Some(Some(r)) if r.slug == "invoice-issued" => {
            let invoice = r.value;
            target(keys, text(invoice, "entity")?, "entity")?["id"] == sub.entity.0
                && std::ptr::eq(
                    target(keys, text(invoice, "customer")?, "customer")?,
                    customer,
                )
                && date(text(invoice, "issued_at")?)? <= filed
                && !matches!(text(invoice, "status")?, "draft" | "credit_noted")
                && period.invoice.as_ref().is_none_or(|key| {
                    target(keys, &key.0, "invoice-issued").is_ok_and(|v| std::ptr::eq(v, invoice))
                })
        }
        _ => false,
    };
    need(
        matching,
        "the named recognition source must match the agreement or the issued customer invoice",
    )
}

pub(super) fn validate_period<'a>(
    keys: &Keys<'a>,
    claims: &mut Claims<'a>,
    sub: &Subscription,
    period: &SubscriptionPeriod,
    seg: &Segment<'_>,
) -> Check {
    let start = date(&period.start.0)?;
    let end = date(&period.end.0)?;
    let filed = date(&period.recorded_on.0)?;
    need(
        seg.start <= start
            && start <= end
            && end < seg.stop
            && filed >= end
            && filed >= seg.recorded,
        "service must fall in one uninterrupted active interval and be recorded after the underlying events",
    )?;
    need(
        period.observation.is_some() || period.invoice.is_some(),
        "attach a service observation or an invoice line",
    )?;
    need(
        period.invoice.is_some() == period.invoice_line.is_some(),
        "identify both the invoice and its line",
    )?;
    if let Some(obs) = &period.observation {
        let v = target(keys, &obs.0, "metric-observation")?;
        let metric = sub
            .activity_metric
            .as_ref()
            .ok_or("declare an activity metric before citing an observation")?;
        let customer = target(keys, &sub.customer.0, "customer")?;
        let mut dimensions = BTreeMap::new();
        for row in v["dimensions"].as_array().into_iter().flatten() {
            need(
                dimensions
                    .insert(text(row, "name")?, text(row, "value")?)
                    .is_none(),
                "activity dimensions must be unambiguous",
            )?;
        }
        let product = target(keys, &sub.product.0, "product")?;
        need(
            dimensions.get("customer").copied() == customer["id"].as_str()
                && dimensions
                    .get("subscription")
                    .is_none_or(|id| *id == sub.id.0)
                && dimensions
                    .get("entity")
                    .is_none_or(|id| *id == sub.entity.0)
                && dimensions
                    .get("product")
                    .is_none_or(|id| Some(*id) == product["id"].as_str())
                && dimensions.get("contract").is_none_or(|id| {
                    target(keys, id, "contract").is_ok_and(|c| {
                        target(keys, &sub.contract.0, "contract")
                            .is_ok_and(|expected| std::ptr::eq(c, expected))
                    })
                })
                && target(keys, text(v, "entity")?, "entity")?["id"] == sub.entity.0
                && std::ptr::eq(
                    target(keys, text(v, "metric")?, "metric")?,
                    target(keys, &metric.0, "metric")?,
                )
                && v["start"] == period.start.0
                && v["end"] == period.end.0
                && date(text(v, "recorded_on")?)? <= filed
                && v["currency"].is_null()
                && v["value"]["units"].as_i64().is_some_and(|n| n >= 0),
            "use an activity observation for the selected customer, metric, entity and service interval",
        )?;
        need(
            activity_source(keys, v, target(keys, &metric.0, "metric")?, sub)?,
            "support activity with a successful reading import, execution or dated audit evidence",
        )?;
        need(
            claims.observations.insert(text(v, "id")?),
            "an observation cannot satisfy two service periods",
        )?;
    }
    if let (Some(key), Some(n)) = (&period.invoice, period.invoice_line) {
        let bill = target(keys, &key.0, "invoice-issued")?;
        let line = n
            .checked_sub(1)
            .and_then(|i| bill["lines"].get(i as usize))
            .ok_or("missing subscription invoice line")?;
        let rate = &seg.terms.unit_price;
        let scale = 10_i128.pow(rate.scale.into());
        let qty = i128::from(seg.terms.units);
        let unit = i128::from(rate.minor);
        need(
            std::ptr::eq(
                target(keys, text(bill, "customer")?, "customer")?,
                target(keys, &sub.customer.0, "customer")?,
            ) && target(keys, text(bill, "entity")?, "entity")?["id"] == sub.entity.0
                && date(text(bill, "issued_at")?)? <= filed
                && !matches!(text(bill, "status")?, "draft" | "credit_noted")
                && std::ptr::eq(
                    target(keys, text(line, "product")?, "product")?,
                    target(keys, &sub.product.0, "product")?,
                ),
            "invoice evidence must belong to this customer, product and entity and already be issued",
        )?;
        need(
            seg.covers_cycle(start, end)
                && bill["currency"] == rate.currency.0
                && decimal(&line["quantity"], 1) == Some(qty)
                && decimal(&line["unit_price"], scale) == Some(unit)
                && decimal(&line["total_net"], scale) == Some(qty * unit),
            "the invoice line must cover a full billing interval at the agreed price and quantity",
        )?;
        need(
            claims.invoices.insert((text(bill, "id")?, n)),
            "an invoice line cannot settle two service periods",
        )?;
    }
    if let Some(key) = &period.recognition {
        let schedule = target(keys, &key.0, "accrual-schedule")?;
        recognition_source(keys, sub, period, schedule, filed)?;
        need(
            target(keys, text(schedule, "entity")?, "entity")?["id"] == sub.entity.0
                && schedule["kind"] == "deferred_revenue"
                && schedule["status"] != "reversed"
                && date(text(schedule, "start")?)? <= start
                && date(text(schedule, "end")?)? >= end,
            "the recognition schedule must cover this service and billing entity",
        )?;
    }
    Ok(())
}
