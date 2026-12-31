//! An operator explicitly chooses an additive metric. Never infer that
//! neighbouring readings or target values can be added.
use super::{
    Check, DISCLOSURE, Record, Register, Sheet, artefact, day, has_text, totals::display,
    visible_label,
};
use chrono::NaiveDate;
use corpospec_types::{
    commerce::MetricObservation, foundation::Quantity, stewardship::ImpactObservation,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Serialize)]
pub struct Impact {
    pub observation: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub recorded_on: NaiveDate,
    pub recorded: String,
    pub unit: String,
    pub sum: String,
    pub parts: Vec<Part>,
    pub basis: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Part {
    pub id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub value: String,
}

fn number(q: &Quantity) -> Check<i128> {
    let places = 9u8
        .checked_sub(q.scale)
        .ok_or("Unsupported impact precision.")?;
    Ok(i128::from(q.units) * 10i128.pow(u32::from(places)))
}

pub(super) fn compare(
    rows: &[Record<'_>],
    names: &Register<'_>,
    sheet: &Sheet,
    key: &str,
    date: NaiveDate,
    findings: &mut Vec<&'static str>,
) -> Check<Option<Impact>> {
    let observation = names.id(key, "metric-observation")?;
    let m = MetricObservation::deserialize(names.lookup(observation, "metric-observation")?)
        .map_err(|_| "Cannot read aggregate observation.")?;
    let (start, end, recorded_on) = (day(&m.start.0)?, day(&m.end.0)?, day(&m.recorded_on.0)?);
    if recorded_on > date || end > date {
        findings.push("The requested aggregate was unavailable at the cutoff.");
        return Ok(None);
    }
    if names.id(&m.entity.0, "entity")? != sheet.entity
        || start < sheet.start
        || end > sheet.end
        || end < start
        || recorded_on < end
    {
        return Err("Use an observation for this entity wholly within its disclosure period.");
    }
    if !m.dimensions.is_empty()
        || m.currency.is_some()
        || m.calculation.is_some()
        || !visible_label(&m.value.unit)
    {
        return Err(
            "Use a single additive, nonfinancial observation without dimensions or a yield calculation.",
        );
    }
    let definition = names.lookup(&m.metric.0, "metric")?;
    if !matches!(
        definition["unit"].as_str(),
        Some("count" | "days" | "months" | "hours" | "weight" | "volume" | "area" | "units")
    ) || matches!(
        m.value.unit.trim().to_ascii_lowercase().as_str(),
        "%" | "‰"
            | "percent"
            | "percentage"
            | "pct"
            | "ratio"
            | "nps"
            | "bps"
            | "basis points"
            | "score"
            | "currency"
    ) {
        return Err("Choose an additive metric family. Do not sum rates, scores or percentages.");
    }
    let mut parts = Vec::new();
    let mut evidence = BTreeSet::new();
    let mut scope = None;
    let mut sum = 0i128;
    for row in rows.iter().filter(|r| r.slug == "impact-observation") {
        let v = row.value;
        let (Some(d), Some(k)) = (v["disclosure"].as_str(), v["metric"].as_str()) else {
            continue;
        };
        if names.id(d, DISCLOSURE)? != sheet.id {
            continue;
        }
        let metric = names
            .lookup(k, "metric")
            .or_else(|_| names.lookup(k, "kpi-definition"))?;
        if !std::ptr::eq(definition, metric) {
            continue;
        }
        let o = ImpactObservation::deserialize(v).map_err(|_| "Cannot read impact observation.")?;
        let (from, to) = (day(&o.period_start.0)?, day(&o.period_end.0)?);
        if to < start || from > end {
            continue;
        }
        if from < start
            || to > end
            || from > to
            || names.id(&o.entity.0, "entity")? != sheet.entity
            || o.value.unit != m.value.unit
        {
            return Err(
                "Match the impact owner, unit and full measurement intervals to the aggregate.",
            );
        }
        if o.product.is_some()
            || o.supplier.is_some()
            || !has_text(&o.indicator)
            || !has_text(&o.boundary)
            || !has_text(&o.method)
        {
            return Err("Use unsegmented observations with an indicator, boundary and method.");
        }
        let identity = (o.indicator, o.boundary, o.method);
        if scope.as_ref().is_some_and(|prior| prior != &identity) {
            return Err("Keep a single impact indicator, boundary and method.");
        }
        scope = Some(identity);
        if !artefact(&o.evidence.0) || !evidence.insert(o.evidence.0) {
            return Err("Supply a distinct opaque evidence key per impact period.");
        }
        let amount = number(&o.value)?;
        sum = sum
            .checked_add(amount)
            .ok_or("Impact total exceeds supported range.")?;
        parts.push(Part {
            id: names.id(&o.id.0, "impact-observation")?.to_owned(),
            start: from,
            end: to,
            value: display(amount),
        });
    }
    parts.sort_unstable_by_key(|r| r.start);
    if parts.windows(2).any(|p| p[0].end >= p[1].start) {
        return Err("Cannot add overlapping impact periods.");
    }
    if parts.is_empty() {
        findings.push("No comparable impact periods are linked to this disclosure and metric.");
        return Ok(None);
    }
    let recorded = number(&m.value)?;
    if sum != recorded {
        findings.push("The impact sum differs from the dated metric observation.");
    }
    Ok(Some(Impact {
        observation: observation.to_owned(),
        start,
        end,
        recorded_on,
        recorded: display(recorded),
        unit: m.value.unit,
        sum: display(sum),
        parts,
        basis: "Explicit additive comparison. Component periods have no recording dates. Different evidence keys do not establish independent sources or complete coverage.",
    }))
}
