use serde::{Deserialize, Serialize};

/// Resolved financial baseline from layered merge.
/// Combine the financial model with current forecasts and caller overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FinancialBaseline {
    pub cash: f64,
    pub monthly_revenue: f64,
    pub monthly_expenses: f64,
    pub headcount: u32,
    pub source: BaselineSource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum BaselineSource {
    /// Only model.yaml was available (inception state).
    ModelOnly,
    /// A forecast was found and overlaid on the model.
    ForecastOverlay { forecast_id: String },
}

/// Data extracted from financials/model.yaml.
#[derive(Debug, Clone, Default)]
pub struct ModelData {
    pub cash: f64,
    pub monthly_revenue: f64,
    pub monthly_expenses: f64,
    pub headcount: u32,
}

/// Data extracted from a forecast file (financials/forecasts/*.yaml).
#[derive(Debug, Clone)]
pub struct ForecastData {
    pub id: String,
    pub period_start: String,
    pub cash: Option<f64>,
    pub monthly_revenue: Option<f64>,
    pub monthly_expenses: Option<f64>,
    pub headcount: Option<u32>,
}

impl FinancialBaseline {
    /// Resolve baseline by layered merge.
    ///
    /// Layer 1: model.yaml values (structural base).
    /// Layer 2: latest forecast overlays non-None values.
    /// Layer 3: caller assumptions (applied externally after this call).
    pub fn resolve(model: &ModelData, forecast: Option<&ForecastData>) -> Self {
        match forecast {
            None => Self {
                cash: model.cash,
                monthly_revenue: model.monthly_revenue,
                monthly_expenses: model.monthly_expenses,
                headcount: model.headcount,
                source: BaselineSource::ModelOnly,
            },
            Some(f) => Self {
                cash: f.cash.unwrap_or(model.cash),
                monthly_revenue: f.monthly_revenue.unwrap_or(model.monthly_revenue),
                monthly_expenses: f.monthly_expenses.unwrap_or(model.monthly_expenses),
                headcount: f.headcount.unwrap_or(model.headcount),
                source: BaselineSource::ForecastOverlay {
                    forecast_id: f.id.clone(),
                },
            },
        }
    }

    /// True if no real financial data exists (defaults only).
    pub fn is_empty_baseline(&self) -> bool {
        self.monthly_revenue == 0.0 && self.monthly_expenses == 0.0
    }
}

/// Select the forecast whose period has most recently started relative to a reference date.
///
/// Only considers forecasts whose `period_start <= reference_date`.
/// ISO 8601 date strings compare lexicographically, so no date parsing is needed.
/// Returns `None` if no forecast has started yet (all are in the future), which
/// causes the caller to fall back to the model.yaml baseline (inception state).
pub fn find_current_forecast<'a>(
    forecasts: &'a [ForecastData],
    reference_date: &str,
) -> Option<&'a ForecastData> {
    forecasts
        .iter()
        .filter(|f| f.period_start.as_str() <= reference_date)
        .max_by(|a, b| a.period_start.cmp(&b.period_start))
}

