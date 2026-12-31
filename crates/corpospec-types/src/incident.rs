//! Operational incidents, their impact and the response timeline.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Incident severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpIncidentSeverity {
    /// Sev-5 — informational / non-impacting.
    Sev5,
    /// Sev-4 — minor degradation; few users affected.
    Sev4,
    /// Sev-3 — partial outage / significant degradation.
    Sev3,
    /// Sev-2 — major outage / many users impacted.
    Sev2,
    /// Sev-1 — full outage / business-critical.
    Sev1,
}

/// Incident kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpIncidentKind {
    /// Full outage.
    Outage,
    /// Partial outage.
    PartialOutage,
    /// Performance degradation.
    PerformanceDegradation,
    /// Data correctness / consistency.
    DataCorrectness,
    /// Billing error.
    Billing,
    /// Customer-facing UX / feature broken.
    FeatureBreakage,
    /// Third-party dependency failure.
    DependencyFailure,
    /// Deployment / release-introduced regression.
    DeploymentRollback,
    /// Capacity / saturation.
    Capacity,
    /// Configuration error.
    Configuration,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpIncidentStatus {
    Detected,
    Investigating,
    Mitigating,
    Resolved,
    Postmortem,
    Closed,
}

/// One timeline entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IncidentTimeline {
    #[cfg_attr(feature = "schema", schemars(with = "crate::common::EventTime"))]
    pub at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub actor: PathRef,
    pub note: String,
}

/// Corrective-action item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CorrectiveAction {
    pub description: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub due_date: IsoDate,
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub tracker_ref: Option<PathRef>,
}

/// Operational incident.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Incident {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: OpIncidentKind,
    pub severity: OpIncidentSeverity,
    pub status: OpIncidentStatus,
    pub title: String,
    pub summary: String,
    #[cfg_attr(feature = "schema", schemars(with = "crate::common::EventTime"))]
    pub detected_at: IsoDate,
    /// When users first felt impact (may pre-date detection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::common::EventTime>")
    )]
    pub impact_started_at: Option<IsoDate>,
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::common::EventTime>")
    )]
    pub mitigated_at: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::common::EventTime>")
    )]
    pub resolved_at: Option<IsoDate>,
    /// PathRefs to affected services.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-catalog-entry", "product"])))]
    pub affected_services: Vec<PathRef>,
    /// Affected customer count (best estimate).
    pub affected_customers: i32,
    /// Whether customers were directly impacted.
    pub customer_facing: bool,
    /// Whether a status-page update was published.
    pub status_page_updated: bool,
    /// PathRef to status-page artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub status_page_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub incident_commander: PathRef,
    pub timeline: Vec<IncidentTimeline>,
    /// PathRefs to runbooks used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub runbook_refs: Vec<PathRef>,
    /// Root-cause narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_cause: Option<String>,
    /// Contributing factors (non-blameless framing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contributing_factors: Vec<String>,
    pub corrective_actions: Vec<CorrectiveAction>,
    /// PathRef to the postmortem document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub postmortem_ref: Option<PathRef>,
    /// Whether SLA credit was triggered (cross-link to
    /// service_level_agreement.rs).
    pub sla_credit_triggered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_credit_pct: Option<f64>,
    pub created_at: IsoDate,
}

// EventTime preserves either a date or an offset timestamp. Normalize the
// latter to UTC seconds. Compare trimmed decimal fractions as digit strings
// so subsecond ordering remains exact even beyond nanosecond precision.
fn instant(raw: &str) -> Option<(i64, &str)> {
    fn pair(field: &str, max: i64) -> Option<i64> {
        if field.len() != 2 || !field.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n = field.parse().ok()?;
        (n <= max).then_some(n)
    }

    let (date, time) = raw.split_once(['T', 't'])?;
    let days = crate::calendar::days_from_iso_date(date)?;
    let (clock, offset) = if let Some(clock) = time.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let (clock, zone) = time.split_at_checked(time.len().checked_sub(6)?)?;
        let (sign, offset) = zone.split_at_checked(1)?;
        let (h, m) = offset.split_once(':')?;
        let minutes = pair(h, 23)? * 60 + pair(m, 59)?;
        (
            clock,
            match sign {
                "+" => minutes,
                "-" => -minutes,
                _ => return None,
            },
        )
    };
    let (hour, rest) = clock.split_once(':')?;
    let (minute, seconds) = rest.split_once(':')?;
    let (second, fraction) = match seconds.split_once('.') {
        Some((s, f)) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => {
            (s, f.trim_end_matches('0'))
        }
        Some(_) => return None,
        None => (seconds, ""),
    };
    let minutes = days * 1440 + pair(hour, 23)? * 60 + pair(minute, 59)? - offset;
    Some((minutes * 60 + pair(second, 59)?, fraction))
}

impl Incident {
    /// With two offset timestamps, count complete elapsed minutes. With
    /// two dates, return the calendar-day difference times 1,440, so a
    /// same-day result of zero does not establish zero downtime.
    /// Missing, reversed, malformed, leap-second or mixed-precision
    /// endpoints return `None`.
    pub fn duration_minutes(&self) -> Option<i64> {
        let resolved = self.resolved_at.as_ref()?;
        if let Some(days) = crate::calendar::days_between(&self.detected_at, resolved) {
            return (days >= 0).then_some(days * 1440);
        }
        let (start, a) = instant(&self.detected_at.0)?;
        let (end, b) = instant(&resolved.0)?;
        let seconds = end - start - i64::from(b < a);
        (seconds >= 0).then_some(seconds / 60)
    }

