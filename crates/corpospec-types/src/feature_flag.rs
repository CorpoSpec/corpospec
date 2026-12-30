//! Feature flags, rollout scope and ownership. Release flags have an expiry date.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Flag kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    /// Gate a new feature behind a flag during rollout.
    Release,
    /// A/B / multi-variate experiment.
    Experiment,
    /// Operational toggle (load shedding, circuit breaker).
    Ops,
    /// Permission / entitlement-gating (per plan tier).
    Permission,
    /// Kill switch (cut traffic / disable behaviour on incident).
    KillSwitch,
    /// Cohort-targeting (e.g. early-access programme).
    Cohort,
}

/// Flag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FlagState {
    /// Disabled — flag returns default value.
    Off,
    /// Fully on for everyone.
    On,
    /// Partial rollout via targeting rules.
    Partial,
    /// Flag removed from registry (kept for audit).
    Removed,
}

/// Targeting rule (free-form for portability).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TargetingRule {
    /// Rule label (e.g. "internal_tenants", "early_access_cohort").
    pub label: String,
    /// Match condition (free-form: vendor SDK specific syntax).
    pub condition: String,
    /// Whether matched entities receive the on-treatment.
    pub on_treatment: bool,
    /// Rollout pct for matched entities (0-100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollout_pct: Option<f64>,
}

/// One feature flag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureFlagRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Stable flag-key used in code (snake_case).
    pub key: String,
    pub kind: FlagKind,
    pub state: FlagState,
    pub description: String,
    /// PathRef to product / service.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "service-catalog-entry"])))]
    pub product: PathRef,
    /// Overall rollout pct (when state == Partial).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollout_pct: Option<f64>,
    pub targeting_rules: Vec<TargetingRule>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRef to the BDR / experiment design / runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "ab-experiment", "runbook"])))]
    pub decision_ref: Option<PathRef>,
    pub created_at: IsoDate,
    /// Date the flag should be removed (mandatory for Release +
    /// Experiment kinds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<IsoDate>,
    /// Max-age days before warning fires (governance hygiene).
    pub max_age_warning_days: i32,
    /// Vendor / platform (e.g. "growthbook", "launchdarkly",
    /// "statsig", "self-hosted").
    pub platform: String,
}

impl FeatureFlagRecord {
    /// Whether the flag has fossilised — past expiration with state
    /// still active.
    pub fn is_fossilised(&self, today: &IsoDate) -> bool {
        match &self.expires_at {
            Some(e) => {
                today.0.as_str() > e.0.as_str()
                    && matches!(self.state, FlagState::On | FlagState::Partial)
            }
            None => false,
        }
    }

    /// Whether the kind enforces an expiration date.
    pub fn requires_expiry(&self) -> bool {
        matches!(self.kind, FlagKind::Release | FlagKind::Experiment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_flag() -> FeatureFlagRecord {
        FeatureFlagRecord {
            id: PathRef("product/flags/audio-service-v2".into()),
            entity: PathRef("entity/sample-entity".into()),
            key: "voice_agent_v2_rollout".into(),
            kind: FlagKind::Release,
            state: FlagState::Partial,
            description: "Enable the new audio service for a pilot group.".into(),
            product: PathRef("product/audio-service".into()),
            rollout_pct: Some(20.0),
            targeting_rules: vec![TargetingRule {
                label: "internal_tenants".into(),
                condition: "tenant.kind == \"internal_tenant\"".into(),
                on_treatment: true,
                rollout_pct: Some(100.0),
            }],
            owner: PathRef("people/team/cto".into()),
            decision_ref: Some(PathRef("governance/decisions/0001-sample".into())),
            created_at: IsoDate("2026-05-01".into()),
            expires_at: Some(IsoDate("2026-09-01".into())),
            max_age_warning_days: 90,
            platform: "growthbook".into(),
        }
    }

    #[test]
    fn is_fossilised_false_before_expiry() {
        let f = sample_flag();
        assert!(!f.is_fossilised(&IsoDate("2026-07-01".into())));
    }

    #[test]
    fn is_fossilised_true_after_expiry_while_on() {
        let f = sample_flag();
        assert!(f.is_fossilised(&IsoDate("2026-10-01".into())));
    }

    #[test]
    fn is_not_fossilised_after_expiry_when_off() {
        let mut f = sample_flag();
        f.state = FlagState::Off;
        assert!(!f.is_fossilised(&IsoDate("2026-10-01".into())));
    }

    #[test]
    fn requires_expiry_for_release() {
        let f = sample_flag();
        assert!(f.requires_expiry());
    }

    #[test]
    fn requires_expiry_false_for_permission() {
        let mut f = sample_flag();
        f.kind = FlagKind::Permission;
        assert!(!f.requires_expiry());
    }
}
