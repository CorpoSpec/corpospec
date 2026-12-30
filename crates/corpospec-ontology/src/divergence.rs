use crate::simulation::MonthlyProjection;
use serde::{Deserialize, Serialize};

/// Configurable thresholds for divergence detection.
#[derive(Debug, Clone)]
pub struct DivergenceThresholds {
    /// MRR/ARR divergence threshold (e.g., 0.15 = 15%).
    pub revenue_pct: f64,
    /// Burn rate divergence threshold.
    pub burn_rate_pct: f64,
    /// Minimum runway months before triggering urgent flag.
    pub runway_months_min: f64,
    /// Headcount cost divergence threshold.
    pub headcount_cost_pct: f64,
}

impl Default for DivergenceThresholds {
    fn default() -> Self {
        Self {
            revenue_pct: 0.15,
            burn_rate_pct: 0.10,
            runway_months_min: 6.0,
            headcount_cost_pct: 0.20,
        }
    }
}

/// A detected divergence between projected and actual values.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Divergence {
    pub metric: String,
    pub projected: f64,
    pub actual: f64,
    pub deviation_pct: f64,
    pub severity: DivergenceSeverity,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum DivergenceSeverity {
    Critical,
    Important,
    Informational,
}

/// Report of all detected divergences.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DivergenceReport {
    pub divergences: Vec<Divergence>,
    pub has_critical: bool,
    pub has_important: bool,
}

/// Compares projected values against actual values and flags divergences.
pub struct DivergenceDetector;