    /// Whether the incident triggers a postmortem (default policy:
    /// Sev-3 or worse, or any customer-facing).
    pub fn postmortem_required(&self) -> bool {
        self.severity >= OpIncidentSeverity::Sev3 || self.customer_facing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_incident() -> Incident {
        Incident {
            id: PathRef("operations/incidents/2026-05-005-api-degradation".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: OpIncidentKind::PerformanceDegradation,
            severity: OpIncidentSeverity::Sev3,
            status: OpIncidentStatus::Resolved,
            title: "Portal API p99 latency spike to 5s".into(),
            summary: "Slow query on /tenants endpoint degraded p99 latency from 250ms to 5s for ~25 minutes.".into(),
            detected_at: IsoDate("2026-05-15".into()),
            impact_started_at: Some(IsoDate("2026-05-15".into())),
            mitigated_at: Some(IsoDate("2026-05-15".into())),
            resolved_at: Some(IsoDate("2026-05-15".into())),
            affected_services: vec![PathRef("product/portal".into())],
            affected_customers: 14,
            customer_facing: true,
            status_page_updated: true,
            status_page_ref: Some(PathRef("public/status/2026-05-15-incident".into())),
            incident_commander: PathRef("people/team/sre".into()),
            timeline: vec![
                IncidentTimeline {
                    at: IsoDate("2026-05-15".into()),
                    actor: PathRef("people/team/sre".into()),
                    note: "Page fired on p99 latency SLO breach".into(),
                },
                IncidentTimeline {
                    at: IsoDate("2026-05-15".into()),
                    actor: PathRef("people/team/sre".into()),
                    note: "Identified missing index; deployed fix".into(),
                },
            ],
            runbook_refs: vec![],
            root_cause: Some("Missing composite index on tenants.organisation_id".into()),
            contributing_factors: vec![
                "Schema migration on 2026-05-10 introduced query plan regression".into(),
                "Query plan monitoring not in alerting".into(),
            ],
            corrective_actions: vec![CorrectiveAction {
                description: "Add query-plan regression alert".into(),
                owner: PathRef("people/team/sre".into()),
                due_date: IsoDate("2026-06-01".into()),
                completed: false,
                completed_on: None,
                tracker_ref: None,
            }],
            postmortem_ref: Some(PathRef("operations/postmortems/2026-05-15.md".into())),
            sla_credit_triggered: false,
            sla_credit_pct: None,
            created_at: IsoDate("2026-05-15".into()),
        }
    }

    #[test]
    fn severity_orderable() {
        assert!(OpIncidentSeverity::Sev1 > OpIncidentSeverity::Sev3);
    }

    #[test]
    fn postmortem_required_for_sev3() {
        let i = sample_incident();
        assert!(i.postmortem_required());
    }

    #[test]
    fn postmortem_not_required_for_sev5_internal() {
        let mut i = sample_incident();
        i.severity = OpIncidentSeverity::Sev5;
        i.customer_facing = false;
        assert!(!i.postmortem_required());
    }

    #[test]
    fn duration_minutes_when_resolved_same_day() {
        let i = sample_incident();
        // No date boundary crossed. Intraday downtime is unknown.
        assert_eq!(i.duration_minutes(), Some(0));
    }

    #[test]
    fn duration_counts_calendar_days_or_whole_minutes_between_instants() {
        let mut incident = sample_incident();
        for (start, end, expected) in [
            ("2026-01-31", "2026-02-01", Some(1440)),
            ("2024-02-28", "2024-03-01", Some(2880)),
            ("2026-12-31", "2027-01-01", Some(1440)),
            ("2026-12-31", "2026-12-30", None),
            ("2026-02-29", "2026-03-31", None),
            ("2026-01-01", "2026-01-01T10:00:00Z", None),
            ("2026-01-01T00:00:00Z", "2026-01-01", None),
            (
                "2026-01-01T00:00:00+01:00",
                "2025-12-31T23:11:59Z",
                Some(11),
            ),
            ("2026-01-01T00:00:00.50Z", "2026-01-01T00:01:00.5Z", Some(1)),
            (
                "2026-01-01T00:00:00.5Z",
                "2026-01-01T00:01:00.499Z",
                Some(0),
            ),
            ("2026-01-01T00:00:00.1Z", "2026-01-01T00:00:00.01Z", None),
            ("2026-01-01T23:59:30-01:30", "2026-01-02T01:30:30Z", Some(1)),
            ("2026-01-01T01:00:00", "2026-01-01T01:00:00Z", None),
            ("2026-01-01T24:00:00Z", "2026-01-02T01:00:00Z", None),
            ("2026-01-01T00:60:00Z", "2026-01-02T01:00:00Z", None),
            ("2026-01-01T00:00:00+24:00", "2026-01-02T01:00:00Z", None),
            ("2026-01-01T00:00:00+01:60", "2026-01-02T01:00:00Z", None),
            ("2026-01-01T00:00:00.Z", "2026-01-02T01:00:00Z", None),
            ("2026-01-01T00:00:00.1.1Z", "2026-01-02T01:00:00Z", None),
            ("2016-12-31T23:59:60Z", "2017-01-01T00:01:00Z", None),
        ] {
            incident.detected_at = IsoDate(start.into());
            incident.resolved_at = Some(IsoDate(end.into()));
            assert_eq!(incident.duration_minutes(), expected, "{start} {end}");
        }
        incident.resolved_at = None;
        assert_eq!(incident.duration_minutes(), None);
    }
}
