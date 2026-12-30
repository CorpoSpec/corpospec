//! Audit evidence
//!
//! Captures the evidence artefacts that prove a control is operating
//! during an audit period. SOC 2 Type II (12-month observation
//! window) and ISO 27001:2022 (3-year certification with annual
//! surveillance) both require evidence collected throughout the
//! window — not snapshots at a single point in time. PCI DSS v4.0
//! Cl. 12.4.2 requires annual evidence reviews.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Audit kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AuditKind {
    /// SOC 2 Type I.
    Soc2Type1,
    /// SOC 2 Type II.
    Soc2Type2,
    /// SOC 1 Type II.
    Soc1Type2,
    /// ISO 27001 certification (3-year cycle).
    Iso27001Certification,
    /// ISO 27001 surveillance (annual within cycle).
    Iso27001Surveillance,
    /// ISO 27701 (PIMS extension).
    Iso27701,
    /// ISO 22301 (BCMS).
    Iso22301,
    /// PCI DSS Assessment.
    PciDss,
    /// HIPAA assessment.
    Hipaa,
    /// GDPR audit (DPA / DPO commissioned).
    Gdpr,
    /// Internal audit (no external auditor).
    InternalAudit,
}

/// Evidence collection kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    /// Screenshot of a system state.
    Screenshot,
    /// System log export (audit trail).
    LogExport,
    /// Config snapshot (IaC, system config).
    ConfigSnapshot,
    /// Policy / procedure document.
    PolicyDocument,
    /// Signed acknowledgement (employee training, NDA).
    SignedAcknowledgement,
    /// Walkthrough notes (auditor observation).
    Walkthrough,
    /// Interview transcript / notes.
    Interview,
    /// Sample test output (re-performance).
    TestSample,
    /// Vendor attestation (SOC 2 of sub-processor).
    VendorAttestation,
    /// Risk assessment artefact.
    RiskAssessment,
    /// Continuous-monitoring metric export.
    MonitoringExport,
}

/// Evidence review status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EvidenceReviewStatus {
    Pending,
    /// Reviewed by internal control owner.
    InternallyReviewed,
    /// Auditor reviewed and accepted.
    AuditorAccepted,
    /// Auditor requested follow-up.
    AuditorFollowUp,
    /// Rejected.
    Rejected,
}

/// One audit-evidence record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AuditEvidence {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Audit cycle this evidence belongs to (e.g. SOC 2 2026 Type II).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub audit_id: PathRef,
    pub audit_kind: AuditKind,
    /// PathRef to the security control proved.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-control"])))]
    pub control: PathRef,
    pub kind: EvidenceKind,
    /// PathRef to the artefact (PDF, ZIP, screenshot).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: PathRef,
    pub collected_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub collected_by: PathRef,
    /// Validity window — evidence is fresh between these dates.
    pub valid_from: IsoDate,
    pub valid_to: IsoDate,
    pub review_status: EvidenceReviewStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "vendor"])))]
    pub reviewed_by: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_on: Option<IsoDate>,
    /// Auditor / reviewer notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer_notes: Option<String>,
    pub confidentiality: Confidentiality,
}

impl AuditEvidence {
    /// Whether evidence is currently within its validity window.
    pub fn is_fresh(&self, today: &IsoDate) -> bool {
        let t = today.0.as_str();
        t >= self.valid_from.0.as_str() && t <= self.valid_to.0.as_str()
    }

    /// Whether the evidence is auditor-accepted.
    pub fn accepted(&self) -> bool {
        matches!(self.review_status, EvidenceReviewStatus::AuditorAccepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_evidence() -> AuditEvidence {
        AuditEvidence {
            id: PathRef("security/audit_evidence/2026-ac1-mfa-config".into()),
            entity: PathRef("entity/sample-entity".into()),
            audit_id: PathRef("security/audits/soc2-type2-2026".into()),
            audit_kind: AuditKind::Soc2Type2,
            control: PathRef("security/controls/access-management".into()),
            kind: EvidenceKind::ConfigSnapshot,
            artefact_ref: PathRef("security/audit_evidence/artefacts/2026-ac1-mfa.json".into()),
            collected_on: IsoDate("2026-04-15".into()),
            collected_by: PathRef("people/team/security".into()),
            valid_from: IsoDate("2026-04-15".into()),
            valid_to: IsoDate("2026-05-15".into()),
            review_status: EvidenceReviewStatus::AuditorAccepted,
            reviewed_by: Some(PathRef("vendors/auditor/example-cpa".into())),
            reviewed_on: Some(IsoDate("2026-05-01".into())),
            reviewer_notes: Some("Snapshot demonstrates MFA enforced org-wide".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn is_fresh_within_window() {
        let e = sample_evidence();
        assert!(e.is_fresh(&IsoDate("2026-05-01".into())));
    }

    #[test]
    fn is_fresh_false_outside_window() {
        let e = sample_evidence();
        assert!(!e.is_fresh(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn accepted_true_when_auditor_accepted() {
        let e = sample_evidence();
        assert!(e.accepted());
    }
}