impl DivergenceDetector {
    /// Compare a projection against actual values for a specific month.
    pub fn compare(
        projected: &MonthlyProjection,
        actual_revenue: f64,
        actual_expenses: f64,
        actual_headcount: u32,
        runway_months: f64,
        thresholds: &DivergenceThresholds,
    ) -> DivergenceReport {
        let mut divergences = Vec::new();

        // Revenue divergence
        if projected.revenue > 0.0 {
            let rev_deviation = (actual_revenue - projected.revenue) / projected.revenue;
            if rev_deviation.abs() > thresholds.revenue_pct {
                divergences.push(Divergence {
                    metric: "revenue".to_string(),
                    projected: projected.revenue,
                    actual: actual_revenue,
                    deviation_pct: rev_deviation * 100.0,
                    severity: if rev_deviation < -thresholds.revenue_pct {
                        DivergenceSeverity::Critical
                    } else {
                        DivergenceSeverity::Important
                    },
                    description: format!(
                        "Revenue {:.1}% {} projection ({:.0} vs projected {:.0})",
                        rev_deviation.abs() * 100.0,
                        if rev_deviation < 0.0 {
                            "below"
                        } else {
                            "above"
                        },
                        actual_revenue,
                        projected.revenue,
                    ),
                });
            }
        }

        // Burn rate divergence
        if projected.expenses > 0.0 {
            let burn_deviation = (actual_expenses - projected.expenses) / projected.expenses;
            if burn_deviation.abs() > thresholds.burn_rate_pct {
                divergences.push(Divergence {
                    metric: "burn_rate".to_string(),
                    projected: projected.expenses,
                    actual: actual_expenses,
                    deviation_pct: burn_deviation * 100.0,
                    severity: if burn_deviation > thresholds.burn_rate_pct {
                        DivergenceSeverity::Important
                    } else {
                        DivergenceSeverity::Informational
                    },
                    description: format!(
                        "Burn rate {:.1}% {} projection ({:.0} vs projected {:.0})",
                        burn_deviation.abs() * 100.0,
                        if burn_deviation > 0.0 {
                            "above"
                        } else {
                            "below"
                        },
                        actual_expenses,
                        projected.expenses,
                    ),
                });
            }
        }

        // Runway check
        if runway_months < thresholds.runway_months_min {
            divergences.push(Divergence {
                metric: "runway".to_string(),
                projected: thresholds.runway_months_min,
                actual: runway_months,
                deviation_pct: 0.0,
                severity: DivergenceSeverity::Critical,
                description: format!(
                    "Runway at {:.1} months, below {:.0}-month minimum threshold",
                    runway_months, thresholds.runway_months_min,
                ),
            });
        }

        // Headcount cost divergence
        if projected.headcount > 0 {
            let hc_deviation =
                (actual_headcount as f64 - projected.headcount as f64) / projected.headcount as f64;
            if hc_deviation.abs() > thresholds.headcount_cost_pct {
                divergences.push(Divergence {
                    metric: "headcount".to_string(),
                    projected: projected.headcount as f64,
                    actual: actual_headcount as f64,
                    deviation_pct: hc_deviation * 100.0,
                    severity: DivergenceSeverity::Important,
                    description: format!(
                        "Headcount {:.1}% {} projection ({} vs projected {})",
                        hc_deviation.abs() * 100.0,
                        if hc_deviation > 0.0 { "above" } else { "below" },
                        actual_headcount,
                        projected.headcount,
                    ),
                });
            }
        }

        let has_critical = divergences
            .iter()
            .any(|d| d.severity == DivergenceSeverity::Critical);
        let has_important = divergences
            .iter()
            .any(|d| d.severity == DivergenceSeverity::Important);

        DivergenceReport {
            divergences,
            has_critical,
            has_important,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_projection(revenue: f64, expenses: f64, headcount: u32) -> MonthlyProjection {
        MonthlyProjection {
            month: 0,
            revenue,
            expenses,
            net_income: revenue - expenses,
            cash_position: 100_000.0,
            headcount,
            burn_rate: expenses - revenue,
            cumulative_revenue: revenue,
            cumulative_expenses: expenses,
        }
    }

    #[test]
    fn no_divergence_when_within_thresholds() {
        let projected = make_projection(10_000.0, 8_000.0, 5);
        let thresholds = DivergenceThresholds::default();

        let report =
            DivergenceDetector::compare(&projected, 9_500.0, 8_200.0, 5, 12.0, &thresholds);
        assert!(report.divergences.is_empty());
    }

    #[test]
    fn revenue_below_threshold_triggers_critical() {
        let projected = make_projection(10_000.0, 8_000.0, 5);
        let thresholds = DivergenceThresholds::default();

        let report =
            DivergenceDetector::compare(&projected, 8_000.0, 8_000.0, 5, 12.0, &thresholds);
        assert!(report.has_critical);
        assert!(report.divergences.iter().any(|d| d.metric == "revenue"));
    }

    #[test]
    fn low_runway_triggers_critical() {
        let projected = make_projection(0.0, 5_000.0, 1);
        let thresholds = DivergenceThresholds::default();

        let report = DivergenceDetector::compare(&projected, 0.0, 5_000.0, 1, 4.5, &thresholds);
        assert!(report.has_critical);
        assert!(report.divergences.iter().any(|d| d.metric == "runway"));
    }

    #[test]
    fn headcount_divergence_detected() {
        let projected = make_projection(10_000.0, 8_000.0, 5);
        let thresholds = DivergenceThresholds::default();

        let report =
            DivergenceDetector::compare(&projected, 10_000.0, 8_000.0, 7, 12.0, &thresholds);
        assert!(report.has_important);
        assert!(report.divergences.iter().any(|d| d.metric == "headcount"));
    }

    #[test]
    fn zero_projected_revenue_skips_revenue_check() {
        // When projected revenue is zero, revenue divergence is not checked
        // (division by zero guard)
        let projected = make_projection(0.0, 5_000.0, 2);
        let thresholds = DivergenceThresholds::default();

        let report =
            DivergenceDetector::compare(&projected, 1_000.0, 5_000.0, 2, 12.0, &thresholds);
        assert!(!report.divergences.iter().any(|d| d.metric == "revenue"));
    }

    #[test]
    fn burn_rate_below_projection_is_informational() {
        let projected = make_projection(10_000.0, 10_000.0, 5);
        let thresholds = DivergenceThresholds::default();

        // Actual expenses 20% below projected
        let report =
            DivergenceDetector::compare(&projected, 10_000.0, 8_000.0, 5, 12.0, &thresholds);
        assert!(report.divergences.iter().any(|d| {
            d.metric == "burn_rate" && d.severity == DivergenceSeverity::Informational
        }));
    }

    #[test]
    fn revenue_above_projection_is_important() {
        let projected = make_projection(10_000.0, 8_000.0, 5);
        let thresholds = DivergenceThresholds::default();

        // Actual revenue 20% above projected
        let report =
            DivergenceDetector::compare(&projected, 12_000.0, 8_000.0, 5, 12.0, &thresholds);
        assert!(
            report
                .divergences
                .iter()
                .any(|d| { d.metric == "revenue" && d.severity == DivergenceSeverity::Important })
        );
    }
}
