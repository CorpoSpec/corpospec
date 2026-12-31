//! Only expose dates, definition indexes, exact public readings and counts.
//! The data-room appendix has its own projection for the underlying records.
use super::{
    Reading, ReportError, Result, bail, date, period_to_date_range, snapshot_rows_with_units,
};
use crate::inventory::Snapshot;
use corpospec_types::{
    commerce::MetricObservation,
    entity::Entity,
    metrics::{MetricDefinition, MetricUnit},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Default, Serialize)]
pub(crate) struct MetricReport {
    // Preserve the established metric_readings key for custom templates.
    #[serde(skip)]
    pub snapshots: BTreeMap<String, DisplayReading>,
    rows: Vec<Interval>,
    late: bool,
    has_scoped: bool,
    unavailable: Vec<Missing>,
}

#[derive(Serialize)]
pub(crate) struct DisplayReading {
    #[serde(flatten)]
    pub(super) reading: Reading,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
}

#[derive(Serialize)]
struct Missing {
    index: usize,
    outside: bool,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct Interval {
    index: usize,
    start: String,
    end: String,
    recorded_on: String,
    display: String,
}

// The unit families and currency codes have already passed the schema and
// observation checks. An arbitrary label under the "units" family is private.
fn public_value(row: &MetricObservation) -> String {
    let v = &row.value;
    let scale = usize::from(v.scale);
    let mut amount = format!("{:0width$}", v.units.unsigned_abs(), width = scale + 1);
    let integer_digits = amount.len() - scale;
    if scale > 0 {
        amount.insert(integer_digits, '.');
    }
    for offset in (3..integer_digits).step_by(3) {
        amount.insert(integer_digits - offset, ',');
    }
    if v.units < 0 {
        amount.insert(0, '-');
    }
    match &row.currency {
        Some(code) => format!("{} {amount}", code.0),
        None if v.unit == "percentage" => format!("{amount}%"),
        None => format!("{amount} {}", v.unit),
    }
}

fn invalid() -> ReportError {
    ReportError::msg("Invalid metric evidence. Run corpospec validate.")
}

pub(crate) fn metric_readings(
    root: &Path,
    definitions: &[MetricDefinition],
    entities: &[Entity],
    period: Option<&str>,
) -> Result<MetricReport> {
    let window = period.map(period_to_date_range).transpose()?;
    let ids = definitions
        .iter()
        .enumerate()
        .map(|(i, m)| (m.id.0.as_str(), i))
        .collect::<BTreeMap<_, _>>();
    let mut report = MetricReport::default();
    let mut observed = BTreeSet::new();
    let mut included = BTreeSet::new();
    if root.join("metrics/observations").try_exists()?
        || root.join("metrics/snapshots").try_exists()?
    {
        let source = Snapshot::load(root).map_err(|_| invalid())?;
        let usage = &source.inventory.roots;
        source.checked_observation_dates().map_err(|_| invalid())?;
        let aliases = source.metric_aliases().map_err(|_| invalid())?;
        let mut seen = BTreeSet::new();
        for doc in source
            .documents
            .get("metric-snapshot")
            .into_iter()
            .flatten()
        {
            let mut missing = Vec::new();
            let rows = snapshot_rows_with_units(doc, &mut missing)?;
            for (metric, closing) in missing {
                let key = aliases.get(metric.as_str()).copied().unwrap_or(&metric);
                let Some(&index) = ids.get(key) else { continue };
                let end = date(&closing)?;
                if window.is_none_or(|(lo, hi)| lo <= end && end <= hi)
                    && !seen.insert((index, end))
                {
                    return bail("duplicate metric observation for the same closing date");
                }
            }
            for (mut row, unit) in rows {
                let key = aliases
                    .get(row.metric.as_str())
                    .copied()
                    .unwrap_or(&row.metric);
                let Some(&index) = ids.get(key) else { continue };
                observed.insert(index);
                let start = date(&row.date)?;
                let end = date(&row.as_of)?;
                if window.is_some_and(|(lo, hi)| start < lo || end > hi) {
                    continue;
                }
                if !seen.insert((index, end)) {
                    return bail("duplicate metric observation for the same closing date");
                }
                included.insert(index);
                let id = &definitions[index].id.0;
                if report
                    .snapshots
                    .get(id)
                    .is_none_or(|old| old.reading.as_of < row.as_of)
                {
                    row.metric.clone_from(id);
                    // Closed units and currency codes were validated above.
                    // A company-specific quantity label is private.
                    let unit = unit.map(|name| {
                        if definitions[index].unit == MetricUnit::Units && name != "units" {
                            "custom".to_owned()
                        } else {
                            name.to_owned()
                        }
                    });
                    report
                        .snapshots
                        .insert(id.clone(), DisplayReading { reading: row, unit });
                }
            }
        }

        if let Some(docs) = source.documents.get("metric-observation") {
            let single = entities.len() == 1
                && usage["entity"].records == 1
                && usage["entity"].invalid == 0
                && source.documents["entity"][0]["id"] == entities[0].id.0;
            let mut scoped = BTreeMap::new();
            for doc in docs {
                let row = MetricObservation::deserialize(doc).map_err(|_| invalid())?;
                if row.calculation
                    == Some(corpospec_types::commerce::YieldCalculation::SurveyResponseRate)
                {
                    continue;
                }
                let id = aliases.get(row.metric.0.as_str()).ok_or_else(invalid)?;
                let index = *ids.get(id).ok_or_else(invalid)?;
                observed.insert(index);
                let start = date(&row.start.0)?;
                let end = date(&row.end.0)?;
                if window.is_some_and(|(lo, hi)| start < lo || end > hi) {
                    continue;
                }
                included.insert(index);
                let recorded = date(&row.recorded_on.0)?;
                report.late |= window.is_some_and(|(_, hi)| recorded > hi);
                if !single
                    || !row.dimensions.is_empty()
                    || (definitions[index].unit == MetricUnit::Units && row.value.unit != "units")
                {
                    *scoped
                        .entry((index, row.start.0, row.end.0, row.recorded_on.0))
                        .or_insert(0usize) += 1;
                } else {
                    report.rows.push(Interval {
                        index,
                        display: public_value(&row),
                        start: row.start.0,
                        end: row.end.0,
                        recorded_on: row.recorded_on.0,
                    });
                }
            }
            report.has_scoped = !scoped.is_empty();
            for ((index, start, end, recorded_on), count) in scoped {
                report.rows.push(Interval {
                    index,
                    start,
                    end,
                    recorded_on,
                    display: format!("{count} scoped"),
                });
            }
            report.rows.sort();
        }
    }
    for index in 0..definitions.len() {
        if !included.contains(&index) {
            report.unavailable.push(Missing {
                index,
                outside: observed.contains(&index),
            });
        }
    }
    Ok(report)
}
