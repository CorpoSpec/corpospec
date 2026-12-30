//! Financial scenario
//!
//! Captures forward-looking forecast scenarios: base, upside,
//! downside, stress. Each scenario contains driver assumptions and
//! per-period output lines. Used by board / IR for scenario planning,
//! by treasury for runway management, by FP&A for what-if analysis.
//! IAS 36 (impairment), IAS 37 (provisions), and IFRS 13 (fair value)
//! all rely on multi-scenario inputs.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Scenario kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScenarioKind {
    /// Most-likely / baseline plan.
    Base,
    /// Bull / upside / best-case.
    Upside,
    /// Bear / downside / worst-case.
    Downside,
    /// Stress test (regulatory or self-imposed).
    Stress,
    /// Reverse stress test — what failure-mode is needed to wipe out
    /// equity / runway.
    ReverseStress,
    /// No-growth (steady-state at current MRR).
    NoGrowth,
    /// Hyper-growth.
    HyperGrowth,
    /// Pivot scenario (different business model).
    Pivot,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScenarioStatus {
    Draft,
    UnderReview,
    Approved,
    /// Locked — used for the board-approved plan.
    Locked,
    Superseded,
}

/// One driver assumption.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DriverAssumption {
    /// Key (e.g. "monthly_new_logos", "logo_churn_pct", "fx_eur_usd").
    pub key: String,
    pub description: String,
    /// Value over the forecast horizon (single number for constant,
    /// or trailing/leading time series in `time_series`).
    pub value: f64,
    /// Unit (e.g. "logos/month", "pct", "rate").
    pub unit: String,
    /// Optional period-indexed series; index 0 = first forecast
    /// period.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub time_series: Vec<f64>,
}

/// One forecast period line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ForecastLine {
    /// Line label (e.g. "MRR", "Total OPEX", "Net cash burn").
    pub key: String,
    /// Per-period values; index 0 = first forecast period.
    pub values: Vec<f64>,
}

/// Financial scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Scenario {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: ScenarioKind,
    pub status: ScenarioStatus,
    pub name: String,
    pub description: String,
    pub currency: IsoCurrency,
    pub period_start: IsoDate,
    /// Period cadence (e.g. "monthly", "quarterly", "annual").
    pub period_cadence: String,
    /// Number of forecast periods.
    pub period_count: i32,
    pub drivers: Vec<DriverAssumption>,
    pub lines: Vec<ForecastLine>,
    /// Probability (subjective) — sum across all scenarios should = 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probability: Option<f64>,
    /// Runway in months at scenario end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runway_months_at_end: Option<f64>,
    /// Ending cash position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending_cash: Option<f64>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    pub created_at: IsoDate,
    /// PathRef to the supporting model artefact (spreadsheet, Causal
    /// link, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["financial-model", "artefact"])))]
    pub model_ref: Option<PathRef>,
    pub confidentiality: Confidentiality,
}

impl Scenario {
    /// Whether all line series respect the declared `period_count`.
    pub fn lines_well_formed(&self) -> bool {
        self.lines
            .iter()
            .all(|l| l.values.len() as i32 == self.period_count)
    }

    /// Look up a line by key.
    pub fn line(&self, key: &str) -> Option<&ForecastLine> {
        self.lines.iter().find(|l| l.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_scenario() -> Scenario {
        Scenario {
            id: PathRef("financial/scenarios/2026-base".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: ScenarioKind::Base,
            status: ScenarioStatus::Approved,
            name: "2026 board-approved plan".into(),
            description: "Steady growth from current MRR base; no major hiring or marketing burst."
                .into(),
            currency: IsoCurrency("EUR".into()),
            period_start: IsoDate("2026-06-01".into()),
            period_cadence: "monthly".into(),
            period_count: 12,
            drivers: vec![DriverAssumption {
                key: "monthly_new_logos".into(),
                description: "Net new paying logos per month".into(),
                value: 2.0,
                unit: "logos/month".into(),
                time_series: vec![],
            }],
            lines: vec![
                ForecastLine {
                    key: "mrr".into(),
                    values: vec![
                        22_000.0, 23_200.0, 24_400.0, 25_600.0, 26_800.0, 28_000.0, 29_200.0,
                        30_400.0, 31_600.0, 32_800.0, 34_000.0, 35_200.0,
                    ],
                },
                ForecastLine {
                    key: "net_burn".into(),
                    values: vec![
                        -32_000.0, -32_500.0, -33_000.0, -33_500.0, -34_000.0, -34_500.0,
                        -35_000.0, -35_500.0, -36_000.0, -36_500.0, -37_000.0, -37_500.0,
                    ],
                },
            ],
            probability: Some(0.6),
            runway_months_at_end: Some(8.0),
            ending_cash: Some(180_000.0),
            owner: PathRef("people/team/cfo".into()),
            created_at: IsoDate("2026-05-15".into()),
            model_ref: Some(PathRef("financial/models/2026-board-plan.xlsx".into())),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn lines_well_formed_true() {
        let s = sample_scenario();
        assert!(s.lines_well_formed());
    }

    #[test]
    fn lines_break_when_count_mismatch() {
        let mut s = sample_scenario();
        s.lines[0].values.pop();
        assert!(!s.lines_well_formed());
    }

    #[test]
    fn line_lookup() {
        let s = sample_scenario();
        assert_eq!(s.line("mrr").unwrap().values[0], 22_000.0);
        assert!(s.line("missing").is_none());
    }
}
