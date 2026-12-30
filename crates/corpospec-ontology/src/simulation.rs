use crate::error::OntologyError;
use serde::{Deserialize, Serialize};

/// Input state for a financial simulation.
#[derive(Debug, Clone)]
pub struct SimulationInput {
    /// Current monthly revenue.
    pub current_revenue: f64,
    /// Current monthly expenses (burn rate).
    pub current_expenses: f64,
    /// Current cash position.
    pub cash_position: f64,
    /// Current headcount.
    pub headcount: u32,
    /// Monthly revenue growth rate (e.g., 0.05 = 5% month-over-month).
    pub revenue_growth_rate: f64,
    /// Monthly expense growth rate.
    pub expense_growth_rate: f64,
    /// Cost per new employee per month.
    pub cost_per_employee: f64,
    /// Planned hires per month (can be fractional for modeling).
    pub monthly_hires: f64,
    /// Optional one-time capital injection (e.g., fundraise).
    pub capital_injection: Option<CapitalInjection>,
}

#[derive(Debug, Clone)]
pub struct CapitalInjection {
    /// Month index (0-based) when the injection occurs.
    pub month: usize,
    /// Amount injected.
    pub amount: f64,
}

/// A discrete event that affects simulation state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SimulationEvent {
    /// One-time capital injection (e.g., fundraise close).
    CapitalInjection { month: usize, amount: f64 },
    /// Hire a team member at a given monthly salary.
    Hire {
        month: usize,
        role: String,
        monthly_salary: f64,
    },
    /// Revenue starts (or changes) at a given amount with growth rate.
    RevenueStart {
        month: usize,
        monthly: f64,
        growth_rate: f64,
    },
    /// One-time expense in a specific month.
    OneTimeExpense {
        month: usize,
        amount: f64,
        #[serde(default)]
        description: Option<String>,
    },
}

impl SimulationEvent {
    pub fn month(&self) -> usize {
        match self {
            Self::CapitalInjection { month, .. } => *month,
            Self::Hire { month, .. } => *month,
            Self::RevenueStart { month, .. } => *month,
            Self::OneTimeExpense { month, .. } => *month,
        }
    }
}

/// Output of a financial simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SimulationOutput {
    /// Month-by-month projections.
    pub months: Vec<MonthlyProjection>,
    /// Month index when cash runs out (None if never within horizon).
    pub zero_cash_month: Option<usize>,
    /// Total revenue over the simulation horizon.
    pub total_revenue: f64,
    /// Total expenses over the simulation horizon.
    pub total_expenses: f64,
}

/// A single month's projected state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonthlyProjection {
    pub month: usize,
    pub revenue: f64,
    pub expenses: f64,
    pub net_income: f64,
    pub cash_position: f64,
    pub headcount: u32,
    pub burn_rate: f64,
    /// Cumulative revenue from month 0 through this month.
    pub cumulative_revenue: f64,
    /// Cumulative expenses from month 0 through this month.
    pub cumulative_expenses: f64,
}

/// Deterministic financial simulation engine.
///
/// No LLM inference. Same inputs always produce same outputs.
pub struct SimulationEngine;

fn nonnegative(v: f64) -> bool {
    v.is_finite() && v >= 0.
}

