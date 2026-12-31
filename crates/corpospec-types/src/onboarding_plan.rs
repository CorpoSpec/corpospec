//! Onboarding plan template + per-person execution
//!
//! Captures the "first-90-days" programme that DE TVöD §3, ISO 30414
//! §5 (onboarding metric), and GDPR Art. 88 + §26 BDSG (employment
//! data-processing transparency) all reference. The template is
//! entity-wide; the execution is per-person and tracks completion.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Onboarding-task category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OnboardingCategory {
    /// Statutory / compliance (e.g. GDPR awareness, anti-harassment).
    Compliance,
    /// Identity, access, equipment.
    AccessSetup,
    /// HR documentation, payroll setup, A1 / tax-class election.
    AdminPaperwork,
    /// Welcome / culture / values introductions.
    Cultural,
    /// Role-specific training.
    RoleSpecific,
    /// Manager 1:1 / introductions.
    Relationships,
    /// 30/60/90-day milestone reviews.
    Milestone,
    Other,
}

/// Task lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OnboardingTaskStatus {
    NotStarted,
    InProgress,
    Completed,
    Skipped,
    Blocked,
}

/// Template task (rule).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OnboardingTaskTemplate {
    pub key: String,
    pub title: String,
    pub category: OnboardingCategory,
    /// PathRef to the role-default owner (e.g. people-team, hiring
    /// manager).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub default_owner: PathRef,
    /// Day offset from start date (0 = day 1).
    pub due_offset_days: i32,
    /// Whether the task is mandatory.
    pub mandatory: bool,
    /// Free-form description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Entity-wide onboarding template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OnboardingPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    /// PathRefs to roles this template applies to (empty ⇒ entity-wide).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub applies_to_roles: Vec<PathRef>,
    pub tasks: Vec<OnboardingTaskTemplate>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
}

/// Per-person executed task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OnboardingTaskExecution {
    pub key: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub due_date: IsoDate,
    pub status: OnboardingTaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<IsoDate>,
    /// PathRef to supporting evidence (signed acknowledgement, training
    /// completion certificate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// How the funded position was filled. A direct appointment is explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HiringRoute {
    Requisition,
    Direct,
}

/// A funded appointment and its onboarding record. The linked contract
/// identifies the person, start day and role. A signed offer, a funded
/// position and completion of mandatory tasks are separate assertions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct WorkforceEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub route: HiringRoute,
    /// Required for the requisition route. Omit for a direct appointment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["job-requisition"])))]
    pub requisition: Option<PathRef>,
    /// One-based position within this requisition. Use 1 for a direct hire.
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub seat: u32,
    pub approved_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approved_by: PathRef,
    /// Seat funding authorization in the private evidence register. Never a pay statement.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub funding_ref: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["employment-contract"])))]
    pub contract: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["work-assignment"])))]
    pub assignment: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["onboarding-plan"])))]
    pub plan: PathRef,
    /// Unrecorded mandatory tasks remain outstanding. Completion requires
    /// a date and a separate private evidence pointer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<OnboardingTaskExecution>,
    pub pii_class: PiiClass,
}

/// Per-person onboarding execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OnboardingExecution {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["onboarding-plan"])))]
    pub plan: PathRef,
    pub start_date: IsoDate,
    pub tasks: Vec<OnboardingTaskExecution>,
    pub pii_class: PiiClass,
}

impl OnboardingExecution {
    /// Mandatory completion ratio (0.0-1.0) — `None` if the plan has
    /// no mandatory tasks.
    pub fn mandatory_completion_ratio(&self, plan: &OnboardingPlan) -> Option<f64> {
        let mandatory_keys: Vec<&str> = plan
            .tasks
            .iter()
            .filter(|t| t.mandatory)
            .map(|t| t.key.as_str())
            .collect();
        if mandatory_keys.is_empty() {
            return None;
        }
        let mut done = 0_i32;
        for k in &mandatory_keys {
            if self.tasks.iter().any(|et| {
                et.key.as_str() == *k && matches!(et.status, OnboardingTaskStatus::Completed)
            }) {
                done += 1;
            }
        }
        Some(done as f64 / mandatory_keys.len() as f64)
    }

