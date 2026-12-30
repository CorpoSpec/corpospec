use crate::error::OntologyError;
use serde::{Deserialize, Serialize};

/// Confidence level for runway and profitability calculations.
/// Confidence depends on the completeness of the input data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum DataConfidence {
    /// All required financial data present and non-default.
    High,
    /// Some data present but incomplete.
    Medium,
    /// Minimal or default data only.
    Low,
}

/// Input for runway projection.
#[derive(Debug, Clone)]
pub struct RunwayProjection {
    /// Current cash position.
    pub cash_position: f64,
    /// Current monthly burn rate (expenses - revenue).
    pub monthly_burn: f64,
    /// Monthly burn rate trend (positive = increasing burn).
    pub burn_trend: f64,
    /// Current monthly revenue.
    pub revenue: f64,
    /// Monthly revenue growth rate.
    pub revenue_growth_rate: f64,
}

/// Result of a runway calculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RunwayResult {
    /// Runway in months at current burn rate (static calculation).
    pub months_at_current_burn: f64,
    /// Runway in months accounting for trends (dynamic calculation).
    pub months_with_trends: f64,
    /// Projected cash position 3 months from now.
    pub cash_in_3_months: f64,
    /// Projected cash position 6 months from now.
    pub cash_in_6_months: f64,
    /// Projected cash position 12 months from now.
    pub cash_in_12_months: f64,
    /// Whether the company is projected to reach profitability.
    /// Requires positive revenue above expenses.
    pub reaches_profitability: bool,
    /// Month at which profitability is reached (if applicable).
    pub profitability_month: Option<usize>,
    /// Confidence level based on data completeness.
    pub confidence: DataConfidence,
    /// Explanatory note when data is insufficient or result needs context.
    pub note: Option<String>,
}

impl RunwayProjection {
    /// Calculate runway projection.
    ///
    /// Deterministic: same inputs always produce same outputs.
    pub fn calculate(&self) -> Result<RunwayResult, OntologyError> {
        // Determine confidence based on data quality
        let confidence = self.assess_confidence();

        // zero burn AND zero revenue is not profitability.
        // Profitability requires actual revenue exceeding actual expenses.
        if self.monthly_burn <= 0.0 && self.revenue <= 0.0 {
            return Ok(RunwayResult {
                months_at_current_burn: f64::INFINITY,
                months_with_trends: f64::INFINITY,
                cash_in_3_months: self.project_cash(3),
                cash_in_6_months: self.project_cash(6),
                cash_in_12_months: self.project_cash(12),
                reaches_profitability: false,
                profitability_month: None,
                confidence,
                note: Some("No burn and no revenue — cannot assess profitability".to_string()),
            });
        }

        if self.monthly_burn <= 0.0 && self.revenue > 0.0 {
            return Ok(RunwayResult {
                months_at_current_burn: f64::INFINITY,
                months_with_trends: f64::INFINITY,
                cash_in_3_months: self.project_cash(3),
                cash_in_6_months: self.project_cash(6),
                cash_in_12_months: self.project_cash(12),
                reaches_profitability: true,
                profitability_month: Some(0),
                confidence,
                note: None,
            });
        }

        let months_static = if self.monthly_burn > 0.0 {
            self.cash_position / self.monthly_burn
        } else {
            f64::INFINITY
        };

        // Dynamic calculation: simulate month by month with trends
        let mut cash = self.cash_position;
        let mut burn = self.monthly_burn;
        let mut revenue = self.revenue;
        let mut months_dynamic = 0.0;
        let mut reaches_profitability = false;
        let mut profitability_month = None;
        let mut cash_3: Option<f64> = None;
        let mut cash_6: Option<f64> = None;
        let mut cash_12: Option<f64> = None;

        for month in 0..120 {
            // Max 10 years
            let net = revenue - burn;
            cash += net;

            if month == 3 {
                cash_3 = Some(cash);
            }
            if month == 6 {
                cash_6 = Some(cash);
            }
            if month == 12 {
                cash_12 = Some(cash);
            }

            if cash <= 0.0 {
                // Interpolate fractional month. Guard against net == 0 (stagnant).
                if net.abs() > f64::EPSILON {
                    months_dynamic = month as f64 + (cash - net) / (-net);
                } else {
                    months_dynamic = month as f64;
                }
                break;
            }

            if net > 0.0 && profitability_month.is_none() {
                reaches_profitability = true;
                profitability_month = Some(month);
            }

            burn += self.burn_trend;
            if burn < 0.0 {
                burn = 0.0;
            }
            revenue *= 1.0 + self.revenue_growth_rate;

            if month == 119 {
                months_dynamic = f64::INFINITY;
            }
        }

        // For milestones not reached during simulation, use final cash value
        let cash_3 = cash_3.unwrap_or(cash);
        let cash_6 = cash_6.unwrap_or(cash);
        let cash_12 = cash_12.unwrap_or(cash);

        Ok(RunwayResult {
            months_at_current_burn: months_static,
            months_with_trends: months_dynamic,
            cash_in_3_months: cash_3,
            cash_in_6_months: cash_6,
            cash_in_12_months: cash_12,
            reaches_profitability,
            profitability_month,
            confidence,
            note: None,
        })
    }

