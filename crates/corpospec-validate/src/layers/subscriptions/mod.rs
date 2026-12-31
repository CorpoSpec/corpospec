//! Effective access, contractual commitments and completed service evidence.
//! Read-only reconstruction shared by validation and both report commands.
mod evidence;
#[cfg(test)]
mod tests;
mod timeline;
use super::{commerce::decimal, demand::index, foundation::Record};
use crate::{ValidationError, ValidationResult, schemas};
use chrono::NaiveDate;
use corpospec_types::subscription::Subscription;
use evidence::validate_period;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub use timeline::State;
use timeline::{History, Segment};

type Check<T = ()> = Result<T, &'static str>;
type Keys<'a> = BTreeMap<&'a str, Option<Record<'a>>>;
fn need(ok: bool, message: &'static str) -> Check {
    ok.then_some(()).ok_or(message)
}
fn date(s: &str) -> Check<NaiveDate> {
    s.parse::<NaiveDate>()
        .ok()
        .filter(|d| s.len() == 10 && !s.starts_with("0000") && d.to_string() == s)
        .ok_or("use a calendar date in YYYY-MM-DD format")
}
fn text<'a>(v: &'a Value, k: &str) -> Check<&'a str> {
    v[k].as_str()
        .ok_or("missing required subscription source field")
}
fn target<'a>(keys: &Keys<'a>, key: &str, slug: &str) -> Check<&'a Value> {
    keys.get(key)
        .copied()
        .flatten()
        .filter(|r| r.slug == slug)
        .map(|r| r.value)
        .ok_or("subscription references must resolve to one local record of the expected type")
}

#[derive(Default)]
struct Claims<'a> {
    invoices: BTreeSet<(&'a str, u32)>,
    observations: BTreeSet<&'a str>,
}

fn fixed_end(contract: &Value) -> Check<Option<NaiveDate>> {
    if contract["auto_renewal"] == true && contract["status"] == "active" {
        return Ok(None);
    }
    contract["expiration_date"].as_str().map(date).transpose()
}

