//! Change-request record — SOC 2 CC8.1 change
//! management.
//!
//! Captures the formal Change Advisory Board (CAB) record for any
//! material change. ITIL 4 Change-enablement practice + ISO
//! 27001:2022 A.8.32 (change management). Three change classes per
//! ITIL: standard (pre-approved, low risk), normal (CAB-approved),
//! emergency (post-hoc approval). Captures the change rationale,
//! impact assessment, rollback plan, and post-implementation review.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Change class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeClass {
    /// Pre-approved (no CAB required).
    Standard,
    /// CAB-approved (normal change).
    Normal,
    /// Emergency (post-hoc approval).
    Emergency,
    /// Major (architectural — requires BDR).
    Major,
}

/// Change category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeCategory {
    /// Code deployment.
    CodeDeployment,
    /// Infrastructure change.
    Infrastructure,
    /// Configuration change.
    Configuration,
    /// Database schema migration.
    SchemaMigration,
    /// Access / permission change.
    Access,
    /// Security policy.
    SecurityPolicy,
    /// Vendor change.
    Vendor,
    /// Process change.
    Process,
    /// Documentation only.
    Documentation,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    /// Drafted, not yet submitted.
    Draft,
    /// Submitted, awaiting CAB review.
    Submitted,
    /// Approved.
    Approved,
    /// Rejected (with reason).
    Rejected,
    /// Implementation in progress.
    Implementing,
    /// Implemented, awaiting verification.
    Implemented,
    /// Verified — change applied successfully.
    Verified,
    /// Rolled back.
    RolledBack,
    /// Completed (with PIR).
    Completed,
}

/// Risk level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeRisk {
    Low,
    Medium,
    High,
    Critical,
}

/// Approval record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ChangeApproval {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approver: PathRef,
    /// Approver role (e.g. "engineering_manager", "cab_chair", "cto").
    pub role: String,
    #[cfg_attr(feature = "schema", schemars(with = "crate::common::EventTime"))]
    pub decision_at: IsoDate,
    /// Whether the approver approved.
    pub approved: bool,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Change-request record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ChangeRequest {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub class: ChangeClass,
    pub category: ChangeCategory,
    pub status: ChangeStatus,
    pub risk: ChangeRisk,
    pub title: String,
    pub description: String,
    pub justification: String,
    /// PathRef to the requestor.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub requestor: PathRef,
    /// PathRef to the implementer.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub implementer: PathRef,
    /// Systems affected.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub affected_systems: Vec<PathRef>,
    /// Impact-assessment narrative.
    pub impact_assessment: String,
    /// Rollback plan (PathRef to runbook).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub rollback_plan: Option<PathRef>,
    /// Approvals received.
    pub approvals: Vec<ChangeApproval>,
    /// Scheduled implementation window.
    #[cfg_attr(feature = "schema", schemars(with = "crate::common::EventTime"))]
    pub scheduled_for: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::common::EventTime>")
    )]
    pub implemented_at: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::common::EventTime>")
    )]
    pub verified_at: Option<IsoDate>,
    /// PathRef to the post-implementation review (PIR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["change-request"])))]
    pub pir_ref: Option<PathRef>,
    /// PathRef to incident triggered (for emergency changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident"])))]
    pub triggering_incident: Option<PathRef>,
    /// PathRef to the BDR (for Major class).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_ref: Option<PathRef>,
    pub created_at: IsoDate,
}

impl ChangeRequest {
    /// Whether all required approvals are present (≥1 approval with
    /// approved=true; specific role requirements caller-driven).
    pub fn has_approval(&self) -> bool {
        self.approvals.iter().any(|a| a.approved)
    }

    /// Whether Major changes have an associated BDR (governance
    /// invariant).
    pub fn major_has_bdr(&self) -> bool {
        !matches!(self.class, ChangeClass::Major) || self.bdr_ref.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_change() -> ChangeRequest {
        ChangeRequest {
            id: PathRef("operations/changes/cr-2026-05-002".into()),
            entity: PathRef("entity/sample-entity".into()),
            class: ChangeClass::Normal,
            category: ChangeCategory::SchemaMigration,
            status: ChangeStatus::Verified,
            risk: ChangeRisk::Medium,
            title: "Add composite index on tenants.organisation_id".into(),
            description:
                "Add composite index to address p99 latency regression observed on 2026-05-15."
                    .into(),
            justification: "Mitigates Sev-3 incident; expected to reduce p99 from 5s to <300ms."
                .into(),
            requestor: PathRef("people/team/sre".into()),
            implementer: PathRef("people/team/sre".into()),
            affected_systems: vec![PathRef("infra/postgres/test".into())],
            impact_assessment:
                "Brief lock during CREATE INDEX CONCURRENTLY; no user-facing downtime expected."
                    .into(),
            rollback_plan: Some(PathRef("operations/runbooks/postgres-drop-index".into())),
            approvals: vec![ChangeApproval {
                approver: PathRef("people/team/cto".into()),
                role: "cto".into(),
                decision_at: IsoDate("2026-05-16".into()),
                approved: true,
                note: None,
            }],
            scheduled_for: IsoDate("2026-05-17".into()),
            implemented_at: Some(IsoDate("2026-05-17".into())),
            verified_at: Some(IsoDate("2026-05-17".into())),
            pir_ref: Some(PathRef("operations/changes/cr-2026-05-002-pir".into())),
            triggering_incident: Some(PathRef(
                "operations/incidents/2026-05-005-api-degradation".into(),
            )),
            bdr_ref: None,
            created_at: IsoDate("2026-05-15".into()),
        }
    }

    #[test]
    fn has_approval_true() {
        let c = sample_change();
        assert!(c.has_approval());
    }

    #[test]
    fn major_has_bdr_invariant_holds_for_normal() {
        let c = sample_change();
        assert!(c.major_has_bdr());
    }

    #[test]
    fn major_without_bdr_fails_invariant() {
        let mut c = sample_change();
        c.class = ChangeClass::Major;
        c.bdr_ref = None;
        assert!(!c.major_has_bdr());
    }
}
