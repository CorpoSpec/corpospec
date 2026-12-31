//! A lead names a deal, and each deal names an account. Neither link
//! establishes exclusivity, an onboarding event, a plan or a payment.
use super::{Check, Record, dated, list, populated, require, text};
use crate::{layers::commerce::decimal, refs::validate_path_ref_shape};
use chrono::{DateTime, NaiveDate};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Evidence<'a> = BTreeMap<&'a str, Option<Record<'a>>>;

fn local<'a>(keys: &Evidence<'a>, key: &str, slug: &str) -> Option<Record<'a>> {
    keys.get(key)
        .copied()
        .flatten()
        .filter(|r| r.slug == slug && !key.contains(':'))
}

// Preserve the legacy external account convention. Only its literal identifier
// can be compared. A local alias instead resolves to a unique physical record.
fn account<'a>(
    keys: &Evidence<'a>,
    key: &'a str,
    captured: Option<&str>,
) -> Result<&'a str, &'static str> {
    if key.contains(':') && validate_path_ref_shape(key).is_ok() {
        return Ok(key);
    }
    let customer = local(keys, key, "customer")
        .ok_or("link one unambiguous customer account by id or path")?;
    if let Some(day) = captured {
        require(
            text(customer.value, "onboarded_at") <= day,
            "customer health predates onboarding",
        )?;
    }
    Ok(customer.path)
}

pub(super) fn lead(v: &Value, keys: &Evidence<'_>) -> Check {
    require(
        dated(v, "created_at", "last_contacted_at")
            && (v["stage"] != "inquiry" || v["last_contacted_at"].is_null())
            && v["qualification_score"]
                .as_f64()
                .is_none_or(|n| (0.0..=100.0).contains(&n)),
        "check lead contact chronology, stage and qualification score",
    )?;
    require(
        (v["stage"] == "disqualified") == v["disqualification_reason"].is_string(),
        "record the reason only for a disqualified lead",
    )?;
    require(
        (v["stage"] == "converted") == v["converted_opportunity"].is_string(),
        "link converted leads to their opportunity",
    )?;
    if v["stage"] == "converted" {
        let deal = local(keys, text(v, "converted_opportunity"), "opportunity")
            .ok_or("the converted opportunity must exist unambiguously")?;
        require(
            text(deal.value, "created_at") >= text(v, "created_at"),
            "opportunity predates the lead",
        )?;
    }
    Ok(())
}

pub(super) fn opportunity(v: &Value, keys: &Evidence<'_>) -> Check {
    account(keys, text(v, "account"), None)?;
    require(
        v["amount"].as_f64().is_some_and(|n| n >= 0.0),
        "use a nonnegative amount for annual contract value",
    )?;
    let probability = v["probability"]
        .as_f64()
        .filter(|p| (0.0..=1.0).contains(p))
        .ok_or("win probability must be between zero and one")?;
    // A target date need not equal the actual close. An imported outcome
    // may lack an actual date, which cannot be inferred from its target.
    require(
        dated(v, "created_at", "close_date") && dated(v, "created_at", "closed_at"),
        "target or actual close predates opportunity creation",
    )?;
    require(
        v["stage"] == "closed_lost" || v["loss_reason"].is_null(),
        "record a loss reason only on a closed-lost opportunity",
    )?;
    match text(v, "stage") {
        "closed_won" => require(
            probability == 1.0,
            "won opportunities must have win probability one",
        ),
        "closed_lost" => require(
            probability == 0.0,
            "lost opportunities must have win probability zero",
        ),
        "disqualified" => Ok(()), // Removed before close. A prior forecast may remain.
        _ => require(
            v["closed_at"].is_null(),
            "an open opportunity cannot have an actual close date",
        ),
    }
}

const SCALE: i128 = 1_000_000_000;

fn score(n: &Value) -> Result<i128, &'static str> {
    decimal(n, SCALE)
        .filter(|x| (0..=100 * SCALE).contains(x))
        .ok_or("scores must be between zero and 100 with at most nine decimal places")
}