fn inspect<'a>(keys: &Keys<'a>, claims: &mut Claims<'a>, sub: &Subscription) -> Check {
    let owner = target(keys, &sub.entity.0, "entity")?;
    need(
        owner["id"] == sub.entity.0,
        "use the canonical billing entity ID",
    )?;
    let account = target(keys, &sub.customer.0, "customer")?;
    let contract = target(keys, &sub.contract.0, "contract")?;
    let product = target(keys, &sub.product.0, "product")?;
    if let Some(entity) = product["entity"].as_str() {
        need(
            std::ptr::eq(target(keys, entity, "entity")?, owner),
            "the product belongs to a different entity",
        )?;
    }
    need(
        matches!(
            text(contract, "type")?,
            "customer-agreement" | "service" | "license" | "consulting" | "supply" | "distribution"
        ) && contract["status"] != "draft"
            && std::ptr::eq(
                target(keys, text(contract, "counterparty")?, "customer")?,
                account,
            ),
        "choose a customer agreement for this account",
    )?;
    if let Some(metric) = &sub.activity_metric {
        target(keys, &metric.0, "metric")?;
    }
    need(!sub.events.is_empty(), "record at least one decision")?;
    let history = History::replay(keys, sub, NaiveDate::MAX, NaiveDate::MAX)?;
    // A customer snapshot cannot date each status change. Bound paid access
    // only by explicit dates, with the last day inclusive for a closed account.
    let onboarded = date(text(account, "onboarded_at")?)?;
    let closed = matches!(
        text(account, "status")?,
        "churned" | "terminated" | "archived"
    );
    let last = account["churned_at"]
        .as_str()
        .filter(|_| closed)
        .map(date)
        .transpose()?;
    for segment in history.active.iter().filter(|s| s.start < s.stop) {
        need(
            segment.start >= onboarded,
            "paid service predates customer onboarding",
        )?;
        if let Some(last) = last {
            need(
                segment.stop.pred_opt().is_some_and(|day| day <= last),
                "paid service extends beyond customer churn",
            )?;
        }
    }
    let begins = date(text(contract, "effective_date")?)?;
    let ends = fixed_end(contract)?;
    if matches!(text(contract, "status")?, "expired" | "terminated") && ends.is_none() {
        use corpospec_types::subscription::SubscriptionAction as Action;
        need(
            sub.events
                .last()
                .is_some_and(|e| matches!(e.action, Action::Cancel | Action::Terminate)),
            "a closed agreement needs an explicit end date or closing service decision",
        )?;
    }
    let mut last_recorded = None;
    for e in &sub.events {
        let recorded = date(&e.recorded_on.0)?;
        need(
            last_recorded.is_none_or(|last| last <= recorded),
            "record each decision before any decision that relies on it",
        )?;
        last_recorded = Some(recorded);
        let day = date(&e.effective_on.0)?;
        need(day >= begins, "service decision predates the agreement")?;
        if let Some(end) = ends {
            use corpospec_types::subscription::SubscriptionAction as Action;
            if !matches!(e.action, Action::Cancel | Action::Terminate) {
                need(day <= end, "service decision follows the agreement")?;
            }
            if let Some(trial) = &e.trial_until {
                need(
                    date(&trial.0)?.pred_opt().is_some_and(|last| last <= end),
                    "trial extends beyond the agreement",
                )?;
            }
        }
        need(
            super::stock::visible_label(&e.evidence.0),
            "include the decision evidence reference",
        )?;
        match keys.get(e.evidence.0.as_str()) {
            Some(Some(r)) => match r.slug {
                "contract" => need(
                    std::ptr::eq(r.value, contract),
                    "a different customer agreement is not a decision for this subscription",
                )?,
                "trade-order" => need(
                    r.value["side"] == "sell"
                        && std::ptr::eq(
                            target(keys, text(r.value, "party")?, "customer")?,
                            account,
                        )
                        && std::ptr::eq(target(keys, text(r.value, "entity")?, "entity")?, owner)
                        && date(text(r.value, "ordered_on")?)? <= recorded
                        && !matches!(text(r.value, "status")?, "draft" | "cancelled"),
                    "use the customer's sales order as decision evidence",
                )?,
                "audit-evidence" => need(
                    std::ptr::eq(target(keys, text(r.value, "entity")?, "entity")?, owner)
                        && date(text(r.value, "collected_on")?)? <= recorded
                        && r.value["review_status"] != "rejected",
                    "use decision evidence collected by this entity before recording the change",
                )?,
                _ => return Err("select a customer agreement, sales order or decision evidence"),
            },
            None if e.evidence.0.starts_with("evidence/")
                && super::stock::visible_label(&e.evidence.0["evidence/".len()..]) => {}
            _ => return Err("use a unique decision source or an explicit evidence/ pointer"),
        }
    }
    if let Some(end) = ends {
        need(
            history
                .active
                .iter()
                .all(|s| s.stop.pred_opt().is_some_and(|last| last <= end)),
            "the active service extends beyond the agreement",
        )?;
    }
    let mut previous = None;
    let mut active = history.active.iter().peekable();
    for p in &sub.periods {
        let day = date(&p.start.0)?;
        need(
            previous.is_none_or(|last| last < day),
            "service periods must be ordered and cannot overlap",
        )?;
        previous = Some(date(&p.end.0)?);
        while active.peek().is_some_and(|s| s.stop <= day) {
            active.next();
        }
        let seg = active
            .peek()
            .ok_or("no paid term covers the service period")?;
        validate_period(keys, claims, sub, p, seg)?;
    }
    Ok(())
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if !records.iter().any(|r| r.slug == "subscription") {
        return;
    }
    let keys = index(records);
    let mut claims = Claims::default();
    for r in records.iter().filter(|r| r.slug == "subscription") {
        let result = Subscription::deserialize(r.value)
            .map_err(|_| "invalid recurring agreement")
            .and_then(|s| inspect(&keys, &mut claims, &s));
        if let Err(message) = result {
            errors.push(format!("Layer 4: {}: {message}", r.path));
        }
    }
}