/// Select the forecast with the highest period_start (furthest future).
///
/// Deprecated: use [`find_current_forecast`] with an explicit reference date
/// to avoid selecting future projections as current state.
pub fn find_latest_forecast(forecasts: &[ForecastData]) -> Option<&ForecastData> {
    forecasts
        .iter()
        .max_by(|a, b| a.period_start.cmp(&b.period_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> ModelData {
        ModelData {
            cash: 10_000.0,
            monthly_revenue: 0.0,
            monthly_expenses: 512.50,
            headcount: 1,
        }
    }

    fn forecast() -> ForecastData {
        ForecastData {
            id: "financials/forecasts/2026-q2".to_string(),
            period_start: "2026-04-01".to_string(),
            cash: Some(120_000.0),
            monthly_revenue: Some(0.0),
            monthly_expenses: Some(8_000.0),
            headcount: Some(3),
        }
    }

    #[test]
    fn model_only_when_no_forecast() {
        let baseline = FinancialBaseline::resolve(&model(), None);
        assert_eq!(baseline.cash, 10_000.0);
        assert_eq!(baseline.monthly_expenses, 512.50);
        assert_eq!(baseline.headcount, 1);
        assert_eq!(baseline.source, BaselineSource::ModelOnly);
    }

    #[test]
    fn forecast_overlays_model() {
        let baseline = FinancialBaseline::resolve(&model(), Some(&forecast()));
        assert_eq!(baseline.cash, 120_000.0);
        assert_eq!(baseline.monthly_expenses, 8_000.0);
        assert_eq!(baseline.headcount, 3);
        assert!(matches!(
            baseline.source,
            BaselineSource::ForecastOverlay { .. }
        ));
    }

    #[test]
    fn partial_forecast_falls_back_to_model() {
        let partial = ForecastData {
            id: "partial".to_string(),
            period_start: "2026-04-01".to_string(),
            cash: Some(500_000.0),
            monthly_revenue: None,
            monthly_expenses: None,
            headcount: None,
        };
        let baseline = FinancialBaseline::resolve(&model(), Some(&partial));
        assert_eq!(baseline.cash, 500_000.0);
        assert_eq!(baseline.monthly_expenses, 512.50); // from model
        assert_eq!(baseline.headcount, 1); // from model
    }

    #[test]
    fn find_latest_selects_most_recent() {
        let forecasts = vec![
            ForecastData {
                id: "q1".to_string(),
                period_start: "2026-01-01".to_string(),
                cash: Some(5_000.0),
                monthly_revenue: None,
                monthly_expenses: None,
                headcount: None,
            },
            ForecastData {
                id: "q2".to_string(),
                period_start: "2026-04-01".to_string(),
                cash: Some(120_000.0),
                monthly_revenue: None,
                monthly_expenses: None,
                headcount: None,
            },
            ForecastData {
                id: "q1b".to_string(),
                period_start: "2026-02-01".to_string(),
                cash: Some(8_000.0),
                monthly_revenue: None,
                monthly_expenses: None,
                headcount: None,
            },
        ];
        let latest = find_latest_forecast(&forecasts).unwrap();
        assert_eq!(latest.id, "q2");
    }

    #[test]
    fn find_latest_empty_returns_none() {
        let forecasts: Vec<ForecastData> = vec![];
        assert!(find_latest_forecast(&forecasts).is_none());
    }

    #[test]
    fn is_empty_baseline_detects_zero_data() {
        let baseline = FinancialBaseline::resolve(&ModelData::default(), None);
        assert!(baseline.is_empty_baseline());
    }

    #[test]
    fn is_empty_baseline_false_when_expenses_present() {
        let baseline = FinancialBaseline::resolve(&model(), None);
        assert!(!baseline.is_empty_baseline());
    }

    /// An early date must select the current quarter despite a later cash increase.
    fn sample_forecasts() -> Vec<ForecastData> {
        vec![
            ForecastData {
                id: "2026-q2".to_string(),
                period_start: "2026-04-01".to_string(),
                cash: Some(120_000.0),
                monthly_revenue: Some(0.0),
                monthly_expenses: Some(2_000.0),
                headcount: Some(1),
            },
            ForecastData {
                id: "2026-q3".to_string(),
                period_start: "2026-07-01".to_string(),
                cash: Some(95_000.0),
                monthly_revenue: Some(5_000.0),
                monthly_expenses: Some(15_000.0),
                headcount: Some(2),
            },
            ForecastData {
                id: "2026-q4".to_string(),
                period_start: "2026-10-01".to_string(),
                cash: Some(80_000.0),
                monthly_revenue: Some(20_000.0),
                monthly_expenses: Some(30_000.0),
                headcount: Some(3),
            },
            ForecastData {
                id: "2027-h1".to_string(),
                period_start: "2027-01-01".to_string(),
                cash: Some(200_000.0),
                monthly_revenue: Some(32_000.0),
                monthly_expenses: Some(32_000.0),
                headcount: Some(5),
            },
        ]
    }

    #[test]
    fn find_current_selects_q2_on_april_3() {
        let forecasts = sample_forecasts();
        let current = find_current_forecast(&forecasts, "2026-04-03").unwrap();
        assert_eq!(current.id, "2026-q2");
    }

    #[test]
    fn find_current_selects_q3_on_july_15() {
        let forecasts = sample_forecasts();
        let current = find_current_forecast(&forecasts, "2026-07-15").unwrap();
        assert_eq!(current.id, "2026-q3");
    }

    #[test]
    fn find_current_selects_h1_2027_after_jan_1() {
        let forecasts = sample_forecasts();
        let current = find_current_forecast(&forecasts, "2027-02-01").unwrap();
        assert_eq!(current.id, "2027-h1");
    }

    #[test]
    fn find_current_returns_none_when_all_future() {
        let forecasts = sample_forecasts();
        // Before any forecast has started
        assert!(find_current_forecast(&forecasts, "2026-03-31").is_none());
    }

    #[test]
    fn find_current_selects_exact_start_date() {
        let forecasts = sample_forecasts();
        // Exactly on Q2 start date
        let current = find_current_forecast(&forecasts, "2026-04-01").unwrap();
        assert_eq!(current.id, "2026-q2");
    }

    #[test]
    fn find_current_empty_returns_none() {
        let forecasts: Vec<ForecastData> = vec![];
        assert!(find_current_forecast(&forecasts, "2026-04-03").is_none());
    }

    #[test]
    fn find_current_selects_q4_on_last_day_of_year() {
        let forecasts = sample_forecasts();
        let current = find_current_forecast(&forecasts, "2026-12-31").unwrap();
        assert_eq!(current.id, "2026-q4");
    }

    #[test]
    fn baseline_uses_model_when_all_forecasts_future() {
        let m = model();
        let forecasts = sample_forecasts();
        let current = find_current_forecast(&forecasts, "2026-03-15");
        let baseline = FinancialBaseline::resolve(&m, current);
        // Falls back to model values
        assert_eq!(baseline.cash, 10_000.0);
        assert_eq!(baseline.monthly_expenses, 512.50);
        assert_eq!(baseline.source, BaselineSource::ModelOnly);
    }
}