    /// Whether all mandatory tasks are completed.
    pub fn all_mandatory_complete(&self, plan: &OnboardingPlan) -> bool {
        self.mandatory_completion_ratio(plan)
            .map(|r| (r - 1.0).abs() < f64::EPSILON)
            .unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> OnboardingPlan {
        OnboardingPlan {
            id: PathRef("people/onboarding/plans/default".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Default onboarding (DE GmbH)".into(),
            applies_to_roles: vec![],
            tasks: vec![
                OnboardingTaskTemplate {
                    key: "data-safety".into(),
                    title: "Data safety workshop".into(),
                    category: OnboardingCategory::Compliance,
                    default_owner: PathRef("people/team/people-ops".into()),
                    due_offset_days: 7,
                    mandatory: true,
                    description: None,
                },
                OnboardingTaskTemplate {
                    key: "laptop-issued".into(),
                    title: "Laptop & access provisioned".into(),
                    category: OnboardingCategory::AccessSetup,
                    default_owner: PathRef("people/team/it-ops".into()),
                    due_offset_days: 0,
                    mandatory: true,
                    description: None,
                },
                OnboardingTaskTemplate {
                    key: "welcome-coffee".into(),
                    title: "Welcome coffee with team".into(),
                    category: OnboardingCategory::Cultural,
                    default_owner: PathRef("people/team/cto".into()),
                    due_offset_days: 1,
                    mandatory: false,
                    description: None,
                },
            ],
            effective_from: IsoDate("2026-01-01".into()),
            effective_to: None,
        }
    }

    fn sample_execution() -> OnboardingExecution {
        OnboardingExecution {
            id: PathRef("people/onboarding/executions/member".into()),
            person: PathRef("people/team/member".into()),
            plan: PathRef("people/onboarding/plans/default".into()),
            start_date: IsoDate("2026-05-01".into()),
            tasks: vec![
                OnboardingTaskExecution {
                    key: "data-safety".into(),
                    owner: PathRef("people/team/people-ops".into()),
                    due_date: IsoDate("2026-05-08".into()),
                    status: OnboardingTaskStatus::Completed,
                    completed_at: Some(IsoDate("2026-05-04".into())),
                    evidence_ref: Some(PathRef("legal/training/member-gdpr-2026".into())),
                    notes: None,
                },
                OnboardingTaskExecution {
                    key: "laptop-issued".into(),
                    owner: PathRef("people/team/it-ops".into()),
                    due_date: IsoDate("2026-05-01".into()),
                    status: OnboardingTaskStatus::Completed,
                    completed_at: Some(IsoDate("2026-05-01".into())),
                    evidence_ref: None,
                    notes: None,
                },
            ],
            pii_class: PiiClass::SpecialCategory,
        }
    }

    #[test]
    fn mandatory_complete_when_all_mandatory_done() {
        let p = sample_plan();
        let e = sample_execution();
        let ratio = e.mandatory_completion_ratio(&p).unwrap();
        assert!((ratio - 1.0).abs() < f64::EPSILON);
        assert!(e.all_mandatory_complete(&p));
    }

    #[test]
    fn mandatory_incomplete_when_one_missing() {
        let p = sample_plan();
        let mut e = sample_execution();
        // Drop the laptop task → mandatory ratio = 1/2.
        e.tasks.remove(1);
        let ratio = e.mandatory_completion_ratio(&p).unwrap();
        assert!((ratio - 0.5).abs() < f64::EPSILON);
        assert!(!e.all_mandatory_complete(&p));
    }

    #[test]
    fn mandatory_ratio_none_when_no_mandatory_tasks() {
        let mut p = sample_plan();
        for t in &mut p.tasks {
            t.mandatory = false;
        }
        let e = sample_execution();
        assert!(e.mandatory_completion_ratio(&p).is_none());
        assert!(e.all_mandatory_complete(&p));
    }
}