impl SimulationEngine {
    /// Run a financial simulation using the flat input.
    pub fn simulate(
        input: &SimulationInput,
        horizon_months: usize,
    ) -> Result<SimulationOutput, OntologyError> {
        if !(1..=1_200).contains(&horizon_months) {
            return Err(OntologyError::InvalidAssumption(
                "Use a horizon between 1 and 1200 months.".to_string(),
            ));
        }

        if !input.cash_position.is_finite()
            || ![
                input.current_revenue,
                input.current_expenses,
                input.monthly_hires,
                input.cost_per_employee,
            ]
            .into_iter()
            .all(nonnegative)
            || [input.expense_growth_rate, input.revenue_growth_rate]
                .iter()
                .any(|r| !r.is_finite() || *r < -1.)
            || input
                .capital_injection
                .as_ref()
                .is_some_and(|x| !nonnegative(x.amount))
        {
            return Err(OntologyError::InvalidAssumption(
                "Check simulation amounts and growth rates.".into(),
            ));
        }
        let mut months = Vec::with_capacity(horizon_months);
        let mut revenue = input.current_revenue;
        let mut expenses = input.current_expenses;
        let mut cash = input.cash_position;
        let mut headcount = input.headcount as f64;
        let mut zero_cash_month = None;
        let mut total_revenue = 0.0;
        let mut total_expenses = 0.0;

        for month in 0..horizon_months {
            // Apply capital injection if scheduled for this month
            if let Some(ref injection) = input.capital_injection
                && injection.month == month
            {
                cash += injection.amount;
            }

            // Calculate current month state
            if headcount.round() > f64::from(u32::MAX) {
                return Err(OntologyError::Computation("Too many employees.".into()));
            }
            let headcount_cost = (headcount - input.headcount as f64) * input.cost_per_employee;
            let total_monthly_expenses = expenses + headcount_cost;
            let net = revenue - total_monthly_expenses;
            cash += net;

            total_revenue += revenue;
            total_expenses += total_monthly_expenses;

            if ![cash, net, total_revenue, total_expenses]
                .into_iter()
                .all(f64::is_finite)
            {
                return Err(OntologyError::Computation(
                    "Simulation exceeds the numeric range.".into(),
                ));
            }
            if cash <= 0.0 && zero_cash_month.is_none() {
                zero_cash_month = Some(month);
            }

            months.push(MonthlyProjection {
                month,
                revenue,
                expenses: total_monthly_expenses,
                net_income: net,
                cash_position: cash,
                headcount: headcount.round() as u32,
                burn_rate: total_monthly_expenses - revenue,
                cumulative_revenue: total_revenue,
                cumulative_expenses: total_expenses,
            });

            // Grow for next month
            revenue *= 1.0 + input.revenue_growth_rate;
            expenses *= 1.0 + input.expense_growth_rate;
            headcount += input.monthly_hires;
        }

        Ok(SimulationOutput {
            months,
            zero_cash_month,
            total_revenue,
            total_expenses,
        })
    }

