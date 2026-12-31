//! GDPR Article 35 Data Protection Impact Assessment
//!
//! Art. 35(1) requires a DPIA when processing is "likely to result in
//! a high risk to the rights and freedoms of natural persons" — the
//! EDPB lists nine criteria (evaluation/scoring, ADM with significant
//! effect, systematic monitoring, special-category data, large scale,
//! data matching, vulnerable subjects, new tech/orgs, denial of
//! service/contract).
//!
//! Required content (Art. 35(7)):
//!  a. Systematic description of processing + purposes.
//!  b. Assessment of necessity + proportionality.
//!  c. Assessment of risks to data-subject rights/freedoms.
//!  d. Measures to address risks (safeguards, security measures).
//!
//! When residual risk is still high after mitigations, controller
//! MUST consult supervisory authority (Art. 36) before processing.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// DPIA trigger (EDPB 9-criteria + custom).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DpiaTrigger {
    /// Evaluation / scoring (profiling).
    EvaluationOrScoring,
    /// Automated decision-making with significant effect (Art. 22).
    AutomatedDecisionMaking,
    /// Systematic monitoring / public-area surveillance.
    SystematicMonitoring,
    /// Special-category data (Art. 9) or criminal data (Art. 10).
    SensitiveData,
    /// Large-scale processing.
    LargeScale,
    /// Data matching / combining of datasets.
    DatasetMatching,
    /// Data on vulnerable data subjects.
    VulnerableSubjects,
    /// Innovative use of new technology / organisational solutions.
    NovelTechnology,
    /// Processing that prevents data subjects from exercising right /
    /// using a service / contract.
    PreventsRightsExercise,
    /// Other (must include narrative).
    Other,
}

/// Risk severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RiskSeverity {
    Negligible,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// One identified risk + mitigations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IdentifiedRisk {
    pub description: String,
    /// Likelihood (qualitative).
    pub likelihood: RiskSeverity,
    /// Impact on data subjects (qualitative).
    pub impact: RiskSeverity,
    /// Inherent risk (pre-mitigation).
    pub inherent_risk: RiskSeverity,
    /// Residual risk (post-mitigation).
    pub residual_risk: RiskSeverity,
    /// Mitigation descriptions.
    pub mitigations: Vec<String>,
    /// PathRefs to controls / policies implementing mitigations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-control", "control", "policy-doc"])))]
    pub control_refs: Vec<PathRef>,
}

/// DPIA lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DpiaStatus {
    Draft,
    Review,
    /// DPO consulted + sign-off.
    DpoReviewed,
    /// Awaiting Art. 36 prior consultation.
    AuthorityConsultationPending,
    /// Supervisory authority responded.
    AuthorityConsulted,
    Approved,
    /// Re-assessment scheduled / in progress.
    UnderRevision,
    Withdrawn,
    Closed,
}

/// DPIA record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GdprDpia {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef into the underlying processing record (Art. 30).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub processing_record: PathRef,
    pub triggers: Vec<DpiaTrigger>,
    /// Systematic description of processing (Art. 35(7)(a)).
    pub processing_description: String,
    /// Necessity + proportionality assessment (Art. 35(7)(b)).
    pub necessity_proportionality: String,
    /// Risks to data subjects (Art. 35(7)(c)).
    pub identified_risks: Vec<IdentifiedRisk>,
    /// Stakeholder consultation outcome (data subjects, DPO, third
    /// parties).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakeholder_consultation: Option<String>,
    pub status: DpiaStatus,
    /// DPO sign-off (PathRef into DPO record).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub dpo_signoff: Option<PathRef>,
    pub dpo_signoff_date: Option<IsoDate>,
    /// Whether Art. 36 prior consultation was required.
    pub art36_required: bool,
    /// Supervisory authority response (if Art. 36 invoked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub authority_response_ref: Option<PathRef>,
    pub authority_response_date: Option<IsoDate>,
    pub created_at: IsoDate,
    pub last_reviewed: IsoDate,
    pub next_review_due: IsoDate,
}

impl GdprDpia {
    /// Maximum residual-risk severity across identified risks.
    pub fn max_residual_risk(&self) -> RiskSeverity {
        self.identified_risks
            .iter()
            .map(|r| r.residual_risk)
            .max()
            .unwrap_or(RiskSeverity::Negligible)
    }

    /// Whether Art. 36 prior consultation is mandatory based on residual
    /// risk (≥ High triggers consultation duty).
    pub fn should_invoke_art36(&self) -> bool {
        self.max_residual_risk() >= RiskSeverity::High
    }

