//! Replay fixed service bookings and anonymous attendance. The complete
//! register is checked even when an earlier reporting cutoff is requested.
mod ledger;

#[cfg(test)]
mod tests;

use super::foundation::Record;
use crate::{ValidationError, ValidationResult, schemas::schema_for_path};
use chrono::{Datelike, NaiveDate};
use corpospec_types::service_series::{ServiceSeries, ServiceSession};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Scheduled,
    AwaitingEvidence,
    Cancelled,
    Delivered,
}

#[derive(Debug, Serialize)]
pub struct Session {
    pub key: u32,
    pub replaces: Option<u32>,
    pub starts_at: String,
    pub ends_at: String,
    pub state: State,
    pub attended: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Series {
    pub id: String,
    pub entity: String,
    pub totals: Totals,
    pub sessions: Vec<Session>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub booked_places: u64,
    pub booked_visits: u64,
    pub delivered_sessions: u64,
    pub cancelled_sessions: u64,
    pub replacements_delivered: u64,
    pub capacity_at_delivery: u64,
    pub delivered_visits: u64,
    pub attended: u64,
    pub absent: u64,
    pub outstanding_visits: u64,
}

impl Totals {
    fn include(&mut self, other: &Self) -> ValidationResult<()> {
        // Keep even company-wide totals exact for interoperable JSON readers.
        let sum = |a: u64, b: u64| {
            a.checked_add(b)
                .filter(|n| *n <= 9_007_199_254_740_991)
                .ok_or_else(|| {
                    ValidationError::msg("Service series total exceeds exact reporting range.")
                })
        };
        self.booked_places = sum(self.booked_places, other.booked_places)?;
        self.booked_visits = sum(self.booked_visits, other.booked_visits)?;
        self.delivered_sessions = sum(self.delivered_sessions, other.delivered_sessions)?;
        self.cancelled_sessions = sum(self.cancelled_sessions, other.cancelled_sessions)?;
        self.replacements_delivered =
            sum(self.replacements_delivered, other.replacements_delivered)?;
        self.capacity_at_delivery = sum(self.capacity_at_delivery, other.capacity_at_delivery)?;
        self.delivered_visits = sum(self.delivered_visits, other.delivered_visits)?;
        self.attended = sum(self.attended, other.attended)?;
        self.absent = sum(self.absent, other.absent)?;
        self.outstanding_visits = sum(self.outstanding_visits, other.outstanding_visits)?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub as_of: String,
    pub entity: Option<String>,
    pub totals: Totals,
    pub series: Vec<Series>,
    pub passed: bool,
}

pub(super) fn day(raw: &str) -> Result<NaiveDate, &'static str> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.year() > 0 && d.to_string() == raw)
        .ok_or("expected a YYYY-MM-DD calendar date")
}

fn project(s: &ServiceSession, as_of: NaiveDate) -> Option<Session> {
    if day(&s.scheduled_on.0).ok()? > as_of {
        return None;
    }
    let attended = s
        .delivery
        .as_ref()
        .filter(|x| day(&x.recorded_on.0).is_ok_and(|d| d <= as_of))
        .map(|d| d.attended);
    let state = if attended.is_some() {
        State::Delivered
    } else if s
        .cancellation
        .as_ref()
        .is_some_and(|x| day(&x.cancelled_on.0).is_ok_and(|d| d <= as_of))
    {
        State::Cancelled
    } else if ledger::instant(&s.ends_at).ok()?.date_naive() <= as_of {
        State::AwaitingEvidence
    } else {
        State::Scheduled
    };
    Some(Session {
        key: s.key,
        replaces: s.replaces,
        starts_at: s.starts_at.clone(),
        ends_at: s.ends_at.clone(),
        state,
        attended,
    })
}

pub(super) fn replay(
    records: &[Record<'_>],
    as_of: NaiveDate,
    entity: Option<&str>,
) -> ValidationResult<Review> {
    let mut ledger = ledger::Ledger::new(records);
    let entity = entity
        .map(|key| ledger.entity(key))
        .transpose()
        .map_err(ValidationError::msg)?;
    let mut totals = Totals::default();
    let mut series = Vec::new();
    for r in records.iter().filter(|r| r.slug == "service-series") {
        let series_error = |why: &str| ValidationError::msg(format!("{}: {why}.", r.path));
        let input = ServiceSeries::deserialize(r.value)
            .map_err(|_| series_error("check service series fields"))?;
        let (owner, places) = ledger.check(r.path, &input).map_err(series_error)?;
        if entity.is_some_and(|key| key != owner)
            || day(&input.booked_on.0).map_err(series_error)? > as_of
        {
            continue;
        }
        let mut sessions: Vec<_> = input
            .sessions
            .iter()
            .filter_map(|s| project(s, as_of))
            .collect();
        sessions.sort_by_key(|s| s.key);
        let mut row = Totals {
            booked_places: places,
            booked_visits: places * u64::from(input.sessions_per_place),
            ..Totals::default()
        };
        for s in &sessions {
            if let Some(attended) = s.attended {
                row.delivered_sessions += 1;
                row.replacements_delivered += u64::from(s.replaces.is_some());
                row.capacity_at_delivery += u64::from(input.capacity);
                row.delivered_visits += places;
                row.attended += u64::from(attended);
            } else if s.state == State::Cancelled {
                row.cancelled_sessions += 1;
            }
        }
        row.absent = row.delivered_visits - row.attended;
        row.outstanding_visits = row.booked_visits - row.delivered_visits;
        totals.include(&row)?;
        series.push(Series {
            id: input.id.0,
            entity: owner.to_owned(),
            totals: row,
            sessions,
        });
    }
    ledger.check_calendars()?;
    series.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Review {
        as_of: as_of.to_string(),
        entity: entity.map(str::to_owned),
        passed: !series.is_empty() && totals.outstanding_visits == 0,
        totals,
        series,
    })
}

/// Inclusive UTC work days after validating the half-open service interval.
pub(super) fn work_days(s: &ServiceSession) -> Result<(NaiveDate, NaiveDate), &'static str> {
    let start = ledger::instant(&s.starts_at)?;
    let end = ledger::instant(&s.ends_at)?;
    if start >= end {
        return Err("Supply a positive session interval.");
    }
    Ok((start.date_naive(), ledger::last_work_day(end)))
}

/// Pass the entire schema-valid local snapshot, including source invoices.
/// All resource and redemption checks run before selecting an entity.
pub fn reconstruct<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> ValidationResult<Review> {
    let as_of = day(as_of).map_err(ValidationError::msg)?;
    let records = records
        .into_iter()
        .filter_map(|(path, value)| {
            Some(Record {
                slug: schema_for_path(path)?,
                path,
                value,
            })
        })
        .collect::<Vec<_>>();
    replay(&records, as_of, entity)
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if records.iter().any(|r| r.slug == "service-series")
        && let Err(error) = replay(records, NaiveDate::MAX, None)
    {
        errors.push(format!("Layer 4: {error}"));
    }
}
