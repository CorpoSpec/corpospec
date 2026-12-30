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
    /// Net monthly cash consumption. This already deducts current revenue.
    pub monthly_burn: f64,
    /// Monthly increase in spending, before changes in revenue.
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
        if ![
            self.cash_position,
            self.monthly_burn,
            self.burn_trend,
            self.revenue,
            self.revenue_growth_rate,
        ]
        .into_iter()
        .all(f64::is_finite)
            || self.cash_position < 0.
            || self.revenue < 0.
            || self.revenue_growth_rate < -1.
        {
            return Err(OntologyError::InvalidAssumption(
                "Check cash, rates and revenue.".into(),
            ));
        }
        let months_static = if self.monthly_burn > 0. {
            let ratio = self.cash_position / self.monthly_burn;
            if !ratio.is_finite() {
                return Err(OntologyError::Computation(
                    "Runway exceeds the numeric range.".into(),
                ));
            }
            ratio
        } else {
            f64::INFINITY
        };
        let flat = self.burn_trend == 0. && self.revenue_growth_rate == 0.;
        let mut dynamic = None;
        let mut cash = self.cash_position;
        let mut revenue = self.revenue;
        let mut profitability_month = None;
        let mut balances = [0.; 12];
        for month in 0..if flat { 12 } else { 120 } {
            // Net burn already includes current revenue. Only the change
            // in revenue affects the next period's net cash flow.
            let net = (revenue - self.revenue) - self.monthly_burn - self.burn_trend * month as f64;
            let closing = cash + net;
            if !closing.is_finite() {
                return Err(OntologyError::Computation(
                    "Projected cash is out of range.".into(),
                ));
            }
            if dynamic.is_none() {
                if net < 0. && closing <= 0. {
                    dynamic = Some(month as f64 + cash / (-net));
                }
                if net > 0. && profitability_month.is_none() {
                    profitability_month = Some(month);
                }
            }
            if let Some(balance) = balances.get_mut(month) {
                *balance = closing;
            }
            cash = closing;
            revenue *= 1. + self.revenue_growth_rate;
        }
        let note = if self.monthly_burn == 0. && self.revenue == 0. {
            Some("No burn and no revenue. We cannot assess profitability.".into())
        } else if !flat && dynamic.is_none() {
            Some(
                "Cash remains above the depletion threshold over the 120-month trend window."
                    .into(),
            )
        } else {
            None
        };
        Ok(RunwayResult {
            months_at_current_burn: months_static,
            months_with_trends: if flat {
                months_static
            } else {
                dynamic.unwrap_or(f64::INFINITY)
            },
            cash_in_3_months: balances[2],
            cash_in_6_months: balances[5],
            cash_in_12_months: balances[11],
            reaches_profitability: profitability_month.is_some(),
            profitability_month,
            confidence: self.assess_confidence(),
            note,
        })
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
            monthly_burn: -10_000.0,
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
    fn cash_projections_show_the_funding_gap_after_depletion() {
        let projection = RunwayProjection {
            cash_position: 5_000.0,
            monthly_burn: 5_000.0,
            burn_trend: 0.0,
            revenue: 0.0,
            revenue_growth_rate: 0.0,
        };

        let result = projection.calculate().unwrap();
        assert_eq!(result.months_at_current_burn, 1.);
        assert_eq!(result.cash_in_3_months, -10_000.);
        assert_eq!(result.cash_in_6_months, -25_000.);
        assert_eq!(result.cash_in_12_months, -55_000.);
    }

    #[test]
    fn break_even_is_not_profitability() {
        // At break-even net burn is zero.
        let projection = RunwayProjection {
            cash_position: 1_000.0,
            monthly_burn: 0.0,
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
