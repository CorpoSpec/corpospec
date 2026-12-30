//! KPI definition
//!
//! Distinct from `metrics.rs` (metric value snapshots) and `okr.rs`
//! (period-bound objectives). A KPI is the *definition*: how it's
//! calculated, its targets, its thresholds, its data source, and its
//! linkage to OKRs / SLAs / regulatory disclosures. ISO 30414 (HR
//! metrics), IFRS S2 §29 (climate-related metrics), SaaS Capital +
//! Bessemer SaaS metrics, and ESRS topical disclosures all reference
//! KPI catalogues built on this pillar.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// KPI domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KpiDomain {
    /// Revenue / MRR / ARR / NRR / GRR / churn.
    Revenue,
    /// Customer success / engagement.
    Customer,
    /// Product usage / adoption.
    Product,
    /// Engineering velocity / quality.
    Engineering,
    /// People / workforce (ISO 30414).
    People,
    /// Marketing / pipeline.
    Marketing,
    /// Sales pipeline.
    Sales,
    /// Finance / unit economics.
    Finance,
    /// Operational performance / SLO.
    Operational,
    /// Risk / compliance.
    Risk,
    /// Sustainability (ESRS / IFRS S2).
    Sustainability,
}

/// Polarity — whether higher is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KpiPolarity {
    /// Higher is better (e.g. MRR, NRR).
    HigherIsBetter,
    /// Lower is better (e.g. churn, MTTR).
    LowerIsBetter,
    /// Target-band (e.g. headcount growth — not too fast, not too
    /// slow).
    TargetBand,
}

/// Reporting cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KpiCadence {
    Realtime,
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Annual,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KpiStatus {
    Proposed,
    Active,
    Deprecated,
    Retired,
}

/// Threshold bands (red / yellow / green).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KpiThresholds {
    /// Above this value (HigherIsBetter) = green; below = at least
    /// yellow.
    pub green_threshold: f64,
    /// Below this value (HigherIsBetter) = red.
    pub red_threshold: f64,
}

/// KPI definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KpiDefinition {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub domain: KpiDomain,
    pub status: KpiStatus,
    /// Stable key (snake_case).
    pub key: String,
    pub name: String,
    pub description: String,
    /// Formula or calculation narrative.
    pub formula: String,
    /// Unit (e.g. "EUR", "pct", "count", "days").
    pub unit: String,
    pub polarity: KpiPolarity,
    /// Reporting cadence.
    pub cadence: KpiCadence,
    pub target_value: f64,
    pub thresholds: KpiThresholds,
    /// PathRef to the underlying data source / query / dashboard.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["financial-model", "artefact"])))]
    pub data_source: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRefs to OKRs that consume this KPI.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["okr"])))]
    pub linked_okrs: Vec<PathRef>,
    /// PathRefs to SLAs that consume this KPI.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-level-agreement"])))]
    pub linked_slas: Vec<PathRef>,
    /// PathRefs to regulatory disclosures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["regulatory-filing"])))]
    pub regulatory_refs: Vec<PathRef>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
}

impl KpiDefinition {
    /// Health band for a given observed value, honouring polarity.
    pub fn health_band(&self, observed: f64) -> &'static str {
        match self.polarity {
            KpiPolarity::HigherIsBetter => {
                if observed >= self.thresholds.green_threshold {
                    "green"
                } else if observed >= self.thresholds.red_threshold {
                    "yellow"
                } else {
                    "red"
                }
            }
            KpiPolarity::LowerIsBetter => {
                if observed <= self.thresholds.green_threshold {
                    "green"
                } else if observed <= self.thresholds.red_threshold {
                    "yellow"
                } else {
                    "red"
                }
            }
            KpiPolarity::TargetBand => {
                let target = self.target_value;
                let green_radius = (self.thresholds.green_threshold - target).abs();
                let red_radius = (self.thresholds.red_threshold - target).abs();
                if (observed - target).abs() <= green_radius {
                    "green"
                } else if (observed - target).abs() <= red_radius {
                    "yellow"
                } else {
                    "red"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_kpi() -> KpiDefinition {
        KpiDefinition {
            id: PathRef("metrics/kpis/monthly-sales".into()),
            entity: PathRef("entity/sample-entity".into()),
            domain: KpiDomain::Revenue,
            status: KpiStatus::Active,
            key: "monthly_sales_ratio".into(),
            name: "Monthly Sales Ratio".into(),
            description: "Compare sales with the prior month.".into(),
            formula: "100 * sales / prior_month_sales".into(),
            unit: "pct".into(),
            polarity: KpiPolarity::HigherIsBetter,
            cadence: KpiCadence::Monthly,
            target_value: 110.0,
            thresholds: KpiThresholds {
                green_threshold: 105.0,
                red_threshold: 95.0,
            },
            data_source: PathRef("financials/model".into()),
            owner: PathRef("people/team/cs-manager".into()),
            linked_okrs: vec![],
            linked_slas: vec![],
            regulatory_refs: vec![],
            effective_from: IsoDate("2026-01-01".into()),
            effective_to: None,
        }
    }

    #[test]
    fn health_band_higher_is_better() {
        let k = sample_kpi();
        assert_eq!(k.health_band(108.0), "green");
        assert_eq!(k.health_band(100.0), "yellow");
        assert_eq!(k.health_band(90.0), "red");
    }

    #[test]
    fn health_band_lower_is_better() {
        let mut k = sample_kpi();
        k.polarity = KpiPolarity::LowerIsBetter;
        k.thresholds = KpiThresholds {
            green_threshold: 5.0,
            red_threshold: 15.0,
        };
        assert_eq!(k.health_band(3.0), "green");
        assert_eq!(k.health_band(10.0), "yellow");
        assert_eq!(k.health_band(20.0), "red");
    }
}
