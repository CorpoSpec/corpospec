//! Integration smoke tests for corpospec-ontology.
//!
//! These tests consume the public API as an external crate would. They
//! sanity-check that the headline computations (runway, dilution,
//! simulation, baseline resolve) still wire together after refactors.
//! Detailed behavior is covered by inline unit tests inside each module.

use corpospec_ontology::{
    BaselineSource, DilutionScenario, FinancialBaseline, ModelData, OntologyError, RoundTerms,
    RunwayProjection, SimulationEngine, SimulationInput,
};

#[test]
fn runway_projection_calculate_returns_result() -> Result<(), OntologyError> {
    let projection = RunwayProjection {
        cash_position: 50_000.0,
        monthly_burn: 5_000.0,
        burn_trend: 0.0,
        revenue: 0.0,
        revenue_growth_rate: 0.0,
    };
    let result = projection.calculate()?;
    // 50k / 5k = 10 months.
    assert!((result.months_at_current_burn - 10.0).abs() < 0.1);
    Ok(())
}

#[test]
fn financial_baseline_resolve_without_forecast_marks_model_only() {
    let model = ModelData {
        cash: 12_000.0,
        monthly_revenue: 0.0,
        monthly_expenses: 1_000.0,
        headcount: 1,
    };
    let baseline = FinancialBaseline::resolve(&model, None);
    assert_eq!(baseline.cash, 12_000.0);
    assert!(matches!(baseline.source, BaselineSource::ModelOnly));
}

#[test]
fn dilution_scenario_calculate_returns_result() -> Result<(), OntologyError> {
    let scenario = DilutionScenario {
        total_authorized: 10_000_000,
        total_outstanding: 8_000_000,
        founder_shares: 6_000_000,
        option_pool_shares: 500_000,
    };
    let terms = RoundTerms {
        investment_amount: 1_000_000.0,
        pre_money_valuation: 9_000_000.0,
        new_option_pool_pct: 0.10,
    };
    let result = scenario.calculate(&terms)?;
    // Post-money = pre + investment = 10M.
    assert!((result.post_money_valuation - 10_000_000.0).abs() < 1.0);
    // Founder ownership must drop below pre-round share.
    assert!(result.founder_ownership_pct < 75.0);
    Ok(())
}

#[test]
fn simulation_engine_rejects_zero_horizon() {
    let input = SimulationInput {
        current_revenue: 0.0,
        current_expenses: 1_000.0,
        cash_position: 10_000.0,
        headcount: 1,
        revenue_growth_rate: 0.0,
        expense_growth_rate: 0.0,
        cost_per_employee: 0.0,
        monthly_hires: 0.0,
        capital_injection: None,
    };
    let err = SimulationEngine::simulate(&input, 0).expect_err("zero horizon must error");
    assert!(matches!(err, OntologyError::InvalidAssumption(_)));
}

#[test]
fn is_empty_baseline_detects_zero_revenue_and_expenses() {
    let baseline = FinancialBaseline {
        cash: 0.0,
        monthly_revenue: 0.0,
        monthly_expenses: 0.0,
        headcount: 0,
        source: BaselineSource::ModelOnly,
    };
    assert!(baseline.is_empty_baseline());
}
