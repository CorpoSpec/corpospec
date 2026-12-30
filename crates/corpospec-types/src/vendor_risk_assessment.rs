//! Vendor risk assessment (third-party risk management)
//!
//! Captures the periodic due-diligence outcome for each vendor. Tier
//! is assigned per ISO 27001:2022 A.5.19 (supplier relationships) +
//! NIST SP 800-161 (supply-chain risk management). Critical vendors
//! require annual reassessment; material vendors every 2 years; low
//! every 3 years. EU LkSG §5 (≥3000 FTE) + CSDDD (≥1000 FTE in 2027,
//! ≥500 in 2029) require structured supply-chain due-diligence on
//! human-rights + environmental dimensions.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Risk tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VendorRiskTier {
    Low,
    Material,
    Critical,
}

/// Assessment scope dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssessmentDimension {
    /// Governance + integrity (board, ownership transparency, AML).
    Governance,
    /// Information security (ISO 27001 / SOC 2).
    InformationSecurity,
    /// Privacy (GDPR Art. 28 / 30 / 32).
    Privacy,
    /// Financial soundness (audited financials, going-concern).
    Financial,
    /// Business continuity (BCP, DR).
    BusinessContinuity,
    /// Human rights (LkSG / CSDDD / UN Guiding Principles).
    HumanRights,
    /// Environmental (CSRD ESRS / GHG Protocol).
    Environmental,
    /// Trade compliance (sanctions, export control).
    TradeCompliance,
    /// Anti-bribery / anti-corruption (OECD Convention).
    AntiBribery,
}

/// Finding severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Observation,
    Low,
    Medium,
    High,
    Critical,
}

/// Assessment outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssessmentOutcome {
    /// Vendor cleared without conditions.
    Approved,
    /// Approved subject to remediation.
    ApprovedConditional,
    /// Rejected (do not engage).
    Rejected,
    /// In progress.
    Pending,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssessmentStatus {
    Initial,
    Annual,
    /// Triggered by an event (incident, news, ownership change).
    Triggered,
    Closed,
}

/// One assessment finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AssessmentFinding {
    pub dimension: AssessmentDimension,
    pub severity: FindingSeverity,
    pub description: String,
    pub remediation_required: String,
    pub due_date: IsoDate,
    /// PathRef to the remediation tracker / ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub tracker_ref: Option<PathRef>,
    pub closed: bool,
}

/// Vendor risk-assessment record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VendorRiskAssessment {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub vendor: PathRef,
    pub tier: VendorRiskTier,
    pub dimensions_assessed: Vec<AssessmentDimension>,
    pub findings: Vec<AssessmentFinding>,
    pub outcome: AssessmentOutcome,
    pub status: AssessmentStatus,
    pub assessed_at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub assessed_by: PathRef,
    pub due_for_next_assessment: IsoDate,
    /// PathRef to the DDQ artefact + vendor's responses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub ddq_ref: Option<PathRef>,
    /// PathRefs to evidence artefacts (SOC 2 reports, ISO certificates).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_refs: Vec<PathRef>,
    pub confidentiality: Confidentiality,
}

impl VendorRiskAssessment {
    /// Maximum-severity open finding.
    pub fn max_open_severity(&self) -> Option<FindingSeverity> {
        self.findings
            .iter()
            .filter(|f| !f.closed)
            .map(|f| f.severity)
            .max()
    }

    /// Whether any open finding requires escalation (≥ High).
    pub fn requires_escalation(&self) -> bool {
        self.max_open_severity()
            .map(|s| s >= FindingSeverity::High)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_assessment() -> VendorRiskAssessment {
        VendorRiskAssessment {
            id: PathRef("vendors/risk_assessments/provider-a-2026".into()),
            vendor: PathRef("vendors/provider-a".into()),
            tier: VendorRiskTier::Critical,
            dimensions_assessed: vec![
                AssessmentDimension::InformationSecurity,
                AssessmentDimension::Privacy,
                AssessmentDimension::Financial,
                AssessmentDimension::BusinessContinuity,
            ],
            findings: vec![AssessmentFinding {
                dimension: AssessmentDimension::Privacy,
                severity: FindingSeverity::Low,
                description: "Sub-processor list page not directly indexed; required to subscribe for change notification".into(),
                remediation_required: "Request a list of subcontractors".into(),
                due_date: IsoDate("2026-07-01".into()),
                tracker_ref: None,
                closed: true,
            }],
            outcome: AssessmentOutcome::Approved,
            status: AssessmentStatus::Annual,
            assessed_at: IsoDate("2026-04-01".into()),
            assessed_by: PathRef("people/team/dpo".into()),
            due_for_next_assessment: IsoDate("2027-04-01".into()),
            ddq_ref: Some(PathRef("vendors/ddq/provider-a-2026.pdf".into())),
            evidence_refs: vec![PathRef("vendors/evidence/provider-a-soc2-2026.pdf".into())],
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn tier_orderable() {
        assert!(VendorRiskTier::Critical > VendorRiskTier::Material);
        assert!(VendorRiskTier::Material > VendorRiskTier::Low);
    }

    #[test]
    fn severity_orderable() {
        assert!(FindingSeverity::Critical > FindingSeverity::High);
    }

    #[test]
    fn max_open_severity_none_when_all_closed() {
        let a = sample_assessment();
        assert!(a.max_open_severity().is_none());
    }

    #[test]
    fn requires_escalation_true_for_high() {
        let mut a = sample_assessment();
        a.findings.push(AssessmentFinding {
            dimension: AssessmentDimension::InformationSecurity,
            severity: FindingSeverity::High,
            description: "MFA not enforced on admin console".into(),
            remediation_required: "Enforce MFA org-wide".into(),
            due_date: IsoDate("2026-08-01".into()),
            tracker_ref: None,
            closed: false,
        });
        assert!(a.requires_escalation());
    }
}
