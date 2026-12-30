//! Customer-health snapshot
//!
//! Captures a customer-success health-score reading for a single
//! account at a point in time. Composite score blends usage,
//! engagement, sentiment, and renewal signals. Gainsight + ChurnZero
//! patterns. Drives churn-risk segmentation + proactive intervention.
//! GDPR Art. 5(1)(c) data-minimisation: this pillar stores aggregates,
//! not raw user-level telemetry.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Health band (traffic-light).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HealthBand {
    Red,
    Yellow,
    Green,
}

/// Renewal-likelihood category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RenewalLikelihood {
    Unlikely,
    AtRisk,
    Likely,
    Committed,
    /// Already renewed.
    Renewed,
}

/// Health component (one weighted dimension).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HealthComponent {
    /// Component key (e.g. "usage", "engagement", "sentiment",
    /// "support_load", "billing", "advocacy").
    pub key: String,
    /// Component score 0–100.
    pub score: f64,
    /// Weight in the composite (0.0-1.0).
    pub weight: f64,
    /// Trend over last 30 days (delta in score units).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend_30d: Option<f64>,
}

/// One open risk or signal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HealthSignal {
    pub label: String,
    pub band: HealthBand,
    /// Free-form narrative.
    pub note: String,
    /// PathRef to triggering record (incident, support ticket).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident"])))]
    pub source_ref: Option<PathRef>,
}

/// Customer-health snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CustomerHealth {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the customer.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: PathRef,
    pub captured_at: IsoDate,
    /// Composite score 0–100.
    pub composite_score: f64,
    pub band: HealthBand,
    pub components: Vec<HealthComponent>,
    pub renewal_likelihood: RenewalLikelihood,
    /// Renewal date.
    pub renewal_date: IsoDate,
    /// Days to renewal at capture.
    pub days_to_renewal: i32,
    /// Active risk signals.
    pub signals: Vec<HealthSignal>,
    /// PathRef to the customer-success owner.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub csm_owner: PathRef,
    /// Recommended action (free-form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_action: Option<String>,
    /// PathRefs to historical snapshots feeding the trend.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer-health"])))]
    pub trend_snapshots: Vec<PathRef>,
    pub pii_class: PiiClass,
}

impl CustomerHealth {
    /// Whether components' weights sum to 1.0 (within tolerance).
    pub fn weights_sum_to_one(&self) -> bool {
        let total: f64 = self.components.iter().map(|c| c.weight).sum();
        (total - 1.0).abs() < 1e-6
    }

    /// Whether the customer is at-risk (band Red OR renewal_unlikely).
    pub fn at_risk(&self) -> bool {
        matches!(self.band, HealthBand::Red)
            || matches!(
                self.renewal_likelihood,
                RenewalLikelihood::Unlikely | RenewalLikelihood::AtRisk
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_health() -> CustomerHealth {
        CustomerHealth {
            id: PathRef("market/customer_health/sample-2026-05".into()),
            customer: PathRef("market/customers/sample-gmbh".into()),
            captured_at: IsoDate("2026-05-15".into()),
            composite_score: 78.0,
            band: HealthBand::Green,
            components: vec![
                HealthComponent {
                    key: "usage".into(),
                    score: 82.0,
                    weight: 0.4,
                    trend_30d: Some(5.0),
                },
                HealthComponent {
                    key: "engagement".into(),
                    score: 75.0,
                    weight: 0.3,
                    trend_30d: Some(-2.0),
                },
                HealthComponent {
                    key: "sentiment".into(),
                    score: 80.0,
                    weight: 0.2,
                    trend_30d: Some(0.0),
                },
                HealthComponent {
                    key: "billing".into(),
                    score: 65.0,
                    weight: 0.1,
                    trend_30d: Some(0.0),
                },
            ],
            renewal_likelihood: RenewalLikelihood::Likely,
            renewal_date: IsoDate("2027-03-31".into()),
            days_to_renewal: 320,
            signals: vec![],
            csm_owner: PathRef("people/team/cs-manager".into()),
            recommended_action: Some("Schedule mid-cycle business review".into()),
            trend_snapshots: vec![],
            pii_class: PiiClass::Internal,
        }
    }

    #[test]
    fn band_orderable() {
        assert!(HealthBand::Green > HealthBand::Yellow);
        assert!(HealthBand::Yellow > HealthBand::Red);
    }

    #[test]
    fn renewal_likelihood_orderable() {
        assert!(RenewalLikelihood::Committed > RenewalLikelihood::AtRisk);
    }

    #[test]
    fn weights_sum_to_one_true() {
        let h = sample_health();
        assert!(h.weights_sum_to_one());
    }

    #[test]
    fn weights_break_when_tampered() {
        let mut h = sample_health();
        h.components[0].weight = 0.5;
        assert!(!h.weights_sum_to_one());
    }

    #[test]
    fn at_risk_false_for_green_likely() {
        let h = sample_health();
        assert!(!h.at_risk());
    }

    #[test]
    fn at_risk_true_when_red() {
        let mut h = sample_health();
        h.band = HealthBand::Red;
        assert!(h.at_risk());
    }

    #[test]
    fn at_risk_true_when_renewal_unlikely() {
        let mut h = sample_health();
        h.renewal_likelihood = RenewalLikelihood::Unlikely;
        assert!(h.at_risk());
    }
}