fn date(v: &Value, field: &str) -> Result<NaiveDate, &'static str> {
    text(v, field)
        .parse::<NaiveDate>()
        .map_err(|_| "invalid health snapshot date")
}

// A 30-day delta describes a score difference, independent of changes in
// weights. Sparse history, unlinked readings and other windows are not a
// baseline. If multiple samples exist that day, accept any matching one.
fn baselines<'a>(
    v: &Value,
    keys: &Evidence<'a>,
    captured: NaiveDate,
) -> Result<BTreeMap<&'a str, BTreeSet<i128>>, &'static str> {
    let customer = account(keys, text(v, "customer"), Some(text(v, "captured_at")))?;
    let mut previous = BTreeSet::new();
    let mut scores = BTreeMap::<_, BTreeSet<_>>::new();
    for reference in list(v, "trend_snapshots") {
        let before = local(
            keys,
            reference.as_str().unwrap_or_default(),
            "customer-health",
        )
        .ok_or("missing or ambiguous prior health snapshot")?;
        let age = (captured - date(before.value, "captured_at")?).num_days();
        require(
            age > 0
                && previous.insert(before.path)
                && account(keys, text(before.value, "customer"), None)? == customer,
            "trend requires distinct earlier snapshots for this customer",
        )?;
        if age == 30 {
            for row in list(before.value, "components") {
                scores
                    .entry(text(row, "key"))
                    .or_default()
                    .insert(score(&row["score"])?);
            }
        }
    }
    Ok(scores)
}

fn signals(v: &Value, keys: &Evidence<'_>, captured: NaiveDate) -> Check {
    for signal in list(v, "signals") {
        let Some(key) = signal["source_ref"].as_str() else {
            continue;
        };
        if key.contains(':') && validate_path_ref_shape(key).is_ok() {
            continue;
        }
        let event = local(keys, key, "incident")
            .ok_or("link each local health signal source to an unambiguous incident")?;
        // Detection can follow customer impact. With an offset timestamp and
        // a date-only capture, allow the calendar boundary on either side.
        let already = |stamp: &str| {
            stamp.parse::<NaiveDate>().is_ok_and(|day| day <= captured)
                || DateTime::parse_from_rfc3339(stamp)
                    .is_ok_and(|t| (t.naive_utc().date() - captured).num_days() <= 1)
        };
        require(
            already(text(event.value, "impact_started_at"))
                || already(text(event.value, "detected_at")),
            "the health signal predates both the incident impact and detection",
        )?;
    }
    Ok(())
}

pub(super) fn health(v: &Value, keys: &Evidence<'_>) -> Check {
    let captured = date(v, "captured_at")?;
    require(
        v["days_to_renewal"] == (date(v, "renewal_date")? - captured).num_days(),
        "renewal interval disagrees with the dates",
    )?;
    signals(v, keys, captured)?;
    let prior = baselines(v, keys, captured)?;
    let mut weights = 0;
    let mut composite = 0;
    let mut seen = BTreeSet::new();
    for row in list(v, "components") {
        let key = text(row, "key");
        require(
            populated(key) && seen.insert(key),
            "provide distinct health component keys",
        )?;
        let w = decimal(&row["weight"], SCALE)
            .filter(|w| (0..=SCALE).contains(w))
            .ok_or("component weight outside zero to one")?;
        weights += w;
        require(weights <= SCALE, "component weights exceed one")?;
        let current = score(&row["score"])?;
        composite += w * current;
        if !row["trend_30d"].is_null() {
            let previous = decimal(&row["trend_30d"], SCALE)
                .and_then(|delta| current.checked_sub(delta))
                .filter(|n| (0..=100 * SCALE).contains(n))
                .ok_or("trend_30d must imply a prior score from zero to 100 at up to nine decimal places")?;
            require(
                prior
                    .get(key)
                    .is_none_or(|candidates| candidates.contains(&previous)),
                "trend_30d disagrees with the linked component score 30 days earlier",
            )?;
        }
    }
    require(
        weights == SCALE && composite == score(&v["composite_score"])? * SCALE,
        "component weights must sum to one and reproduce the composite score",
    )
}
