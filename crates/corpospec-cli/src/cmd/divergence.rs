use super::analytics::{Records, Statements};
use crate::output::{self, OutputFormat};
use anyhow::{Result, ensure};
use colored::Colorize;
use corpospec_bridge::financial;
use corpospec_ontology::{DivergenceSeverity, DivergenceThresholds};
use corpospec_types::financial::FinancialModel;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Serialize)]
struct Comparison<'a> {
    actual: &'a str,
    forecast: &'a str,
    entity: &'a str,
    currency: &'a str,
    period: &'a corpospec_types::common::Period,
    report: Report,
}

#[derive(Default, Serialize)]
struct Report {
    compared_metrics: Vec<&'static str>,
    divergences: Vec<Difference>,
    has_critical: bool,
    has_important: bool,
}

#[derive(Serialize)]
struct Difference {
    metric: &'static str,
    projected: f64,
    actual: f64,
    deviation_pct: Option<f64>,
    severity: DivergenceSeverity,
}

impl Report {
    fn compare(
        &mut self,
        metric: &'static str,
        projected: Option<f64>,
        actual: Option<f64>,
        threshold: f64,
    ) -> Result<()> {
        let (Some(projected), Some(actual)) = (projected, actual) else {
            return Ok(());
        };
        ensure!(
            projected.is_finite() && actual.is_finite(),
            "Invalid statement amount."
        );
        self.compared_metrics.push(metric);
        let delta = actual - projected;
        if delta.abs() <= threshold * projected.abs() {
            return Ok(());
        }
        // A zero projection has no percentage denominator. Still flag changes.
        let deviation_pct = (projected != 0.).then(|| delta / projected.abs() * 100.);
        ensure!(
            deviation_pct.is_none_or(f64::is_finite),
            "Deviation exceeds the numeric range."
        );
        let severity = match metric {
            "revenue" if delta < 0. => DivergenceSeverity::Critical,
            "expenses" if delta < 0. => DivergenceSeverity::Informational,
            _ => DivergenceSeverity::Important,
        };
        self.has_critical |= severity == DivergenceSeverity::Critical;
        self.has_important |= severity == DivergenceSeverity::Important;
        self.divergences.push(Difference {
            metric,
            projected,
            actual,
            deviation_pct,
            severity,
        });
        Ok(())
    }
}

fn compare(
    statements: &Statements,
    actual: &FinancialModel,
    forecast: &FinancialModel,
) -> Result<Report> {
    ensure!(
        forecast.currency == actual.currency,
        "Matching periods use different currencies. Convert explicitly before comparison."
    );
    let mut report = Report::default();
    let thresholds = DivergenceThresholds::default();
    if let (Some(p), Some(a)) = (&forecast.income_statement, &actual.income_statement) {
        report.compare(
            "revenue",
            Some(p.revenue),
            Some(a.revenue),
            thresholds.revenue_pct,
        )?;
        report.compare(
            "expenses",
            Some(p.cost_of_revenue + p.operating_expenses.total()),
            Some(a.cost_of_revenue + a.operating_expenses.total()),
            thresholds.burn_rate_pct,
        )?;
    }
    let cash = |m: &FinancialModel| m.balance_sheet.as_ref()?.assets.cash_and_equivalents;
    let operating = |m: &FinancialModel| m.cash_flow.as_ref()?.operating;
    let headcount = |m: &FinancialModel| statements.headcounts.get(&m.id.0).copied().map(f64::from);
    report.compare(
        "closing_cash",
        cash(forecast),
        cash(actual),
        thresholds.burn_rate_pct,
    )?;
    report.compare(
        "operating_cash_flow",
        operating(forecast),
        operating(actual),
        thresholds.burn_rate_pct,
    )?;
    report.compare(
        "headcount",
        headcount(forecast),
        headcount(actual),
        thresholds.headcount_cost_pct,
    )?;
    Ok(report)
}

pub fn run(root: &Path, corpospec_dir_name: &str, format: OutputFormat) -> Result<()> {
    let statements = Records::open(root, corpospec_dir_name)?.statements(true)?;
    let mut actuals = BTreeMap::new();
    let mut forecasts = BTreeMap::new();
    let mut unmatched = BTreeSet::new();
    for model in &statements.models {
        if model.id.0 == "financials/model" {
            continue;
        }
        let (start, end) = financial::bounds(model)?;
        let key = (start, end, model.period.end.is_some(), &model.entity.0);
        unmatched.insert(&model.id.0);
        if model.id.0.starts_with("financials/actuals/") {
            ensure!(
                actuals.insert(key, model).is_none(),
                "Multiple actual statements cover the same entity and period."
            );
        } else {
            forecasts.entry(key).or_insert_with(Vec::new).push(model);
        }
    }
    let mut periods = Vec::new();
    for (key, actual) in &actuals {
        let Some(scenarios) = forecasts.get(key) else {
            continue;
        };
        for forecast in scenarios {
            let report = compare(&statements, actual, forecast)?;
            if report.compared_metrics.is_empty() {
                continue;
            }
            unmatched.remove(&actual.id.0);
            unmatched.remove(&forecast.id.0);
            periods.push(Comparison {
                actual: &actual.id.0,
                forecast: &forecast.id.0,
                period: &actual.period,
                currency: &actual.currency.0,
                entity: &actual.entity.0,
                report,
            });
        }
    }
    let status = if periods.is_empty() {
        "no_comparable_periods"
    } else if unmatched.is_empty() {
        "compared"
    } else {
        "partial"
    };
    let total_divergences: usize = periods.iter().map(|p| p.report.divergences.len()).sum();
    let has_critical = periods.iter().any(|p| p.report.has_critical);
    if !matches!(format, OutputFormat::Text) {
        return output::render(
            &serde_json::json!({"periods":periods,"total_divergences":total_divergences,
            "has_critical":has_critical,"status":status,"unmatched":unmatched}),
            format,
        );
    }
    println!("{}", "Divergence Analysis".bold());
    if periods.is_empty() {
        println!(
            "  No comparable periods. Supply actuals and forecasts for the same entity and dates with common metrics."
        );
    }
    println!(
        "  {} comparisons · {} divergences · {} unmatched statements",
        periods.len(),
        total_divergences,
        unmatched.len()
    );
    for period in periods {
        println!(
            "  {} · {} vs {} · {}",
            period.currency,
            period.actual,
            period.forecast,
            period.report.compared_metrics.join(", ")
        );
        for d in period.report.divergences {
            let amount = d
                .deviation_pct
                .map_or_else(|| "zero forecast".into(), |pct| format!("{pct:+.1}%"));
            println!(
                "    [{:?}] {}  forecast {:.2}, actual {:.2} ({amount})",
                d.severity, d.metric, d.projected, d.actual
            );
        }
    }
    Ok(())
}
