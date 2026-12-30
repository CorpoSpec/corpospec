//! A/B experiment record
//!
//! Distinct from `feature_flag.rs` (which gates feature delivery).
//! This pillar captures the *experiment design*: hypothesis,
//! variants, primary + guardrail metrics, target sample size, lift
//! detected, decision. Aligned with the Microsoft / Booking.com /
//! Statsig experimentation conventions: pre-registered, primary-
//! metric driven, power-analysed sample sizing, guardrail-protected.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ExperimentStatus {
    /// Designed but not started.
    Designed,
    /// Pre-registered (hypothesis + analysis plan committed).
    PreRegistered,
    /// In flight — collecting data.
    Running,
    /// Stopped early (e.g. clear win / clear loss / guardrail breach).
    StoppedEarly,
    /// Concluded at scheduled end.
    Concluded,
    /// Analysed.
    Analysed,
    /// Decision made + shipped (or rolled back).
    Decided,
    /// Archived.
    Archived,
}

/// Decision outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ExperimentDecision {
    /// Ship the treatment variant.
    ShipTreatment,
    /// Ship the control (i.e. abandon the treatment).
    ShipControl,
    /// Inconclusive — keep control, may re-run.
    Inconclusive,
    /// Negative — treatment is harmful, roll back immediately.
    NegativeShipControl,
    /// Pending decision.
    Pending,
}

/// Metric direction (improvement criterion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ExperimentMetricDirection {
    /// Higher = better.
    Increase,
    /// Lower = better.
    Decrease,
    /// Just track (guardrail — should not move).
    Track,
}

/// One experiment variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ExperimentVariant {
    /// Variant key (e.g. "control", "treatment_a", "treatment_b").
    pub key: String,
    pub description: String,
    /// Allocation pct (sum across variants = 100).
    pub allocation_pct: f64,
}

/// One metric attached to the experiment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ExperimentMetric {
    /// KPI / metric key (typically a kpi_definition.key).
    pub key: String,
    /// Whether this is the *primary* (decision-driving) metric.
    pub primary: bool,
    /// Whether this is a guardrail (must not regress).
    pub guardrail: bool,
    pub direction: ExperimentMetricDirection,
    /// Minimum-detectable-effect (pct) — input to power analysis.
    pub minimum_detectable_effect_pct: f64,
    /// Observed lift (None until concluded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_lift_pct: Option<f64>,
    /// P-value of observed lift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_value: Option<f64>,
    /// 95% CI lower bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_lower_pct: Option<f64>,
    /// 95% CI upper bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_upper_pct: Option<f64>,
}

/// A/B experiment record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AbExperiment {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub status: ExperimentStatus,
    pub name: String,
    /// One-sentence hypothesis ("If we do X, then Y will move by Z").
    pub hypothesis: String,
    /// Detailed analysis plan (pre-registered).
    pub analysis_plan: String,
    pub variants: Vec<ExperimentVariant>,
    pub metrics: Vec<ExperimentMetric>,
    /// Target sample size per variant (from power analysis).
    pub target_sample_size_per_variant: i64,
    /// Observed sample size per variant at end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_sample_size_per_variant: Option<i64>,
    /// Statistical-significance threshold (α).
    pub alpha: f64,
    /// Statistical-power threshold (1−β).
    pub power: f64,
    /// PathRef to the feature flag implementing the variants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["feature-flag"])))]
    pub feature_flag_ref: Option<PathRef>,
    pub start_date: IsoDate,
    pub end_date: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub decision: ExperimentDecision,
    /// PathRef to the decision narrative (BDR / readout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub decision_ref: Option<PathRef>,
}

impl AbExperiment {
    /// Whether all variant allocations sum to 100%.
    pub fn allocations_sum_100(&self) -> bool {
        let total: f64 = self.variants.iter().map(|v| v.allocation_pct).sum();
        (total - 100.0).abs() < 0.01
    }

    /// Whether the experiment has exactly one primary metric (good
    /// design hygiene — Microsoft / Booking convention).
    pub fn has_single_primary_metric(&self) -> bool {
        self.metrics.iter().filter(|m| m.primary).count() == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_experiment() -> AbExperiment {
        AbExperiment {
            id: PathRef("product/experiments/2026-q3-onboarding-checklist".into()),
            entity: PathRef("entity/sample-entity".into()),
            status: ExperimentStatus::Concluded,
            name: "Onboarding checklist v2".into(),
            hypothesis: "Replacing freeform onboarding with a guided 5-step checklist increases week-1 activation rate by ≥10% with no change in NPS.".into(),
            analysis_plan: "Two-arm test, 50/50 split, primary metric = week-1 activation pct, guardrail = week-1 NPS. Sample sized for 10% MDE at α=0.05, power=0.80. Two-sided z-test.".into(),
            variants: vec![
                ExperimentVariant {
                    key: "control".into(),
                    description: "Existing freeform onboarding".into(),
                    allocation_pct: 50.0,
                },
                ExperimentVariant {
                    key: "treatment".into(),
                    description: "5-step guided checklist".into(),
                    allocation_pct: 50.0,
                },
            ],
            metrics: vec![
                ExperimentMetric {
                    key: "week1_activation_rate".into(),
                    primary: true,
                    guardrail: false,
                    direction: ExperimentMetricDirection::Increase,
                    minimum_detectable_effect_pct: 10.0,
                    observed_lift_pct: Some(14.2),
                    p_value: Some(0.012),
                    ci_lower_pct: Some(3.1),
                    ci_upper_pct: Some(25.3),
                },
                ExperimentMetric {
                    key: "week1_nps".into(),
                    primary: false,
                    guardrail: true,
                    direction: ExperimentMetricDirection::Track,
                    minimum_detectable_effect_pct: 5.0,
                    observed_lift_pct: Some(1.1),
                    p_value: Some(0.65),
                    ci_lower_pct: Some(-3.4),
                    ci_upper_pct: Some(5.6),
                },
            ],
            target_sample_size_per_variant: 800,
            observed_sample_size_per_variant: Some(842),
            alpha: 0.05,
            power: 0.80,
            feature_flag_ref: Some(PathRef("product/flags/onboarding-checklist-v2".into())),
            start_date: IsoDate("2026-06-01".into()),
            end_date: IsoDate("2026-07-15".into()),
            owner: PathRef("people/team/product".into()),
            decision: ExperimentDecision::ShipTreatment,
            decision_ref: Some(PathRef("governance/decisions/0001-sample".into())),
        }
    }

    #[test]
    fn allocations_sum_100_true() {
        let e = sample_experiment();
        assert!(e.allocations_sum_100());
    }

    #[test]
    fn allocations_break_when_tampered() {
        let mut e = sample_experiment();
        e.variants[0].allocation_pct = 40.0;
        assert!(!e.allocations_sum_100());
    }

    #[test]
    fn single_primary_metric_true() {
        let e = sample_experiment();
        assert!(e.has_single_primary_metric());
    }

    #[test]
    fn multiple_primary_breaks_design() {
        let mut e = sample_experiment();
        e.metrics[1].primary = true;
        assert!(!e.has_single_primary_metric());
    }
}
