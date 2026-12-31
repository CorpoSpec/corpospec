//! Recovery time and recovery point targets, standby strategy and tests
//! for one system. Evaluate the latest measured results separately from
//! the age of the evidence.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Standby strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StandbyStrategy {
    /// Active-active across regions.
    ActiveActive,
    /// Active-passive with automated failover.
    ActivePassiveAuto,
    /// Active-passive with manual failover.
    ActivePassiveManual,
    /// Warm standby (data current, capacity needs scale-up).
    WarmStandby,
    /// Cold standby (backups only).
    ColdStandby,
    /// Backup-only (no standby infrastructure).
    BackupOnly,
}

/// Backup cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BackupCadence {
    Continuous,
    EveryFifteenMinutes,
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

/// DR test outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DrTestOutcome {
    Passed,
    PassedWithObservations,
    Failed,
}

/// DR test record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DrTest {
    pub conducted_on: IsoDate,
    /// Measured RTO (hours) during the test.
    pub measured_rto_hours: f64,
    /// Measured RPO (minutes) during the test.
    pub measured_rpo_minutes: f64,
    pub outcome: DrTestOutcome,
    pub findings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub report_ref: Option<PathRef>,
}

/// Plan lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DrStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
}

/// Disaster-recovery plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DisasterRecoveryPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the system covered.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub system: PathRef,
    /// PathRef to the parent BCP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["business-continuity-plan"])))]
    pub bcp_ref: Option<PathRef>,
    /// Target RTO (hours).
    pub rto_target_hours: f64,
    /// Target RPO (minutes).
    pub rpo_target_minutes: f64,
    pub standby_strategy: StandbyStrategy,
    pub backup_cadence: BackupCadence,
    /// Standby site / region (e.g. "AWS eu-central-1" + "eu-west-1").
    pub standby_locations: Vec<String>,
    /// PathRef to failover runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub failover_runbook: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub tests: Vec<DrTest>,
    pub status: DrStatus,
    pub effective_from: IsoDate,
    pub next_review_due: IsoDate,
    pub control_basis: String,
}

impl DisasterRecoveryPlan {
    /// Whether the latest recorded test met both RTO and RPO targets.
    /// No test, an invalid date or conflicting results on the last day
    /// leave the outcome unknown. Input order cannot resolve a tie.
    pub fn latest_test_met_targets(&self) -> Option<bool> {
        let mut latest = i64::MIN;
        let mut result = None;
        for test in &self.tests {
            let day = crate::calendar::days_from_iso_date(&test.conducted_on.0)?;
            let met = test.measured_rto_hours <= self.rto_target_hours
                && test.measured_rpo_minutes <= self.rpo_target_minutes;
            if day > latest {
                latest = day;
                result = Some(met);
            } else if day == latest && result != Some(met) {
                result = None;
            }
        }
        result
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

    fn sample_plan() -> DisasterRecoveryPlan {
        DisasterRecoveryPlan {
            id: PathRef("security/dr/postgres-prod".into()),
            entity: PathRef("entity/sample-entity".into()),
            system: PathRef("infra/postgres/test".into()),
            bcp_ref: Some(PathRef("security/bcp/payroll".into())),
            rto_target_hours: 4.0,
            rpo_target_minutes: 15.0,
            standby_strategy: StandbyStrategy::ActivePassiveAuto,
            backup_cadence: BackupCadence::EveryFifteenMinutes,
            standby_locations: vec!["Primary region".into(), "Secondary region".into()],
            failover_runbook: Some(PathRef("operations/runbooks/database-recovery".into())),
            owner: PathRef("people/team/sre".into()),
            tests: vec![DrTest {
                conducted_on: IsoDate("2026-04-01".into()),
                measured_rto_hours: 2.5,
                measured_rpo_minutes: 8.0,
                outcome: DrTestOutcome::PassedWithObservations,
                findings: vec!["DNS TTL too long — reduce from 300s to 60s".into()],
                report_ref: Some(PathRef("security/dr/tests/2026-04-postgres.pdf".into())),
            }],
            status: DrStatus::Approved,
            effective_from: IsoDate("2026-01-01".into()),
            next_review_due: IsoDate("2027-04-01".into()),
            control_basis: "ISO 27031 Cl. 7.4; NIST SP 800-34 Rev. 1; SOC 2 A1.2".into(),
        }
    }

    #[test]
    fn latest_test_met_targets_true() {
        let p = sample_plan();
        assert_eq!(p.latest_test_met_targets(), Some(true));
    }

    #[test]
    fn latest_test_misses_targets_when_over() {
        let mut p = sample_plan();
        p.tests[0].measured_rto_hours = 6.0; // exceeds 4h target
        assert_eq!(p.latest_test_met_targets(), Some(false));
    }

    #[test]
    fn tested_within_12m_true() {
        let p = sample_plan();
        assert!(p.tested_within_12m(&IsoDate("2026-08-01".into())));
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

    #[test]
    fn ambiguous_latest_test_cannot_clear_recovery_targets() {
        let mut plan = sample_plan();
        let mut missed = plan.tests[0].clone();
        missed.measured_rpo_minutes = plan.rpo_target_minutes + 1.0;
        plan.tests.push(missed);
        assert_eq!(plan.latest_test_met_targets(), None);
        plan.tests.reverse();
        assert_eq!(plan.latest_test_met_targets(), None);
        plan.tests[0].conducted_on = IsoDate("2026-03-31".into());
        assert_eq!(plan.latest_test_met_targets(), Some(true));
        plan.tests[0].conducted_on = IsoDate("2026-03-32".into());
        assert_eq!(plan.latest_test_met_targets(), None);
    }
}
