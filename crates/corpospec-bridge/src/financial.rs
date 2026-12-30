//! Dated operating baselines shared by the terminal and command-line clients.
use crate::{BridgeError, BridgeResult, baseline_to_runway};
use BridgeError::InvalidData;
use chrono::{Datelike, NaiveDate};
use corpospec_ontology::{
    BaselineSource, FinancialBaseline, OntologyError, RunwayResult, SimulationEngine,
    SimulationEvent, SimulationOutput,
};
use corpospec_types::{
    aggregate::CompanyData,
    common::PeriodType,
    financial::FinancialModel,
    people::{Person, PersonStatus},
};

pub fn date(value: &str) -> BridgeResult<NaiveDate> {
    value
        .parse::<NaiveDate>()
        .ok()
        .filter(|d| d.year() > 0 && d.to_string() == value && value.len() == 10)
        .ok_or(InvalidData("Use a valid YYYY-MM-DD date."))
}

/// Validate dates and the financial values that are present. Comparative
/// and consistency reports also support partial statements and short periods.
pub fn bounds(model: &FinancialModel) -> BridgeResult<(NaiveDate, NaiveDate)> {
    if !model.entity.0.starts_with("entity/")
        || !model.entity.0.split('/').all(|segment| {
            !matches!(segment, "" | "." | "..")
                && segment.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.' | b'_')
                })
        })
        || model.currency.0.len() != 3
        || !model.currency.0.bytes().all(|b| b.is_ascii_uppercase())
    {
        return Err(InvalidData(
            "Check the entity and three-letter reporting currency.",
        ));
    }
    let invalid = |n: f64| !n.is_finite() || n < 0.;
    if let Some(income) = &model.income_statement {
        let op = &income.operating_expenses;
        if [
            Some(income.revenue),
            Some(income.cost_of_revenue),
            op.research_and_development,
            op.sales_and_marketing,
            op.general_and_administrative,
            Some(income.cost_of_revenue + op.total()),
        ]
        .into_iter()
        .flatten()
        .any(invalid)
            || !income.net_income.is_finite()
        {
            return Err(InvalidData(
                "Check finite income and nonnegative revenue and expenses.",
            ));
        }
    }
    if let Some(sheet) = &model.balance_sheet {
        let assets = &sheet.assets;
        if [
            assets.cash_and_equivalents,
            assets.accounts_receivable,
            Some(assets.total_assets),
            sheet.liabilities.accounts_payable,
            Some(sheet.liabilities.total_liabilities),
        ]
        .into_iter()
        .flatten()
        .any(invalid)
            || !sheet.equity.total_equity.is_finite()
            || assets
                .cash_and_equivalents
                .is_some_and(|cash| cash > assets.total_assets)
        {
            return Err(InvalidData(
                "Check balance sheet totals and nonnegative cash, assets and liabilities.",
            ));
        }
    }
    if model
        .cash_flow
        .as_ref()
        .and_then(|c| c.operating)
        .is_some_and(|v| !v.is_finite())
    {
        return Err(InvalidData("Check finite operating cash flow."));
    }
    let start = date(&model.period.start.0)?;
    let end = model.period.end.as_ref().map(|d| date(&d.0)).transpose()?;
    match (&model.period.period_type, end) {
        (PeriodType::Instant, None) => Ok((start, start)),
        (PeriodType::Duration, Some(end)) if start <= end => Ok((start, end)),
        _ => Err(InvalidData(
            "Use an instant with no end date or a duration with ordered dates.",
        )),
    }
}

/// Inclusive dates. An instant can carry a monthly run rate. A duration
/// must span whole calendar months before its totals can be averaged.
pub fn period(model: &FinancialModel) -> BridgeResult<(NaiveDate, NaiveDate, u32)> {
    let (start, end) = bounds(model)?;
    if model.period.period_type == PeriodType::Instant {
        return Ok((start, end, 1));
    }
    if start.day() != 1 || !end.succ_opt().is_some_and(|d| d.day() == 1) {
        return Err(InvalidData(
            "Use complete calendar months to estimate monthly rates.",
        ));
    }
    Ok((
        start,
        end,
        (end.year() - start.year()) as u32 * 12 + end.month() + 1 - start.month(),
    ))
}

/// One reported period. Amounts in income statements and operating cash
/// flow are period totals. The balance sheet is a closing snapshot.
#[derive(Debug)]
pub struct FinancialContext<'a> {
    pub model: &'a FinancialModel,
    pub baseline: FinancialBaseline,
    pub months: u32,
    pub monthly_operating_cash_flow: Option<f64>,
}

pub fn financial_context(data: &CompanyData) -> BridgeResult<FinancialContext<'_>> {
    FinancialContext::from_models(&data.financials.models, &data.people.team)
}

