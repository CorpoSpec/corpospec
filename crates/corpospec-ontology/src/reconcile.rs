//! Reconcile one scenario's stock movements against a plan and an independent ledger.
//! See RECONCILE.md for the signed amount convention and evidence requirements.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::flow::{
    Amount, Fact, Flow, FlowError, MAX_AMOUNT, Port, Run, Scenario,
    calculation::Expression,
    engine::{identifier, path_ref},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Flow(#[from] FlowError),
    #[error("invalid ledger: {0}")]
    Invalid(&'static str),
    #[error("ledger amount or gross total exceeds the exact integer range")]
    Overflow,
}

use Error::Invalid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.reconcile/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub version: Version,
    pub flow: String,
    pub scenario: String,
    pub entity: String,
    pub account: String,
    pub unit: String,
    pub stock: String,
    pub expected: Vec<Expected>,
    pub recorded: Vec<Recorded>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Expected {
    pub id: String,
    pub period: u32,
    pub amount: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Recorded {
    pub id: String,
    pub expected_id: String,
    pub entity: String,
    pub account: String,
    pub unit: String,
    pub period: u32,
    pub amount: i64,
    pub evidence: String,
}

#[derive(Debug, Serialize)]
pub struct Report<'a> {
    pub version: Version,
    pub flow: &'a str,
    pub scenario: &'a str,
    pub entity: &'a str,
    pub account: &'a str,
    pub unit: &'a str,
    pub stock: &'a str,
    pub period_unit: String,
    pub periods: Vec<Period>,
    pub lines: Vec<Line<'a>>,
    passed: bool,
}

impl Report<'_> {
    /// All projected, planned and observed gross movements and individual lines agree.
    pub fn passed(&self) -> bool {
        self.passed
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub inflow: u64,
    pub outflow: u64,
}

#[derive(Debug, Default, Serialize)]
pub struct Period {
    pub period: u32,
    pub projected: Totals,
    pub expected: Totals,
    pub recorded: Totals,
}

#[derive(Debug, Default, Serialize)]
pub struct Line<'a> {
    pub id: &'a str,
    pub expected: Option<&'a Expected>,
    pub recorded: Vec<&'a Recorded>,
    pub differences: Vec<Difference>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Difference {
    Missing,
    Extra,
    Timing,
    Direction,
    Amount,
}

impl Line<'_> {
    fn compare(&mut self) {
        let Some(expected) = self.expected else {
            self.differences.push(Difference::Extra);
            return;
        };
        if self.recorded.is_empty() {
            self.differences.push(Difference::Missing);
            return;
        }
        if self.recorded.iter().any(|r| r.period != expected.period) {
            self.differences.push(Difference::Timing);
        }
        if self
            .recorded
            .iter()
            .any(|r| r.amount.signum() != expected.amount.signum())
        {
            self.differences.push(Difference::Direction);
        }
        // The row count and exact integer bound keep the sum well within i128.
        let sum: i128 = self.recorded.iter().map(|r| i128::from(r.amount)).sum();
        if sum != i128::from(expected.amount) {
            self.differences.push(Difference::Amount);
        }
    }
}

pub(crate) fn add(target: &mut u64, quantity: u64) -> Result<(), Error> {
    *target = target
        .checked_add(quantity)
        .filter(|n| *n <= MAX_AMOUNT)
        .ok_or(Error::Overflow)?;
    Ok(())
}

impl Totals {
    fn post(&mut self, amount: i64) -> Result<(), Error> {
        match amount {
            0 => Err(Invalid("omit zero-value entries")),
            1.. => add(&mut self.inflow, amount.unsigned_abs()),
            _ => add(&mut self.outflow, amount.unsigned_abs()),
        }
    }
}

type Periods = BTreeMap<u32, Period>;

fn at(periods: &mut Periods, period: u32) -> Result<&mut Period, Error> {
    periods
        .get_mut(&period)
        .ok_or(Invalid("posting outside the scenario horizon"))
}

