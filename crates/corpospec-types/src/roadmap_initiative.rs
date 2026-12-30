//! Roadmap initiatives link objectives, decisions and planned delivery.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Initiative category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InitiativeCategory {
    /// Product capability.
    Product,
    /// Go-to-market / commercial.
    GoToMarket,
    /// Operational efficiency.
    Operations,
    /// Governance / risk / compliance.
    Governance,
    /// Hiring + team-building.
    Hiring,
    /// Infrastructure / platform.
    Platform,
    /// Brand / marketing.
    Brand,
    /// Research / discovery.
    Research,
    /// Customer success.
    CustomerSuccess,
    /// M&A / partnership.
    Corporate,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InitiativeStatus {
    /// Proposed but not yet ratified.
    Proposed,
    /// Ratified + committed (board / leadership approved).
    Committed,
    /// Active execution.
    InProgress,
    /// On hold / paused.
    OnHold,
    /// Completed (success).
    Completed,
    /// Cancelled (no longer pursuing).
    Cancelled,
    /// Spun off into a separate body of work.
    SpunOff,
}

/// Milestone status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MilestoneStatus {
    Planned,
    InProgress,
    Achieved,
    Missed,
    Cancelled,
    /// Pushed to a later date.
    Rescheduled,
}

/// One milestone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InitiativeMilestone {
    pub id: String,
    pub label: String,
    /// Target completion date.
    pub target_date: IsoDate,
    /// Actual completion (if Achieved / Missed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_date: Option<IsoDate>,
    pub status: MilestoneStatus,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRef to evidence of completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
}

/// Strategic initiative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RoadmapInitiative {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub category: InitiativeCategory,
    pub status: InitiativeStatus,
    pub name: String,
    /// One-sentence objective.
    pub objective: String,
    /// Longer narrative description.
    pub description: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Single-threaded leader (DRI / TPM).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub dri: Option<PathRef>,
    /// PathRef to the BDR that ratified the initiative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub ratifying_bdr: Option<PathRef>,
    /// PathRefs to associated OKR objectives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["okr"])))]
    pub okr_refs: Vec<PathRef>,
    pub start_date: IsoDate,
    pub target_end_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_end_date: Option<IsoDate>,
    pub milestones: Vec<InitiativeMilestone>,
    /// Budget allocated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_amount: Option<f64>,
    /// Actual spend to date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_spend: Option<f64>,
    /// Dependencies (PathRefs to other initiatives / vendors).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["roadmap-initiative", "vendor"])))]
    pub dependencies: Vec<PathRef>,
    /// PathRefs to risks (risk_register.rs) raised by this initiative.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["risk-register"])))]
    pub linked_risks: Vec<PathRef>,
    pub confidentiality: Confidentiality,
}

impl RoadmapInitiative {
    /// Milestone completion ratio.
    pub fn milestone_completion_ratio(&self) -> Option<f64> {
        if self.milestones.is_empty() {
            return None;
        }
        let done = self
            .milestones
            .iter()
            .filter(|m| matches!(m.status, MilestoneStatus::Achieved))
            .count();
        Some(done as f64 / self.milestones.len() as f64)
    }

    /// Whether budget is exceeded.
    pub fn over_budget(&self) -> Option<bool> {
        match (self.budget_amount, self.actual_spend) {
            (Some(b), Some(a)) => Some(a > b),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_initiative() -> RoadmapInitiative {
        RoadmapInitiative {
            id: PathRef("governance/initiatives/sample-release".into()),
            entity: PathRef("entity/sample-entity".into()),
            category: InitiativeCategory::Product,
            status: InitiativeStatus::InProgress,
            name: "Annual product update".into(),
            objective: "Publish the annual product catalog".into(),
            description: "Review product labels and prepare the print edition.".into(),
            owner: PathRef("people/team/member".into()),
            dri: Some(PathRef("people/team/member".into())),
            ratifying_bdr: Some(PathRef("governance/decisions/0001-sample".into())),
            okr_refs: vec![PathRef("metrics/okrs/2026-q2-sample-release".into())],
            start_date: IsoDate("2026-04-01".into()),
            target_end_date: IsoDate("2026-08-31".into()),
            actual_end_date: None,
            milestones: vec![
                InitiativeMilestone {
                    id: "m1".into(),
                    label: "Label review complete".into(),
                    target_date: IsoDate("2026-05-15".into()),
                    actual_date: Some(IsoDate("2026-05-12".into())),
                    status: MilestoneStatus::Achieved,
                    owner: PathRef("people/team/member".into()),
                    evidence_ref: Some(PathRef("governance/decisions/0001-sample".into())),
                },
                InitiativeMilestone {
                    id: "m2".into(),
                    label: "First edition printed".into(),
                    target_date: IsoDate("2026-07-01".into()),
                    actual_date: None,
                    status: MilestoneStatus::InProgress,
                    owner: PathRef("people/team/member".into()),
                    evidence_ref: None,
                },
            ],
            budget_currency: Some(IsoCurrency("EUR".into())),
            budget_amount: Some(0.0),
            actual_spend: Some(0.0),
            dependencies: vec![],
            linked_risks: vec![],
            confidentiality: Confidentiality::Internal,
        }
    }

    #[test]
    fn milestone_completion_ratio_50pct() {
        let i = sample_initiative();
        let r = i.milestone_completion_ratio().unwrap();
        assert!((r - 0.5).abs() < 1e-9);
    }

    #[test]
    fn over_budget_false_when_under() {
        let i = sample_initiative();
        // 0 == 0 → not over.
        assert_eq!(i.over_budget(), Some(false));
    }

    #[test]
    fn over_budget_true_when_over() {
        let mut i = sample_initiative();
        i.budget_amount = Some(100.0);
        i.actual_spend = Some(150.0);
        assert_eq!(i.over_budget(), Some(true));
    }
}