    fn project_cash(&self, months: usize) -> f64 {
        let mut cash = self.cash_position;
        let mut burn = self.monthly_burn;
        let mut revenue = self.revenue;

        for _ in 0..months {
            cash += revenue - burn;
            burn += self.burn_trend;
            if burn < 0.0 {
                burn = 0.0;
            }
            revenue *= 1.0 + self.revenue_growth_rate;
        }

        cash
    }

    fn assess_confidence(&self) -> DataConfidence {
        if self.monthly_burn == 0.0 && self.revenue == 0.0 {
            DataConfidence::Low
        } else if self.monthly_burn > 0.0 && self.revenue > 0.0 {
            DataConfidence::High
        } else {
            DataConfidence::Medium
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_revenue_startup_runway() {
        let projection = RunwayProjection {
            cash_position: 10000.0,
            monthly_burn: 512.50,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();

        // $10K / $512.50 = ~19.5 months
        assert!((result.months_at_current_burn - 19.5).abs() < 0.1);
        assert!(!result.reaches_profitability);
        assert_eq!(result.confidence, DataConfidence::Medium);
    }

    #[test]
    fn growing_revenue_extends_runway() {
        let projection = RunwayProjection {
            cash_position: 10000.0,
            monthly_burn: 512.50,
            burn_trend: 0.0,
            revenue: 100.0,
            revenue_growth_rate: 0.15, // 15% MoM
        };

        let result = projection.calculate().unwrap();

        // Revenue should eventually overtake burn
        assert!(result.reaches_profitability);
        assert!(result.months_with_trends > result.months_at_current_burn);
        assert_eq!(result.confidence, DataConfidence::High);
    }

    #[test]
    fn already_profitable_infinite_runway() {
        let projection = RunwayProjection {
            cash_position: 100_000.0,
            monthly_burn: 0.0,
            burn_trend: 0.0,
            revenue: 10_000.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();

        assert!(result.months_at_current_burn.is_infinite());
        assert!(result.reaches_profitability);
        assert_eq!(result.profitability_month, Some(0));
        assert_eq!(result.confidence, DataConfidence::Medium);
    }

    #[test]
    fn increasing_burn_shortens_runway() {
        let base = RunwayProjection {
            cash_position: 100_000.0,
            monthly_burn: 5000.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let growing_burn = RunwayProjection {
            burn_trend: 500.0, // $500 more burn each month
            ..base.clone()
        };

        let result_base = base.calculate().unwrap();
        let result_growing = growing_burn.calculate().unwrap();

        assert!(result_growing.months_with_trends < result_base.months_with_trends);
    }

    #[test]
    fn zero_burn_zero_revenue_is_not_profitable() {
        let projection = RunwayProjection {
            cash_position: 10_000.0,
            monthly_burn: 0.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();

        // zero burn + zero revenue = NOT profitable
        assert!(!result.reaches_profitability);
        assert_eq!(result.profitability_month, None);
        assert_eq!(result.confidence, DataConfidence::Low);
        assert!(result.note.is_some());
    }

    #[test]
    fn confidence_high_when_both_burn_and_revenue() {
        let projection = RunwayProjection {
            cash_position: 100_000.0,
            monthly_burn: 5_000.0,
            burn_trend: 0.0,
            revenue: 3_000.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        assert_eq!(result.confidence, DataConfidence::High);
        assert!(result.note.is_none());
    }

    #[test]
    fn confidence_medium_when_burn_only() {
        let projection = RunwayProjection {
            cash_position: 100_000.0,
            monthly_burn: 5_000.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        assert_eq!(result.confidence, DataConfidence::Medium);
    }

    #[test]
    fn confidence_low_when_no_data() {
        let projection = RunwayProjection {
            cash_position: 10_000.0,
            monthly_burn: 0.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        assert_eq!(result.confidence, DataConfidence::Low);
    }

    #[test]
    fn note_present_when_no_burn_data() {
        let projection = RunwayProjection {
            cash_position: 10_000.0,
            monthly_burn: 0.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        assert!(result.note.is_some());
        assert!(result.note.unwrap().contains("cannot assess"));
    }

    #[test]
    fn cash_projections_use_final_cash_when_depleted_before_milestone() {
        let projection = RunwayProjection {
            cash_position: 5_000.0,
            monthly_burn: 5_000.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        // Cash runs out at month 0 ($5k + (0 - $5k) = $0)
        // cash_3/6/12 should use the final cash value (0.0), not starting cash
        assert!(result.months_at_current_burn <= 1.0);
        assert_eq!(result.cash_in_3_months, 0.0);
        assert_eq!(result.cash_in_6_months, 0.0);
        assert_eq!(result.cash_in_12_months, 0.0);
    }

    #[test]
    fn break_even_is_not_profitability() {
        // When revenue exactly equals burn, net is zero — not profitable
        let projection = RunwayProjection {
            cash_position: 1_000.0,
            monthly_burn: 5_000.0,
            burn_trend: 0.0,
            revenue: 5_000.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        // Net is zero, so cash never depletes
        assert!(result.months_with_trends.is_infinite());
        // Breaking even (net == 0) is NOT profitability
        assert!(!result.reaches_profitability);
    }
}