    /// Run a financial simulation using event-based input.
    /// Process events in chronological order.
    pub fn simulate_with_events(
        cash_position: f64,
        initial_revenue: f64,
        initial_expenses: f64,
        initial_headcount: u32,
        events: &[SimulationEvent],
        horizon_months: usize,
    ) -> Result<SimulationOutput, OntologyError> {
        if !(1..=1_200).contains(&horizon_months) {
            return Err(OntologyError::InvalidAssumption(
                "Use a horizon between 1 and 1200 months.".to_string(),
            ));
        }

        if !cash_position.is_finite()
            || !nonnegative(initial_revenue)
            || !nonnegative(initial_expenses)
        {
            return Err(OntologyError::InvalidAssumption(
                "Check initial cash, revenue and expenses.".into(),
            ));
        }
        // Pre-index events by month for efficient lookup
        let mut events_by_month: Vec<Vec<&SimulationEvent>> = vec![vec![]; horizon_months];
        for event in events {
            let valid = match event {
                SimulationEvent::CapitalInjection { amount, .. }
                | SimulationEvent::OneTimeExpense { amount, .. } => nonnegative(*amount),
                SimulationEvent::Hire {
                    role,
                    monthly_salary,
                    ..
                } => !role.trim().is_empty() && nonnegative(*monthly_salary),
                SimulationEvent::RevenueStart {
                    monthly,
                    growth_rate,
                    ..
                } => nonnegative(*monthly) && growth_rate.is_finite() && *growth_rate >= -1.,
            };
            if !valid {
                return Err(OntologyError::InvalidAssumption(
                    "Check the event amounts, roles and growth rates.".into(),
                ));
            }
            let m = event.month();
            if m < horizon_months {
                events_by_month[m].push(event);
            }
        }

        let mut months = Vec::with_capacity(horizon_months);
        let mut cash = cash_position;
        let mut revenue = initial_revenue;
        let mut revenue_growth_rate = 0.0_f64;
        let base_expenses = initial_expenses;
        let mut headcount = initial_headcount;
        let mut hire_salary_total = 0.0_f64;
        let mut zero_cash_month = None;
        let mut total_revenue = 0.0;
        let mut total_expenses = 0.0;

        for (month, month_events) in events_by_month.iter().enumerate().take(horizon_months) {
            let mut one_time_expense = 0.0_f64;

            // Process events for this month
            for event in month_events {
                match event {
                    SimulationEvent::CapitalInjection { amount, .. } => {
                        cash += amount;
                    }
                    SimulationEvent::Hire { monthly_salary, .. } => {
                        headcount = headcount.checked_add(1).ok_or_else(|| {
                            OntologyError::Computation("Too many employees.".into())
                        })?;
                        hire_salary_total += monthly_salary;
                    }
                    SimulationEvent::RevenueStart {
                        monthly,
                        growth_rate,
                        ..
                    } => {
                        revenue = *monthly;
                        revenue_growth_rate = *growth_rate;
                    }
                    SimulationEvent::OneTimeExpense { amount, .. } => {
                        one_time_expense += amount;
                    }
                }
            }

            // Calculate monthly state
            let monthly_expenses = base_expenses + hire_salary_total + one_time_expense;
            let net = revenue - monthly_expenses;
            cash += net;

            total_revenue += revenue;
            total_expenses += monthly_expenses;

            if ![cash, net, total_revenue, total_expenses]
                .into_iter()
                .all(f64::is_finite)
            {
                return Err(OntologyError::Computation(
                    "Simulation exceeds the numeric range.".into(),
                ));
            }
            if cash <= 0.0 && zero_cash_month.is_none() {
                zero_cash_month = Some(month);
            }

            months.push(MonthlyProjection {
                month,
                revenue,
                expenses: monthly_expenses,
                net_income: net,
                cash_position: cash,
                headcount,
                burn_rate: monthly_expenses - revenue,
                cumulative_revenue: total_revenue,
                cumulative_expenses: total_expenses,
            });

            // Apply growth for next month
            revenue *= 1.0 + revenue_growth_rate;
        }

        Ok(SimulationOutput {
            months,
            zero_cash_month,
            total_revenue,
            total_expenses,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input() -> SimulationInput {
        SimulationInput {
            current_revenue: 0.0,
            current_expenses: 512.50,
            cash_position: 10000.0,
            headcount: 1,
            revenue_growth_rate: 0.0,
            expense_growth_rate: 0.0,
            cost_per_employee: 128.0,
            monthly_hires: 0.0,
            capital_injection: None,
        }
    }

    #[test]
    fn zero_revenue_burns_through_cash() {
        let input = base_input();
        let output = SimulationEngine::simulate(&input, 24).unwrap();

        assert_eq!(output.months.len(), 24);

        // With $512.50/month burn and $10K cash, should run out around month 19
        assert!(output.zero_cash_month.is_some());
        let zero_month = output.zero_cash_month.unwrap();
        assert!(
            zero_month > 15 && zero_month < 25,
            "expected ~19, got {zero_month}"
        );
    }

    #[test]
    fn capital_injection_extends_runway() {
        let mut input = base_input();
        input.capital_injection = Some(CapitalInjection {
            month: 3,
            amount: 1_000_000.0,
        });

        let output = SimulationEngine::simulate(&input, 36).unwrap();

        // After $1M injection at month 3, should last much longer
        assert!(output.zero_cash_month.is_none() || output.zero_cash_month.unwrap() > 30);
    }

    #[test]
    fn revenue_growth_can_reach_profitability() {
        let mut input = base_input();
        input.current_revenue = 100.0;
        input.revenue_growth_rate = 0.20; // 20% MoM growth

        let output = SimulationEngine::simulate(&input, 24).unwrap();

        // At 20% MoM growth from $100, revenue overtakes $512.50 expenses around month 9
        let profitable_month = output.months.iter().find(|m| m.net_income > 0.0);
        assert!(profitable_month.is_some());
    }

    #[test]
    fn hiring_increases_expenses() {
        let mut input = base_input();
        input.monthly_hires = 1.0;
        input.cash_position = 100_000.0;

        let output = SimulationEngine::simulate(&input, 12).unwrap();

        // Expenses should increase each month due to hiring
        assert!(output.months[11].expenses > output.months[0].expenses);
    }

    #[test]
    fn deterministic_same_inputs_same_outputs() {
        let input = base_input();
        let output1 = SimulationEngine::simulate(&input, 12).unwrap();
        let output2 = SimulationEngine::simulate(&input, 12).unwrap();

        for (m1, m2) in output1.months.iter().zip(output2.months.iter()) {
            assert_eq!(m1.revenue, m2.revenue);
            assert_eq!(m1.expenses, m2.expenses);
            assert_eq!(m1.cash_position, m2.cash_position);
        }
    }

    #[test]
    fn zero_horizon_returns_error() {
        let input = base_input();
        let result = SimulationEngine::simulate(&input, 0);
        assert!(result.is_err());
    }

    #[test]
    fn cumulative_fields_accumulate() {
        let input = base_input();
        let output = SimulationEngine::simulate(&input, 3).unwrap();

        // Cumulative expenses should increase each month
        assert!(output.months[1].cumulative_expenses > output.months[0].cumulative_expenses);
        assert!(output.months[2].cumulative_expenses > output.months[1].cumulative_expenses);

        // Total revenue/expenses should match last month's cumulative
        let last = output.months.last().unwrap();
        assert!((last.cumulative_revenue - output.total_revenue).abs() < 0.01);
        assert!((last.cumulative_expenses - output.total_expenses).abs() < 0.01);
    }

    // --- Event-based simulation tests ---

    #[test]
    fn event_zero_horizon_returns_error() {
        let result = SimulationEngine::simulate_with_events(10_000.0, 0.0, 0.0, 1, &[], 0);
        assert!(result.is_err());
    }

    #[test]
    fn event_no_events_flat_projection() {
        let output =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 512.50, 1, &[], 12).unwrap();

        assert_eq!(output.months.len(), 12);
        // Cash decreases each month by $512.50
        assert!((output.months[0].cash_position - 9487.50).abs() < 0.01);
        assert!((output.months[0].expenses - 512.50).abs() < 0.01);
    }

    #[test]
    fn event_capital_injection_increases_cash() {
        let events = vec![SimulationEvent::CapitalInjection {
            month: 2,
            amount: 1_000_000.0,
        }];
        let output =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 512.50, 1, &events, 6).unwrap();

        // Before injection (month 1), cash is decreasing
        assert!(output.months[1].cash_position < 10_000.0);
        // After injection (month 2), cash should be much higher
        assert!(output.months[2].cash_position > 900_000.0);
    }

    #[test]
    fn event_hire_increases_expenses() {
        let events = vec![SimulationEvent::Hire {
            month: 1,
            role: "engineer".to_string(),
            monthly_salary: 12_000.0,
        }];
        let output =
            SimulationEngine::simulate_with_events(1_000_000.0, 0.0, 512.50, 1, &events, 6)
                .unwrap();

        // Month 0: base expenses only
        assert!((output.months[0].expenses - 512.50).abs() < 0.01);
        // Month 1+: base + hire salary
        assert!((output.months[1].expenses - 12_512.50).abs() < 0.01);
        assert_eq!(output.months[1].headcount, 2);
    }

    #[test]
    fn event_revenue_start_adds_income() {
        let events = vec![SimulationEvent::RevenueStart {
            month: 3,
            monthly: 5_000.0,
            growth_rate: 0.10,
        }];
        let output =
            SimulationEngine::simulate_with_events(100_000.0, 0.0, 1_000.0, 1, &events, 6).unwrap();

        // Before revenue start: $0 revenue
        assert_eq!(output.months[2].revenue, 0.0);
        // At revenue start: $5,000
        assert!((output.months[3].revenue - 5_000.0).abs() < 0.01);
        // Next month: $5,000 * 1.10 = $5,500
        assert!((output.months[4].revenue - 5_500.0).abs() < 0.01);
    }

    #[test]
    fn event_one_time_expense_affects_single_month() {
        let events = vec![SimulationEvent::OneTimeExpense {
            month: 2,
            amount: 50_000.0,
            description: Some("legal fees".to_string()),
        }];
        let output =
            SimulationEngine::simulate_with_events(200_000.0, 0.0, 1_000.0, 1, &events, 6).unwrap();

        // Month 2 has the one-time expense
        assert!((output.months[2].expenses - 51_000.0).abs() < 0.01);
        // Month 3 does not
        assert!((output.months[3].expenses - 1_000.0).abs() < 0.01);
    }

    #[test]
    fn event_combined_scenario() {
        // Realistic pre-seed scenario
        let events = vec![
            SimulationEvent::CapitalInjection {
                month: 0,
                amount: 1_000_000.0,
            },
            SimulationEvent::Hire {
                month: 1,
                role: "cto".to_string(),
                monthly_salary: 6_000.0,
            },
            SimulationEvent::Hire {
                month: 3,
                role: "engineer".to_string(),
                monthly_salary: 8_000.0,
            },
            SimulationEvent::RevenueStart {
                month: 6,
                monthly: 5_000.0,
                growth_rate: 0.15,
            },
        ];
        let output =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 512.50, 1, &events, 24).unwrap();

        // Cash should start high (after $1M injection)
        assert!(output.months[0].cash_position > 1_000_000.0);
        // Headcount grows
        assert_eq!(output.months[0].headcount, 1);
        assert_eq!(output.months[1].headcount, 2);
        assert_eq!(output.months[3].headcount, 3);
        // Revenue starts at month 6
        assert_eq!(output.months[5].revenue, 0.0);
        assert!((output.months[6].revenue - 5_000.0).abs() < 0.01);
        // Cumulative fields are populated
        assert!(output.months[23].cumulative_expenses > 0.0);
    }

