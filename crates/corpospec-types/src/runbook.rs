//! Operational runbook
//!
//! A runbook is the executable version of an SOP — the actions an
//! engineer or operator runs when an alert fires or an incident
//! happens. Each step has a precise command / system action and an
//! expected observable outcome. Tied to a Trigger (alert, schedule,
//! manual). SRE workbook discipline (Google) + ISO 22301 §8.4.2
//! (recovery procedure documentation).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Trigger type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunbookTrigger {
    /// Pager alert (Prometheus, Sentry, CloudWatch).
    Alert,
    /// Scheduled cron / manual cadence.
    Scheduled,
    /// Manual on-demand.
    Manual,
    /// Event-driven (webhook, message-bus).
    Event,
    /// Incident-response only.
    IncidentResponse,
}

/// Step kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Inspect (diagnose; no side effect).
    Diagnose,
    /// Mitigate (interim fix, doesn't address root cause).
    Mitigate,
    /// Fix (resolves the underlying issue).
    Fix,
    /// Communicate (notify customers, status page).
    Communicate,
    /// Escalate (page senior engineer / leadership).
    Escalate,
    /// Verify (confirm resolution).
    Verify,
    /// Postmortem (capture lessons).
    Postmortem,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunbookStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
    /// Quarantined — known broken.
    Broken,
}

/// One runbook step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RunbookStep {
    pub ordinal: i32,
    pub kind: StepKind,
    pub action: String,
    /// Concrete command / pseudo-command (e.g. `kubectl rollout
    /// restart deploy/api`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Expected observable (e.g. "p99 latency drops below 500ms").
    pub expected_observable: String,
    /// Rollback action if the step fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback: Option<String>,
}

/// Last execution of the runbook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RunbookExecution {
    pub executed_at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub executed_by: PathRef,
    pub successful: bool,
    /// PathRef to the incident this execution responded to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident"])))]
    pub incident_ref: Option<PathRef>,
    /// Time-to-resolve (minutes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mttr_minutes: Option<f64>,
    pub notes: String,
}

/// Operational runbook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Runbook {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the system / service this runbook applies to.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-catalog-entry"])))]
    pub system: PathRef,
    pub name: String,
    pub version: Semver,
    pub trigger: RunbookTrigger,
    /// Symptom / alert that this runbook resolves.
    pub trigger_summary: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    pub steps: Vec<RunbookStep>,
    /// PathRef to any related SOP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop"])))]
    pub parent_sop: Option<PathRef>,
    /// PathRef to monitoring / dashboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub dashboard_ref: Option<PathRef>,
    pub status: RunbookStatus,
    /// Recent executions for MTTR analysis.
    pub recent_executions: Vec<RunbookExecution>,
    pub last_drilled: IsoDate,
    pub next_drill_due: IsoDate,
}

impl Runbook {
    /// Average MTTR (minutes) across recent executions.
    pub fn average_mttr(&self) -> Option<f64> {
        let with_mttr: Vec<f64> = self
            .recent_executions
            .iter()
            .filter_map(|e| e.mttr_minutes)
            .collect();
        if with_mttr.is_empty() {
            None
        } else {
            Some(with_mttr.iter().sum::<f64>() / with_mttr.len() as f64)
        }
    }

    /// Whether step ordinals are strictly ascending.
    pub fn steps_strictly_ascending(&self) -> bool {
        self.steps.windows(2).all(|w| w[0].ordinal < w[1].ordinal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_runbook() -> Runbook {
        Runbook {
            id: PathRef("operations/runbooks/database-recovery".into()),
            entity: PathRef("entity/sample-entity".into()),
            system: PathRef("infra/postgres/test".into()),
            name: "Test database recovery".into(),
            version: Semver("1.1.0".into()),
            trigger: RunbookTrigger::Alert,
            trigger_summary: "The test database is unavailable.".into(),
            owner: PathRef("people/team/sre".into()),
            steps: vec![
                RunbookStep {
                    ordinal: 1,
                    kind: StepKind::Diagnose,
                    action: "Check connectivity from the test network".into(),
                    command: Some("pg_isready -h db.example.invalid".into()),
                    expected_observable: "Connection refused / timeout".into(),
                    rollback: None,
                },
                RunbookStep {
                    ordinal: 2,
                    kind: StepKind::Fix,
                    action: "Promote replica to primary".into(),
                    command: Some("demo-db switch --dry-run".into()),
                    expected_observable: "The test replica reports ready".into(),
                    rollback: Some("Restore the original test configuration".into()),
                },
                RunbookStep {
                    ordinal: 3,
                    kind: StepKind::Verify,
                    action: "Verify app traffic resumes".into(),
                    command: None,
                    expected_observable: "5xx rate drops below 0.1% within 60s".into(),
                    rollback: None,
                },
            ],
            parent_sop: Some(PathRef("operations/sops/db-incident-response".into())),
            dashboard_ref: Some(PathRef("operations/dashboards/postgres".into())),
            status: RunbookStatus::Approved,
            recent_executions: vec![RunbookExecution {
                executed_at: IsoDate("2026-03-10".into()),
                executed_by: PathRef("people/team/sre".into()),
                successful: true,
                incident_ref: Some(PathRef("security/incidents/2026-03-001".into())),
                mttr_minutes: Some(7.5),
                notes: "Recovery exercise completed".into(),
            }],
            last_drilled: IsoDate("2026-04-01".into()),
            next_drill_due: IsoDate("2026-07-01".into()),
        }
    }

    #[test]
    fn average_mttr_single_execution() {
        let r = sample_runbook();
        assert_eq!(r.average_mttr(), Some(7.5));
    }

    #[test]
    fn average_mttr_none_when_no_executions() {
        let mut r = sample_runbook();
        r.recent_executions.clear();
        assert!(r.average_mttr().is_none());
    }

    #[test]
    fn steps_strictly_ascending_true() {
        let r = sample_runbook();
        assert!(r.steps_strictly_ascending());
    }
}
