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

impl Incident {
    /// Resolution duration in minutes (None if not resolved).
    pub fn duration_minutes(&self) -> Option<i64> {
        let resolved = self.resolved_at.as_ref()?;
        let parse = |d: &str| -> i64 {
            let mut it = d.splitn(3, '-');
            let y: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let m: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let day: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            y * 365 + m * 30 + day
        };
        let det = parse(self.detected_at.0.as_str());
        let res = parse(resolved.0.as_str());
        Some((res - det) * 24 * 60)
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
        // Detected and resolved same day with our approximate diff →
        // 0 days × 1440 = 0 minutes.
        assert_eq!(i.duration_minutes(), Some(0));
    }
}
