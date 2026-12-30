//! Standard Operating Procedure
//!
//! An SOP is the authoritative how-to for a recurring business
//! process. ISO 9001:2015 Cl. 4.4 (process approach) + ISO 27001:2022
//! A.5.37 (documented operating procedures) require SOPs for in-scope
//! operations. SOC 2 CC1.5 / CC1.6 (commitment + accountability for
//! competencies) maps onto the responsibility-assignment model below.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// SOP category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SopCategory {
    /// Information security / access control.
    InformationSecurity,
    /// Financial close / accounting.
    Financial,
    /// Hiring / onboarding / termination.
    HumanResources,
    /// Customer onboarding / service.
    CustomerOps,
    /// Engineering release / change-management.
    EngineeringRelease,
    /// Procurement / vendor onboarding.
    Procurement,
    /// Legal / contracts.
    Legal,
    /// Data-subject-rights operations.
    Privacy,
    /// Incident response / postmortem.
    IncidentResponse,
    /// Business-continuity / disaster recovery.
    BusinessContinuity,
    /// Quality assurance / product.
    Quality,
    Other,
}

/// RACI role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RaciRole {
    /// Responsible — does the work.
    Responsible,
    /// Accountable — owns the outcome (single per task).
    Accountable,
    /// Consulted.
    Consulted,
    /// Informed.
    Informed,
}

/// One RACI assignment for a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RaciAssignment {
    /// PathRef to the role (people/roles/) — not the individual person.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: PathRef,
    pub raci: RaciRole,
}

/// One SOP step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SopStep {
    /// Step ordinal.
    pub ordinal: i32,
    pub action: String,
    /// Expected output / acceptance criterion.
    pub acceptance_criterion: String,
    pub assignments: Vec<RaciAssignment>,
    /// Maximum time the step should take (ISO 8601 duration).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_duration: Option<String>,
    /// PathRef to tooling / template artefacts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub tool_refs: Vec<PathRef>,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SopStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
}

/// SOP record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StandardOperatingProcedure {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub category: SopCategory,
    pub name: String,
    /// Versioned (e.g. "1.2.0").
    pub version: Semver,
    pub objective: String,
    /// Trigger conditions ("when does this SOP run?").
    pub triggers: Vec<String>,
    /// Pre-conditions / inputs.
    pub preconditions: Vec<String>,
    /// Steps (strictly ascending ordinals).
    pub steps: Vec<SopStep>,
    /// Post-conditions / outputs.
    pub postconditions: Vec<String>,
    /// Control basis citations (ISO clause, SOC criterion).
    pub control_basis: String,
    /// PathRef to the process owner (single accountable).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRef to the doc artefact (Notion, wiki, PDF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: Option<PathRef>,
    pub status: SopStatus,
    pub effective_from: IsoDate,
    /// Review cadence (e.g. "P12M" — annual).
    pub review_cadence: String,
    pub next_review_due: IsoDate,
}

impl StandardOperatingProcedure {
    /// Whether step ordinals are strictly ascending.
    pub fn steps_strictly_ascending(&self) -> bool {
        self.steps.windows(2).all(|w| w[0].ordinal < w[1].ordinal)
    }

    /// Whether every step has a single Accountable.
    pub fn each_step_has_single_accountable(&self) -> bool {
        self.steps.iter().all(|s| {
            s.assignments
                .iter()
                .filter(|a| matches!(a.raci, RaciRole::Accountable))
                .count()
                == 1
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sop() -> StandardOperatingProcedure {
        StandardOperatingProcedure {
            id: PathRef("operations/sops/review-supplier".into()),
            entity: PathRef("entity/sample-entity".into()),
            category: SopCategory::Procurement,
            name: "Review a supplier".into(),
            version: Semver("1.0.0".into()),
            objective: "Add a new third-party vendor while satisfying TPRM, GDPR Art. 28 + Art. 30 obligations.".into(),
            triggers: vec!["A team asks to purchase a service.".into()],
            preconditions: vec![
                "List the intended uses of the service.".into(),
                "The request has an owner.".into(),
            ],
            steps: vec![
                SopStep {
                    ordinal: 1,
                    action: "Collect current certifications".into(),
                    acceptance_criterion: "The reviewer records a risk score.".into(),
                    assignments: vec![
                        RaciAssignment {
                            role: PathRef("people/roles/auditor".into()),
                            raci: RaciRole::Accountable,
                        },
                        RaciAssignment {
                            role: PathRef("people/roles/request-owner".into()),
                            raci: RaciRole::Responsible,
                        },
                    ],
                    sla_duration: Some("P5D".into()),
                    tool_refs: vec![],
                },
                SopStep {
                    ordinal: 2,
                    action: "Confirm contract terms".into(),
                    acceptance_criterion: "Signed DPA stored; ROPA entry created; sub-processor list updated.".into(),
                    assignments: vec![
                        RaciAssignment {
                            role: PathRef("people/roles/privacy".into()),
                            raci: RaciRole::Accountable,
                        },
                        RaciAssignment {
                            role: PathRef("people/roles/reviewer".into()),
                            raci: RaciRole::Responsible,
                        },
                    ],
                    sla_duration: Some("P10D".into()),
                    tool_refs: vec![],
                },
            ],
            postconditions: vec![
                "The directory lists the supplier.".into(),
                "Link supporting records to the review.".into(),
            ],
            control_basis: "ISO 27001:2022 A.5.19 + A.5.20; GDPR Art. 28; SOC 2 CC9.2".into(),
            owner: PathRef("people/team/dpo".into()),
            artefact_ref: Some(PathRef("operations/sops/review-supplier.md".into())),
            status: SopStatus::Approved,
            effective_from: IsoDate("2026-01-01".into()),
            review_cadence: "P12M".into(),
            next_review_due: IsoDate("2027-01-01".into()),
        }
    }

    #[test]
    fn steps_strictly_ascending() {
        let s = sample_sop();
        assert!(s.steps_strictly_ascending());
    }

    #[test]
    fn detects_non_ascending_steps() {
        let mut s = sample_sop();
        s.steps[1].ordinal = 1;
        assert!(!s.steps_strictly_ascending());
    }

    #[test]
    fn each_step_has_single_accountable() {
        let s = sample_sop();
        assert!(s.each_step_has_single_accountable());
    }

    #[test]
    fn detects_zero_accountables_per_step() {
        let mut s = sample_sop();
        s.steps[0]
            .assignments
            .retain(|a| !matches!(a.raci, RaciRole::Accountable));
        assert!(!s.each_step_has_single_accountable());
    }
}