pub fn active_headcount(people: &[Person], entity: &str) -> u32 {
    people
        .iter()
        .filter(|p| {
            matches!(p.status, PersonStatus::Active | PersonStatus::OnLeave)
                && p.employer.as_ref().is_none_or(|e| e.0 == entity)
        })
        .count() as u32
}

impl<'a> FinancialContext<'a> {
    /// Prefer the last close over a summary for the same closing date.
    /// Forecasts are scenarios, never evidence of cash on hand.
    pub fn from_models(models: &'a [FinancialModel], people: &[Person]) -> BridgeResult<Self> {
        let today = chrono::Utc::now().date_naive();
        let mut candidates = Vec::new();
        let mut scope = None;
        for m in models
            .iter()
            .filter(|m| m.id.0 == "financials/model" || m.id.0.starts_with("financials/actuals/"))
        {
            let (start, end) = bounds(m)?;
            if end > today {
                continue;
            }
            let key = (&m.entity, &m.currency);
            if scope.replace(key).is_some_and(|other| other != key) {
                return Err(InvalidData(
                    "Use one reporting entity and currency across the model and actual statements.",
                ));
            }
            candidates.push(((end, m.id.0.starts_with("financials/actuals/"), start), m));
        }
        candidates.sort_by_key(|(key, _)| *key);
        let (key, model) = candidates.pop().ok_or(BridgeError::ModelNotFound)?;
        if candidates.last().is_some_and(|(k, _)| *k == key) {
            return Err(InvalidData(
                "Two actual statements cover the same closing period.",
            ));
        }
        Self::from_statement(model, active_headcount(people, &model.entity.0))
    }

    pub fn from_statement(model: &'a FinancialModel, headcount: u32) -> BridgeResult<Self> {
        let (_, _, months) = period(model)?;
        let income = model.income_statement.as_ref().ok_or(InvalidData(
            "Provide an income statement with revenue and expenses.",
        ))?;
        let sheet = model.balance_sheet.as_ref().ok_or(InvalidData(
            "Provide a closing balance sheet with cash and equivalents.",
        ))?;
        let cash = sheet.assets.cash_and_equivalents.ok_or(InvalidData(
            "Provide cash_and_equivalents. Total assets may include noncash assets.",
        ))?;
        let expenses = income.cost_of_revenue + income.operating_expenses.total();
        let flow = model.cash_flow.as_ref().and_then(|c| c.operating);
        let scale = f64::from(months);
        let baseline = FinancialBaseline {
            cash,
            monthly_revenue: income.revenue / scale,
            monthly_expenses: expenses / scale,
            headcount,
            source: BaselineSource::ModelOnly,
        };
        Ok(Self {
            model,
            baseline,
            months,
            monthly_operating_cash_flow: flow.map(|v| v / scale),
        })
    }
    pub fn monthly_burn(&self) -> f64 {
        self.monthly_operating_cash_flow.map_or(
            self.baseline.monthly_expenses - self.baseline.monthly_revenue,
            |flow| -flow,
        )
    }

    pub fn runway(&self) -> Result<RunwayResult, OntologyError> {
        let mut projection = baseline_to_runway(&self.baseline);
        projection.monthly_burn = self.monthly_burn();
        let mut result = projection.calculate()?;
        // Cash collection and operating profitability can move in opposite directions.
        result.reaches_profitability =
            self.baseline.monthly_revenue > self.baseline.monthly_expenses;
        result.profitability_month = result.reaches_profitability.then_some(0);
        result.note=Some(if self.monthly_operating_cash_flow.is_some(){
            "Holds monthly operating cash flow constant. Includes all reported cash and excludes future investing and financing."
        }else{
            "Operating cash flow missing. Assumes all revenue and operating expenses settle in the same month."
        }.to_owned());
        Ok(result)
    }

    /// Keep the observed gap between operating cash flow and accrual income
    /// constant. New events settle in the month they occur.
    pub fn simulate(
        &self,
        events: &[SimulationEvent],
        horizon: usize,
    ) -> Result<SimulationOutput, OntologyError> {
        let b = &self.baseline;
        let mut result = SimulationEngine::simulate_with_events(
            b.cash,
            b.monthly_revenue,
            b.monthly_expenses,
            b.headcount,
            events,
            horizon,
        )?;
        if self.monthly_operating_cash_flow.is_some() {
            let correction = (b.monthly_expenses - b.monthly_revenue) - self.monthly_burn();
            result.zero_cash_month = None;
            for m in &mut result.months {
                m.cash_position += correction * (m.month + 1) as f64;
                m.burn_rate -= correction;
                if !m.cash_position.is_finite() || !m.burn_rate.is_finite() {
                    return Err(OntologyError::Computation(
                        "Projected cash is out of range.".into(),
                    ));
                }
                if m.cash_position <= 0. && result.zero_cash_month.is_none() {
                    result.zero_cash_month = Some(m.month);
                }
            }
        }
        Ok(result)
    }
}