    /// Evidence completeness under the assessment's own declared review path.
    pub fn is_complete(&self) -> bool {
        use crate::security_incident::days_from_iso_date;
        let day = |date: &IsoDate| days_from_iso_date(&date.0);
        let (Some(first), Some(last)) = (day(&self.created_at), day(&self.last_reviewed)) else {
            return false;
        };
        let documented = |reference: &Option<PathRef>, date: &Option<IsoDate>| {
            reference.as_ref().is_some_and(|r| !r.0.trim().is_empty())
                && date
                    .as_ref()
                    .and_then(day)
                    .is_some_and(|d| (first..=last).contains(&d))
        };
        let authority = self.art36_required
            || self.status == DpiaStatus::AuthorityConsulted
            || self.authority_response_ref.is_some()
            || self.authority_response_date.is_some();
        matches!(
            self.status,
            DpiaStatus::DpoReviewed
                | DpiaStatus::AuthorityConsulted
                | DpiaStatus::Approved
                | DpiaStatus::Closed
        ) && documented(&self.dpo_signoff, &self.dpo_signoff_date)
            && (!authority
                || documented(&self.authority_response_ref, &self.authority_response_date))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dpia() -> GdprDpia {
        GdprDpia {
            id: PathRef("legal/gdpr/dpia/minutes".into()),
            entity: PathRef("entity/sample-entity".into()),
            processing_record: PathRef("legal/gdpr/ropa/meetings".into()),
            triggers: vec![
                DpiaTrigger::AutomatedDecisionMaking,
                DpiaTrigger::SensitiveData,
                DpiaTrigger::NovelTechnology,
            ],
            processing_description:
                "Optional transcription of staff meetings for internal minutes.".into(),
            necessity_proportionality:
                "Short recordings support accurate minutes. Participants can opt out.".into(),
            identified_risks: vec![
                IdentifiedRisk {
                    description: "Unintended access to recordings".into(),
                    likelihood: RiskSeverity::Medium,
                    impact: RiskSeverity::High,
                    inherent_risk: RiskSeverity::High,
                    residual_risk: RiskSeverity::Low,
                    mitigations: vec![
                        "Delete the recording after review".into(),
                        "Encrypt the meeting archive".into(),
                        "Restrict access to meeting participants".into(),
                    ],
                    control_refs: vec![],
                },
                IdentifiedRisk {
                    description: "Incorrect attribution in the minutes".into(),
                    likelihood: RiskSeverity::Medium,
                    impact: RiskSeverity::Medium,
                    inherent_risk: RiskSeverity::Medium,
                    residual_risk: RiskSeverity::Low,
                    mitigations: vec!["Ask each participant to check the draft".into()],
                    control_refs: vec![],
                },
            ],
            stakeholder_consultation: Some("Staff reviewed the recording procedure.".into()),
            status: DpiaStatus::DpoReviewed,
            dpo_signoff: Some(PathRef("people/team/dpo".into())),
            dpo_signoff_date: Some(IsoDate("2026-05-01".into())),
            art36_required: false,
            authority_response_ref: None,
            authority_response_date: None,
            created_at: IsoDate("2026-04-15".into()),
            last_reviewed: IsoDate("2026-05-01".into()),
            next_review_due: IsoDate("2027-05-01".into()),
        }
    }

    #[test]
    fn severity_orderable() {
        assert!(RiskSeverity::High > RiskSeverity::Medium);
        assert!(RiskSeverity::VeryHigh > RiskSeverity::High);
    }

    #[test]
    fn max_residual_risk_returns_largest() {
        let d = sample_dpia();
        assert_eq!(d.max_residual_risk(), RiskSeverity::Low);
    }

    #[test]
    fn should_invoke_art36_when_high() {
        let mut d = sample_dpia();
        d.identified_risks[0].residual_risk = RiskSeverity::High;
        assert!(d.should_invoke_art36());
    }

    #[test]
    fn should_not_invoke_art36_when_low() {
        let d = sample_dpia();
        assert!(!d.should_invoke_art36());
    }

    #[test]
    fn is_complete_when_dpo_signed_and_no_art36() {
        let d = sample_dpia();
        assert!(d.is_complete());
    }

    #[test]
    fn is_incomplete_when_art36_required_but_missing() {
        let mut d = sample_dpia();
        d.art36_required = true;
        assert!(!d.is_complete());
        d.authority_response_ref = Some(PathRef("evidence/response".into()));
        assert!(!d.is_complete());
        d.authority_response_date = Some(d.last_reviewed.clone());
        assert!(d.is_complete());
        d.status = DpiaStatus::UnderRevision;
        assert!(!d.is_complete());
    }

    #[test]
    fn a_reviewer_alone_is_not_dated_sign_off() {
        let mut d = sample_dpia();
        d.dpo_signoff_date = None;
        assert!(!d.is_complete());
        d.dpo_signoff_date = Some(IsoDate("2025-03-25".into()));
        assert!(!d.is_complete());
    }
}