/// A positive activity signal does not independently establish delivery.
#[derive(Debug, Serialize)]
pub struct Period {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub recorded_on: NaiveDate,
    pub observation: Option<String>,
    pub positive_activity: bool,
    pub invoice: Option<String>,
    pub invoice_line: Option<u32>,
    pub recognition: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Account {
    pub id: String,
    pub entity: String,
    pub customer: String,
    pub product: String,
    pub contract: String,
    pub state: State,
    pub changes: usize,
    /// Effective and recorded decisions only. Never expose a later event.
    pub decisions: Vec<corpospec_types::subscription::SubscriptionEvent>,
    /// First date without current rights absent a further decision.
    pub renew_on: Option<NaiveDate>,
    pub trial_until: Option<NaiveDate>,
    pub rate: Option<Rate>,
    pub active_days: i64,
    pub observed_days: i64,
    pub billed_days: i64,
    pub periods: Vec<Period>,
}

#[derive(Debug, Serialize)]
pub struct Rate {
    pub plan: String,
    pub units: u32,
    pub unit_price: corpospec_types::foundation::Money,
    pub billing_months: u32,
}

fn project(
    keys: &Keys<'_>,
    sub: Subscription,
    from: NaiveDate,
    as_of: NaiveDate,
    known_on: NaiveDate,
) -> Check<Option<Account>> {
    let mut history = History::replay(keys, &sub, as_of, known_on)?;
    // A later recorded cancellation can shorten an earlier commitment.
    // Even before that decision is visible, respect the agreement's fixed end.
    if let Some(end) = fixed_end(target(keys, &sub.contract.0, "contract")?)?
        && let Some(stop) = end.succ_opt()
    {
        for segment in &mut history.active {
            segment.stop = segment.stop.min(stop);
        }
        if let Some(until) = history.through.as_mut() {
            *until = (*until).min(stop);
            if *until <= as_of {
                history.state = Some(State::Expired);
            }
        }
    }
    let Some(state) = history.state else {
        return Ok(None);
    };
    let mut total = 0;
    for segment in &history.active {
        let start = segment.start.max(from);
        let through = segment
            .stop
            .pred_opt()
            .ok_or("invalid subscription boundary")?
            .min(as_of);
        total += ((through - start).num_days() + 1).max(0);
    }
    let mut observed = 0;
    let mut billed = 0;
    let mut periods = Vec::new();
    for p in &sub.periods {
        let start = date(&p.start.0)?;
        let end = date(&p.end.0)?;
        let recorded_on = date(&p.recorded_on.0)?;
        // Do not infer completion of a partly elapsed service period.
        if end > as_of || end < from || recorded_on > known_on {
            continue;
        }
        let days = (end - start.max(from)).num_days() + 1;
        if p.invoice.is_some() {
            billed += days;
        }
        let mut positive_activity = false;
        if let Some(obs) = &p.observation {
            let v = target(keys, &obs.0, "metric-observation")?;
            positive_activity = v["value"]["units"].as_i64().is_some_and(|n| n > 0);
            observed += days;
        }
        periods.push(Period {
            start,
            end,
            recorded_on,
            positive_activity,
            observation: p.observation.as_ref().map(|r| r.0.clone()),
            invoice: p.invoice.as_ref().map(|r| r.0.clone()),
            invoice_line: p.invoice_line,
            recognition: p.recognition.as_ref().map(|r| r.0.clone()),
        });
    }
    let rate = if state == State::Active {
        let seg = history
            .active
            .last()
            .ok_or("missing active subscription terms")?;
        Some(Rate {
            plan: seg.terms.plan.0.clone(),
            units: seg.terms.units,
            unit_price: seg.terms.unit_price.clone(),
            billing_months: seg.months,
        })
    } else {
        None
    };
    let renew_on = if matches!(state, State::Active | State::Paused) {
        history.through
    } else {
        None
    };
    let trial_until = if state == State::Trial {
        history.through
    } else {
        None
    };
    let changes = history.events;
    let decisions = sub.events.iter().take(changes).cloned().collect();
    Ok(Some(Account {
        id: sub.id.0,
        entity: sub.entity.0,
        customer: text(target(keys, &sub.customer.0, "customer")?, "id")?.to_owned(),
        product: sub.product.0,
        contract: sub.contract.0,
        state,
        changes,
        decisions,
        renew_on,
        trial_until,
        rate,
        active_days: total,
        observed_days: observed,
        billed_days: billed,
        periods,
    }))
}

/// Reconstruct paid access on the selected days, using changes known at
/// review. Pass a complete validated company snapshot, including later rows.
/// All periods, even outside the review, must have unique source records.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    from: &str,
    as_of: &str,
    known_on: &str,
) -> ValidationResult<Vec<Account>> {
    let parse = |s: &str| date(s).map_err(ValidationError::msg);
    let (from, as_of, known_on) = (parse(from)?, parse(as_of)?, parse(known_on)?);
    if !(from <= as_of && as_of <= known_on) {
        return Err(ValidationError::msg(
            "Use ordered service and review dates.",
        ));
    }
    let mut roots = Vec::new();
    for (path, value) in records {
        if roots.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schemas::schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Supply only registered company records."))?;
        roots.push(Record { slug, path, value });
    }
    let keys = index(&roots);
    let mut results = Vec::new();
    let mut claims = Claims::default();
    for r in roots.iter().filter(|r| r.slug == "subscription") {
        let sub = Subscription::deserialize(r.value)
            .map_err(|_| ValidationError::msg("Check subscription record structure."))?;
        if r.path.strip_suffix(".yaml") != Some(&sub.id.0)
            || !matches!(keys.get(sub.id.0.as_str()), Some(Some(_)))
        {
            return Err(ValidationError::msg(
                "Use an unambiguous subscription ID matching its file.",
            ));
        }
        inspect(&keys, &mut claims, &sub).map_err(ValidationError::msg)?;
        if let Some(view) =
            project(&keys, sub, from, as_of, known_on).map_err(ValidationError::msg)?
        {
            results.push(view);
        }
    }
    results.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(results)
}