impl Ledger {
    /// Reconcile a self-contained Flow against the complete statement.
    pub fn reconcile(&self, flow: &Flow) -> Result<Report<'_>, Error> {
        self.reconcile_with(flow, |_| Err("provide a company fact resolver".into()))
    }

    /// Resolve once per distinct fact, including when reconstructing gross movements.
    pub fn reconcile_with(
        &self,
        flow: &Flow,
        mut resolve: impl FnMut(&Fact) -> Result<u64, String>,
    ) -> Result<Report<'_>, Error> {
        flow.validate_shape()?;
        if self.expected.len().saturating_add(self.recorded.len()) > 10_000 {
            return Err(Invalid("use at most 10,000 entries per ledger"));
        }
        path_ref(&self.entity)?;
        path_ref(&self.account)?;
        if !self.entity.starts_with("entity/") || self.flow != flow.id {
            return Err(Invalid("check the entity and flow"));
        }
        let stock = flow
            .stocks
            .iter()
            .find(|s| s.id == self.stock)
            .ok_or(Invalid("unknown stock"))?;
        if stock.renew || stock.unit != self.unit {
            return Err(Invalid("select a non-renewing stock with the ledger unit"));
        }
        let scenario = flow
            .scenarios
            .iter()
            .find(|s| s.id == self.scenario)
            .ok_or(Invalid("unknown scenario"))?;
        let mut periods: Periods = (1..=scenario.periods)
            .map(|period| {
                (
                    period,
                    Period {
                        period,
                        ..Period::default()
                    },
                )
            })
            .collect();
        let lines = match_lines(
            &self.entity,
            &self.account,
            &self.unit,
            &self.expected,
            &self.recorded,
            &mut periods,
        )?;

        let mut facts = BTreeMap::new();
        let runs = flow.run_with(|fact| {
            let value = resolve(fact)?;
            facts.insert(fact.clone(), value);
            Ok(value)
        })?;
        let run = runs
            .iter()
            .find(|r| r.scenario == self.scenario)
            .ok_or(Invalid("unknown scenario"))?;
        if !run.passed() {
            return Err(Invalid("the selected run failed its checks"));
        }
        self.project(flow, scenario, run, &facts, &mut periods)?;
        let passed = lines.iter().all(|l| l.differences.is_empty())
            && periods
                .values()
                .all(|p| p.expected == p.projected && p.recorded == p.expected);
        Ok(Report {
            version: self.version,
            flow: &self.flow,
            scenario: &self.scenario,
            entity: &self.entity,
            account: &self.account,
            unit: &self.unit,
            stock: &self.stock,
            period_unit: flow.period_unit.clone(),
            periods: periods.into_values().collect(),
            lines,
            passed,
        })
    }

    // Closing deltas can hide equal purchases and receipts. Reconstruct both
    // directions independently using the interpreter's actual batch counts.
    fn project(
        &self,
        flow: &Flow,
        scenario: &Scenario,
        run: &Run,
        facts: &BTreeMap<Fact, u64>,
        periods: &mut Periods,
    ) -> Result<(), Error> {
        let quantity = |amount: &Amount| {
            Expression::compile(amount, None, &mut |f| {
                facts
                    .get(f)
                    .copied()
                    .ok_or_else(|| FlowError::Invalid("missing run input".into()))
            })?
            .evaluate(&[])
        };
        for event in scenario.events.iter().filter(|e| e.stock == self.stock) {
            add(
                &mut at(periods, event.period)?.projected.inflow,
                quantity(&event.add)?,
            )?;
        }
        let port = |ports: &[Port]| {
            ports
                .iter()
                .find(|p| p.stock == self.stock)
                .map_or(Ok(0), |p| quantity(&p.amount))
        };
        for (index, rule) in flow.rules.iter().enumerate() {
            let debit = port(&rule.inputs)?;
            let credit = port(&rule.outputs)?;
            for period in &run.periods {
                let batches = period.steps[index].batches;
                let total = |n: u64| n.checked_mul(batches).ok_or(Error::Overflow);
                add(
                    &mut at(periods, period.period)?.projected.outflow,
                    total(debit)?,
                )?;
                // Only outputs delivered inside the selected window are posted.
                if let Some(arrival) = periods.get_mut(&(period.period + rule.delay)) {
                    add(&mut arrival.projected.inflow, total(credit)?)?;
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn match_lines<'a>(
    entity: &str,
    account: &str,
    unit: &str,
    expected: &'a [Expected],
    recorded: &'a [Recorded],
    periods: &mut Periods,
) -> Result<Vec<Line<'a>>, Error> {
    let mut lines = BTreeMap::new();
    for row in expected {
        identifier(&row.id)?;
        let line = Line {
            id: &row.id,
            expected: Some(row),
            ..Line::default()
        };
        if lines.insert(&row.id, line).is_some() {
            return Err(Invalid("duplicate expectation ID"));
        }
        at(periods, row.period)?.expected.post(row.amount)?;
    }
    let mut ids = BTreeSet::new();
    let mut evidence = BTreeSet::new();
    for row in recorded {
        if row.entity != entity || row.account != account || row.unit != unit {
            return Err(Invalid(
                "recorded entity, account or unit differs from ledger scope",
            ));
        }
        identifier(&row.id)?;
        identifier(&row.expected_id)?;
        path_ref(&row.evidence)?;
        if !ids.insert(&row.id) || !evidence.insert(&row.evidence) {
            return Err(Invalid("duplicate recorded ID or evidence"));
        }
        at(periods, row.period)?.recorded.post(row.amount)?;
        lines
            .entry(&row.expected_id)
            .or_insert_with(|| Line {
                id: &row.expected_id,
                ..Line::default()
            })
            .recorded
            .push(row);
    }
    for line in lines.values_mut() {
        line.compare();
    }
    Ok(lines.into_values().collect())
}

/// Structural JSON Schema for the ledger profile.
#[cfg(feature = "schema")]
pub fn schema() -> impl Serialize {
    schemars::schema_for!(Ledger)
}
