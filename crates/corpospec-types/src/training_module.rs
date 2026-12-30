//! Training module + per-person completion
//!
//! Captures mandatory compliance training required by:
//!  - GDPR Art. 39(1)(b) — staff awareness (DPO duty).
//!  - ISO 27001:2022 A.6.3 — info-security awareness, education and
//!    training (annual minimum).
//!  - DE AGG §12 Abs. 2 — anti-discrimination training duty for
//!    employers.
//!  - DE LkSG §6 Abs. 4 — supply-chain due-diligence awareness.
//!  - US SOX §302 / §404 — control-environment training.
//!  - PCI DSS v4.0 §12.6 — security awareness for cardholder-data
//!    handlers.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Training category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrainingCategory {
    /// GDPR / data-protection awareness.
    DataProtection,
    /// ISO 27001 / PCI DSS / SOC 2 awareness.
    InformationSecurity,
    /// AGG / Title VII / Equality Act 2010.
    AntiDiscrimination,
    /// LkSG / CSDDD supply-chain awareness.
    SupplyChainDueDiligence,
    /// AML / GwG / FATF.
    AntiMoneyLaundering,
    /// Anti-bribery / OECD Anti-Bribery Convention.
    AntiBribery,
    SafetyAndHealth,
    SkillDevelopment,
    Onboarding,
    Leadership,
    Other,
}

/// Delivery mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMode {
    /// Self-paced e-learning.
    Elearning,
    /// Instructor-led, remote.
    LiveRemote,
    /// Instructor-led, in person.
    LiveOnsite,
    /// Reading-based, async.
    Reading,
    Hybrid,
}

/// Training-module record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TrainingModule {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub category: TrainingCategory,
    pub name: String,
    pub description: String,
    pub delivery_mode: DeliveryMode,
    /// Estimated duration in minutes.
    pub duration_minutes: i32,
    /// Whether this training is mandatory for some role / all.
    pub mandatory: bool,
    /// PathRefs to roles this module is mandatory for (empty ⇒ all).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub mandatory_for_roles: Vec<PathRef>,
    /// Re-certification cadence (months); None ⇒ one-time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recertification_months: Option<i32>,
    /// Statutory basis (e.g. "AGG § 12 Abs. 2", "ISO 27001:2022 A.6.3").
    pub statutory_basis: String,
    /// PathRefs to skills this module builds (skill_framework.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["skill"])))]
    pub builds_skills: Vec<PathRef>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
}

/// Completion-record status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrainingCompletionStatus {
    Assigned,
    Started,
    Completed,
    Expired,
    Waived,
}

/// Per-person training-completion record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TrainingCompletion {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["training-module"])))]
    pub module: PathRef,
    pub status: TrainingCompletionStatus,
    pub assigned_on: IsoDate,
    pub due_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_on: Option<IsoDate>,
    /// Score (0-100) for scored modules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_pct: Option<f64>,
    /// Date by which the certification expires (None ⇒ no expiry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_on: Option<IsoDate>,
    /// PathRef into the certificate PDF / digital badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub certificate_ref: Option<PathRef>,
    pub pii_class: PiiClass,
}

impl TrainingCompletion {
    /// Whether the completion is still valid (Completed + not expired).
    pub fn is_valid_at(&self, on: &IsoDate) -> bool {
        if self.status != TrainingCompletionStatus::Completed {
            return matches!(self.status, TrainingCompletionStatus::Waived);
        }
        match &self.expires_on {
            Some(e) => on.0.as_str() <= e.0.as_str(),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_valid_when_completed_and_within_expiry() {
        let c = TrainingCompletion {
            id: PathRef("people/training/completions/member".into()),
            person: PathRef("people/team/member".into()),
            module: PathRef("people/training/modules/gdpr".into()),
            status: TrainingCompletionStatus::Completed,
            assigned_on: IsoDate("2026-05-01".into()),
            due_date: IsoDate("2026-05-31".into()),
            completed_on: Some(IsoDate("2026-05-04".into())),
            score_pct: Some(96.0),
            expires_on: Some(IsoDate("2027-05-04".into())),
            certificate_ref: None,
            pii_class: PiiClass::Personal,
        };
        assert!(c.is_valid_at(&IsoDate("2026-12-01".into())));
        assert!(!c.is_valid_at(&IsoDate("2027-06-01".into())));
    }
}