    #[test]
    fn event_deterministic() {
        let events = vec![
            SimulationEvent::CapitalInjection {
                month: 0,
                amount: 500_000.0,
            },
            SimulationEvent::Hire {
                month: 2,
                role: "eng".to_string(),
                monthly_salary: 10_000.0,
            },
        ];
        let o1 =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 1_000.0, 1, &events, 12).unwrap();
        let o2 =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 1_000.0, 1, &events, 12).unwrap();

        for (m1, m2) in o1.months.iter().zip(o2.months.iter()) {
            assert_eq!(m1.revenue, m2.revenue);
            assert_eq!(m1.expenses, m2.expenses);
            assert_eq!(m1.cash_position, m2.cash_position);
            assert_eq!(m1.headcount, m2.headcount);
        }
    }

    #[test]
    fn event_beyond_horizon_is_ignored() {
        let events = vec![SimulationEvent::CapitalInjection {
            month: 100,
            amount: 1_000_000.0,
        }];
        let output =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 0.0, 1, &events, 6).unwrap();

        // No injection visible in 6-month horizon
        assert!((output.months[5].cash_position - 10_000.0).abs() < 0.01);
    }

    #[test]
    fn event_multiple_hires_same_month() {
        let events = vec![
            SimulationEvent::Hire {
                month: 0,
                role: "eng1".to_string(),
                monthly_salary: 10_000.0,
            },
            SimulationEvent::Hire {
                month: 0,
                role: "eng2".to_string(),
                monthly_salary: 12_000.0,
            },
        ];
        let output =
            SimulationEngine::simulate_with_events(1_000_000.0, 0.0, 0.0, 1, &events, 3).unwrap();

        assert_eq!(output.months[0].headcount, 3);
        assert!((output.months[0].expenses - 22_000.0).abs() < 0.01);
    }

    #[test]
    fn event_cumulative_fields_accumulate() {
        let output =
            SimulationEngine::simulate_with_events(100_000.0, 1_000.0, 500.0, 1, &[], 3).unwrap();

        assert!((output.months[0].cumulative_revenue - 1_000.0).abs() < 0.01);
        assert!((output.months[1].cumulative_revenue - 2_000.0).abs() < 0.01);
        assert!((output.months[2].cumulative_revenue - 3_000.0).abs() < 0.01);

        let last = output.months.last().unwrap();
        assert!((last.cumulative_revenue - output.total_revenue).abs() < 0.01);
        assert!((last.cumulative_expenses - output.total_expenses).abs() < 0.01);
    }

    #[test]
    fn event_one_time_expense_description_optional() {
        // Reproduces bug: one_time_expense without description field must deserialize
        let json = serde_json::json!([
            {"type": "capital_injection", "month": 2, "amount": 800000},
            {"type": "hire", "month": 3, "role": "Engineer", "monthly_salary": 6000},
            {"type": "revenue_start", "month": 4, "monthly": 5000, "growth_rate": 0.15},
            {"type": "one_time_expense", "month": 1, "amount": 1000}
        ]);
        let events: Vec<SimulationEvent> = serde_json::from_value(json).unwrap();
        assert_eq!(events.len(), 4);

        // Verify description is None when omitted
        match &events[3] {
            SimulationEvent::OneTimeExpense { description, .. } => {
                assert!(description.is_none());
            }
            _ => panic!("expected OneTimeExpense"),
        }
    }

    #[test]
    fn event_revenue_start_not_silently_dropped() {
        // A revenue start must survive other event types in the same scenario.
        let events = vec![
            SimulationEvent::CapitalInjection {
                month: 2,
                amount: 800_000.0,
            },
            SimulationEvent::Hire {
                month: 3,
                role: "Engineer".to_string(),
                monthly_salary: 6_000.0,
            },
            SimulationEvent::Hire {
                month: 3,
                role: "Designer".to_string(),
                monthly_salary: 7_000.0,
            },
            SimulationEvent::RevenueStart {
                month: 4,
                monthly: 5_000.0,
                growth_rate: 0.15,
            },
            SimulationEvent::OneTimeExpense {
                month: 1,
                amount: 1_000.0,
                description: None,
            },
            SimulationEvent::OneTimeExpense {
                month: 2,
                amount: 2_000.0,
                description: None,
            },
        ];
        let output =
            SimulationEngine::simulate_with_events(10_000.0, 0.0, 1_000.0, 1, &events, 24).unwrap();

        // Revenue must be non-zero from month 4 onward
        assert!(output.total_revenue > 0.0, "total_revenue must not be zero");
        assert!((output.months[4].revenue - 5_000.0).abs() < 0.01);
        // Month 5: 5000 * 1.15 = 5750 (growth applied after month 4)
        assert!((output.months[5].revenue - 5_750.0).abs() < 0.01);
        // Ending cash must be higher than pure-burn scenario
        assert!(
            output.months[23].cash_position > 300_000.0,
            "ending cash should reflect revenue offset"
        );
    }
}
