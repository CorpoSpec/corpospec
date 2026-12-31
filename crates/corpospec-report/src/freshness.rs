//! Compare the most recent known measurement in each observed scope with
//! its definition's cadence. This cannot identify an entirely missing scope.
use crate::{inventory::Snapshot, loader};
use anyhow::{Context, Result, ensure};
use chrono::{Datelike, Days, Months, NaiveDate};
use corpospec_types::metrics::MetricFrequency;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Keep canonical IDs and availability dates for the consistency engine.
/// Only the aggregate summary is suitable for rendering.
pub struct Review {
    pub availability: Vec<(String, String)>,
    pub summary: Summary,
}

#[derive(Serialize)]
pub struct Summary {
    pub as_of: String,
    pub definitions: usize,
    pub unavailable_metrics: usize,
    pub current_scopes: usize,
    pub stale_scopes: usize,
    pub stale_metrics: usize,
    pub basis: &'static str,
    pub limits: &'static str,
    #[serde(skip)]
    stale: Vec<Option<String>>,
}

impl Summary {
    /// One warning per stale definition. A restricted definition has no public ID.
    pub fn stale(&self) -> impl Iterator<Item = Option<&str>> {
        self.stale.iter().map(Option::as_deref)
    }
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Scope<'a> {
    Snapshot(Option<&'a str>),
    Observation {
        entity: &'a str,
        unit: &'a str,
        currency: Option<&'a str>,
        dimensions: BTreeMap<&'a str, &'a str>,
    },
}

// Preserve a closing month-end, including in February. Otherwise keep
// the same day of the month, clamped in a shorter destination month.
fn through(day: NaiveDate, frequency: &MetricFrequency) -> Option<NaiveDate> {
    let months = Months::new(match frequency {
        MetricFrequency::Daily => return day.checked_add_days(Days::new(1)),
        MetricFrequency::Weekly => return day.checked_add_days(Days::new(7)),
        MetricFrequency::Monthly => 1,
        MetricFrequency::Quarterly => 3,
        MetricFrequency::Annually => 12,
    });
    let next = day.succ_opt()?;
    if next.day() == 1 {
        next.checked_add_months(months)?.pred_opt()
    } else {
        day.checked_add_months(months)
    }
}

fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .context("Check metric and observation fields.")
}

/// Use one stable snapshot for both original availability and freshness.
/// A correction changes the day the current value became known, never
/// the day through which it was measured. Future scopes stay out of view.
pub fn review(source: &Snapshot, as_of: &str) -> Result<Review> {
    let today = loader::date(as_of)?;
    ensure!(
        as_of.len() == 10
            && ["metric", "metric-snapshot", "metric-observation"]
                .iter()
                .all(|slug| source.inventory().roots[*slug].invalid == 0),
        "Check the review date and all metric records."
    );
    let aliases = source.metric_aliases()?;
    let metric = |key: &str| {
        aliases
            .get(key)
            .copied()
            .context("Unknown metric in a reading.")
    };
    let mut entities = BTreeMap::new();
    for (path, doc) in source.records() {
        if corpospec_validate::schemas::schema_for_path(path) == Some("entity") {
            let id = text(&doc["id"])?;
            entities.insert(id, id);
            entities.insert(
                path.strip_suffix(".yaml")
                    .context("Check entity filenames.")?,
                id,
            );
        }
    }
    let mut latest = BTreeMap::new();
    let mut rows = Vec::new();
    let mut missing = Vec::new();
    for doc in source.evidence("metric-snapshot") {
        let readings = loader::snapshot_rows(doc, &mut missing)?;
        // The legacy single-reading form carries no unit. Only non-null
        // batch rows produce readings, in the same order as the source.
        let mut batch = doc["values"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| !row["value"].is_null());
        for r in &readings {
            let unit = batch.next().and_then(|row| row["unit"].as_str());
            let key = (metric(&r.metric)?, Scope::Snapshot(unit));
            let end = loader::date(&r.as_of)?;
            let known = r
                .restated_on
                .as_deref()
                .map(loader::date)
                .transpose()?
                .unwrap_or(end);
            if known <= today {
                let last = latest.entry(key).or_insert(end);
                *last = (*last).max(end);
            }
        }
        rows.extend(readings);
    }
    for (name, _) in &missing {
        metric(name)?;
    }
    // Validate duplicate dates (including nulls), observations, evidence,
    // aliases and calculations before considering any scoped measurement.
    let availability = source.consistency_coverage(&rows, &missing)?;
    for doc in source.evidence("metric-observation") {
        if loader::date(text(&doc["recorded_on"])?)? > today {
            continue;
        }
        let scope = Scope::Observation {
            entity: entities
                .get(text(&doc["entity"])?)
                .copied()
                .context("Check the observation entity.")?,
            unit: text(&doc["value"]["unit"])?,
            currency: doc["currency"].as_str(),
            dimensions: doc["dimensions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|dim| Ok((text(&dim["name"])?, text(&dim["value"])?)))
                .collect::<Result<_>>()?,
        };
        let end = loader::date(text(&doc["end"])?)?;
        let last = latest
            .entry((metric(text(&doc["metric"])?)?, scope))
            .or_insert(end);
        *last = (*last).max(end);
    }

    let mut definitions = BTreeMap::new();
    for doc in source.evidence("metric") {
        let frequency: MetricFrequency = serde_json::from_value(doc["frequency"].clone())
            .context("Check each metric frequency.")?;
        definitions.insert(
            text(&doc["id"])?,
            (frequency, doc["calculation"] == "survey_response_rate"),
        );
    }
    let mut seen = BTreeSet::new();
    let mut stale = BTreeSet::new();
    let mut stale_scopes = 0;
    for ((id, _), end) in &latest {
        seen.insert(*id);
        if today > through(*end, &definitions[id].0).context("Metric date outside calendar.")? {
            stale_scopes += 1;
            stale.insert(*id);
        }
    }
    let summary = Summary {
        as_of: as_of.into(),
        definitions: definitions.len(),
        unavailable_metrics: definitions.len() - seen.len(),
        current_scopes: latest.len() - stale_scopes,
        stale_scopes,
        stale_metrics: stale.len(),
        stale: stale
            .into_iter()
            .map(|id| (!definitions[id].1).then(|| id.to_string()))
            .collect(),
        basis: "Latest known measurement end in each scope, current through one declared cadence. Corrections do not reset its age.",
        limits: "Only known scopes are assessed. Snapshots are separate from entity and dimension readings. This cannot prove completeness or ongoing obligations.",
    };
    Ok(Review {
        availability,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence_uses_calendar_months_and_preserves_month_ends() {
        use MetricFrequency::*;
        for (start, frequency, expected) in [
            ("2023-12-31", Daily, "2024-01-01"),
            ("2024-02-25", Weekly, "2024-03-03"),
            ("2024-01-30", Monthly, "2024-02-29"),
            ("2024-02-29", Monthly, "2024-03-31"),
            ("2024-02-29", Annually, "2025-02-28"),
            ("2023-11-30", Quarterly, "2024-02-29"),
            ("2024-12-15", Quarterly, "2025-03-15"),
        ] {
            assert_eq!(
                through(loader::date(start).unwrap(), &frequency),
                Some(loader::date(expected).unwrap())
            );
        }
    }
}
