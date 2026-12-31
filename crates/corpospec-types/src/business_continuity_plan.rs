//! Continuity objectives, dependencies and exercises for one business
//! process. An exercise date records when a test took place. Its outcome
//! and the plan's required review cadence need separate checks.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Process criticality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ProcessCriticality {
    Low,
    Material,
    Critical,
    /// Cannot tolerate any downtime (active-active required).
    MissionCritical,
}

/// Test cadence + types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BcpTestKind {
    Tabletop,
    Simulation,
    FullFailover,
}

/// Plan lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BcpStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
}

/// One BCP test execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BcpTest {
    pub kind: BcpTestKind,
    pub conducted_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub conducted_by: PathRef,
    /// Whether RTO/RPO targets were met.
    pub objectives_met: bool,
    pub findings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub report_ref: Option<PathRef>,
}

/// Resource dependency (for BIA).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ResourceDependency {
    /// Resource kind (e.g. "people", "system", "vendor", "facility").
    pub kind: String,
    /// PathRef to the resource record.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "vendor", "asset-inventory", "artefact"])))]
    pub ref_path: PathRef,
    /// Whether this resource has a backup / redundancy.
    pub backup_available: bool,
    /// Free-form backup-arrangement narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_arrangement: Option<String>,
}

/// Business-continuity plan record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BusinessContinuityPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the business process this plan covers.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["process-map"])))]
    pub business_process: PathRef,
    pub criticality: ProcessCriticality,
    /// MTPD — Maximum Tolerable Period of Disruption (hours).
    pub mtpd_hours: i32,
    /// RTO — Recovery Time Objective (hours; must be ≤ MTPD).
    pub rto_hours: i32,
    /// MBCO — Minimum Business Continuity Objective narrative.
    pub mbco: String,
    /// Primary owner (PathRef into people).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Crisis management team contacts.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub crisis_team: Vec<PathRef>,
    /// Resource dependencies (from BIA).
    pub dependencies: Vec<ResourceDependency>,
    /// PathRef to the runbook executing the plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub runbook_ref: Option<PathRef>,
    /// Plan-test history.
    pub tests: Vec<BcpTest>,
    pub status: BcpStatus,
    pub effective_from: IsoDate,
    pub next_review_due: IsoDate,
    pub control_basis: String,
}

impl BusinessContinuityPlan {
    /// Whether RTO is consistent with MTPD invariant (RTO ≤ MTPD).
    pub fn rto_within_mtpd(&self) -> bool {
        self.rto_hours <= self.mtpd_hours
    }

    /// A test counts from its recorded day through its first anniversary,
    /// inclusive. A February 29 test counts through February 28 the next year.
    /// Future or invalid dates provide no evidence. Outcomes are separate.
    pub fn tested_within_12m(&self, today: &IsoDate) -> bool {
        self.tests
            .iter()
            .any(|test| crate::calendar::within_last_year(&test.conducted_on, today))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> BusinessContinuityPlan {
        BusinessContinuityPlan {
            id: PathRef("security/bcp/payroll".into()),
            entity: PathRef("entity/sample-entity".into()),
            business_process: PathRef("operations/processes/payroll".into()),
            criticality: ProcessCriticality::Critical,
            mtpd_hours: 72,
            rto_hours: 24,
            mbco: "Manual payroll calculation in spreadsheet + bank wire — covers 1 cycle".into(),
            owner: PathRef("people/team/people-ops".into()),
            crisis_team: vec![
                PathRef("people/team/cto".into()),
                PathRef("people/team/people-ops".into()),
            ],
            dependencies: vec![
                ResourceDependency {
                    kind: "vendor".into(),
                    ref_path: PathRef("vendors/payroll".into()),
                    backup_available: true,
                    backup_arrangement: Some("Manual fallback via spreadsheet + bank wire".into()),
                },
                ResourceDependency {
                    kind: "system".into(),
                    ref_path: PathRef("infra/postgres/test".into()),
                    backup_available: true,
                    backup_arrangement: Some("Replica in second AZ, daily snapshot".into()),
                },
            ],
            runbook_ref: Some(PathRef("operations/runbooks/payroll-failover".into())),
            tests: vec![BcpTest {
                kind: BcpTestKind::Tabletop,
                conducted_on: IsoDate("2026-03-01".into()),
                conducted_by: PathRef("people/team/people-ops".into()),
                objectives_met: true,
                findings: vec!["Bank-wire credentials access not documented".into()],
                report_ref: None,
            }],
            status: BcpStatus::Approved,
            effective_from: IsoDate("2026-01-01".into()),
            next_review_due: IsoDate("2027-01-01".into()),
            control_basis: "ISO 22301:2019 Cl. 8.2 + 8.4; NIS2 Art. 21(2)(c); SOC 2 CC9.1".into(),
        }
    }

    #[test]
    fn criticality_orderable() {
        assert!(ProcessCriticality::MissionCritical > ProcessCriticality::Critical);
        assert!(ProcessCriticality::Critical > ProcessCriticality::Material);
    }

    #[test]
    fn rto_within_mtpd_true() {
        let p = sample_plan();
        assert!(p.rto_within_mtpd());
    }

    #[test]
    fn rto_within_mtpd_false_when_swapped() {
        let mut p = sample_plan();
        p.rto_hours = 96; // exceeds 72h MTPD
        assert!(!p.rto_within_mtpd());
    }

    #[test]
    fn tested_within_12m_true() {
        let p = sample_plan();
        assert!(p.tested_within_12m(&IsoDate("2026-08-01".into())));
    }

    #[test]
    fn tested_within_12m_false_when_stale() {
        let p = sample_plan();
        assert!(!p.tested_within_12m(&IsoDate("2028-05-01".into())));
    }

    #[test]
    fn only_observed_tests_count_through_the_first_anniversary() {
        let mut p = sample_plan();
        p.tests[0].conducted_on = IsoDate("2027-03-01".into());
        assert!(!p.tested_within_12m(&IsoDate("2027-02-28".into())));
        assert!(p.tested_within_12m(&IsoDate("2027-03-01".into())));
        assert!(p.tested_within_12m(&IsoDate("2028-03-01".into())));
        assert!(!p.tested_within_12m(&IsoDate("2028-03-02".into())));
        p.tests[0].conducted_on = IsoDate("2028-02-29".into());
        assert!(p.tested_within_12m(&IsoDate("2029-02-28".into())));
        assert!(!p.tested_within_12m(&IsoDate("2029-03-01".into())));
        assert!(!p.tested_within_12m(&IsoDate("2029-02-29".into())));
        p.tests[0].conducted_on = IsoDate("2029-02-29".into());
        assert!(!p.tested_within_12m(&IsoDate("2029-03-01".into())));
    }
}
