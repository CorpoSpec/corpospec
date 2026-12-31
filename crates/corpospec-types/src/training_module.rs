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

/// One private assignment or credential. A renewal has a new record and
/// receipt. Keep the prior record for reviews of work already performed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct TrainingCompletion {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["training-module"])))]
    pub module: PathRef,
    pub status: TrainingCompletionStatus,
    /// Also the start of a documented, time-limited waiver.
    pub assigned_on: IsoDate,
    pub due_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_on: Option<IsoDate>,
    /// Score (0-100) for scored modules.
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = 100)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_pct: Option<f64>,
    /// Last valid day, inclusive. The module cadence can shorten this
    /// interval. Omission does not override a refresher requirement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_on: Option<IsoDate>,
    /// Private pointer to one attendance line, certificate or waiver.
    /// Its presence does not authenticate the evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub certificate_ref: Option<PathRef>,
    pub pii_class: PiiClass,
}

impl TrainingCompletion {
    /// Was completion effective on this day according to this record?
    /// Waivers are distinct from training. This checks only the recorded
    /// interval. Employer, module cadence and evidence need a full review.
    pub fn is_valid_at(&self, on: &IsoDate) -> bool {
        use crate::security_incident::days_from_iso_date as day;
        let Some(completed) = &self.completed_on else {
            return false;
        };
        let (Some(assigned), Some(due), Some(done), Some(date)) = (
            day(&self.assigned_on.0),
            day(&self.due_date.0),
            day(&completed.0),
            day(&on.0),
        ) else {
            return false;
        };
        matches!(
            self.status,
            TrainingCompletionStatus::Completed | TrainingCompletionStatus::Expired
        ) && assigned <= due
            && assigned <= done
            && done <= date
            && match &self.expires_on {
                Some(e) => day(&e.0).is_some_and(|last| date <= last),
                None => self.status == TrainingCompletionStatus::Completed,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_valid_when_completed_and_within_expiry() {
        let c = TrainingCompletion {
            id: PathRef("people/training-completions/member".into()),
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
        assert!(!c.is_valid_at(&IsoDate("2026-05-03".into())));
        assert!(!c.is_valid_at(&IsoDate("2027-02-29".into())));
        assert!(c.is_valid_at(&IsoDate("2026-05-04".into())));
        assert!(c.is_valid_at(&IsoDate("2027-05-04".into())));

        let reviewed = IsoDate("2026-12-01".into());
        let mut late = c.clone();
        late.due_date = IsoDate("2026-05-02".into());
        assert!(late.is_valid_at(&reviewed));
        late.due_date = IsoDate("2026-04-30".into());
        assert!(!late.is_valid_at(&reviewed));
        let mut historical = c;
        historical.status = TrainingCompletionStatus::Expired;
        assert!(historical.is_valid_at(&reviewed));
        historical.completed_on = None;
        historical.status = TrainingCompletionStatus::Completed;
        assert!(!historical.is_valid_at(&reviewed));
        historical.status = TrainingCompletionStatus::Waived;
        assert!(!historical.is_valid_at(&reviewed));
        assert!(!historical.is_valid_at(&IsoDate("2027-06-01".into())));
    }
}
