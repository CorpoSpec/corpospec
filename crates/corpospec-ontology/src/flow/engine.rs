use super::calculation::Expression;
use std::collections::{BTreeMap, BTreeSet};

use super::{
    Amount, Delivery, Fact, Finding, Flow, FlowError, MAX_AMOUNT, Period, Port, Run, Scenario, Step,
};
use FlowError::{Budget, Invalid, Overflow};

const MAX_PERIODS: u32 = 3660;

impl Flow {
    /// Run a self-contained program. An unresolved company input is an error.
    pub fn run(&self) -> Result<Vec<Run>, FlowError> {
        self.run_with(|_| Err("provide a company fact resolver".into()))
    }

    /// Take one snapshot of each distinct input across all scenarios. The resolver
    /// is the host's read boundary. The engine has no implicit file or clock access.
    pub fn run_with(
        &self,
        mut resolve: impl FnMut(&Fact) -> Result<u64, String>,
    ) -> Result<Vec<Run>, FlowError> {
        self.validate_shape()?;
        let mut snapshot = BTreeMap::new();
        let mut bind = |fact: &Fact| {
            if let Some(value) = snapshot.get(fact) {
                return Ok(*value);
            }
            validate_fact(fact)?;
            if snapshot.len() >= 1024 {
                return Err(Budget);
            }
            let n = resolve(fact).map_err(|reason| FlowError::Binding {
                document: fact.document.clone(),
                pointer: fact.pointer.clone(),
                reason,
            })?;
            snapshot.insert(fact.clone(), n);
            Ok(n)
        };
        // Compile names to stock indices before allocating any runs. The only
        // indices used by the executor come from this declaration table.
        let indices: BTreeMap<_, _> = self
            .stocks
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.as_str(), i))
            .collect();
        let index = |name: &str| {
            identifier(name)?;
            indices
                .get(name)
                .copied()
                .ok_or_else(|| Invalid(format!("unknown stock {name}")))
        };
        let limits = self
            .rules
            .iter()
            .map(|r| Expression::compile(&r.limit, Some(&indices), &mut bind))
            .collect::<Result<Vec<_>, _>>()?;
        let mut amount =
            |source: &Amount| Expression::compile(source, None, &mut bind)?.evaluate(&[]);
        let opening = self
            .stocks
            .iter()
            .map(|s| amount(&s.opening))
            .collect::<Result<Vec<_>, _>>()?;
        let mut operations = Vec::new();
        for (rule, limit) in self.rules.iter().zip(limits) {
            if rule.inputs.is_empty() && rule.outputs.is_empty() {
                return Err(Invalid(format!("rule {} has no ports", rule.id)));
            }
            if rule.delay > MAX_PERIODS || (rule.delay > 0 && rule.outputs.is_empty()) {
                return Err(Invalid(format!("invalid delay on {}", rule.id)));
            }
            let mut ports = |ports: &[Port]| {
                let mut seen = BTreeSet::new();
                ports
                    .iter()
                    .map(|port| {
                        let i = index(&port.stock)?;
                        let n = amount(&port.amount)?;
                        if !seen.insert(i) || n == 0 {
                            return Err(Invalid(format!(
                                "duplicate or zero port {} on {}",
                                port.stock, rule.id
                            )));
                        }
                        Ok((i, n))
                    })
                    .collect::<Result<Vec<_>, _>>()
            };
            let inputs = ports(&rule.inputs)?;
            let outputs = ports(&rule.outputs)?;
            let mut conditions = Vec::new();
            let mut seen = BTreeSet::new();
            for condition in &rule.conditions {
                let i = index(&condition.stock)?;
                if !seen.insert(i) {
                    return Err(Invalid(format!("duplicate condition on {}", rule.id)));
                }
                conditions.push(Bounds::new(i, &condition.min, &condition.max, &mut amount)?);
            }
            operations.push(Operation {
                id: &rule.id,
                limit,
                delay: rule.delay,
                inputs,
                outputs,
                conditions,
            });
        }
        let mut runs = Vec::new();
        for scenario in &self.scenarios {
            let mut schedule = Schedule::default();
            for event in &scenario.events {
                check_period(event.period, scenario)?;
                schedule
                    .inflows
                    .entry(event.period)
                    .or_default()
                    .push((index(&event.stock)?, amount(&event.add)?));
            }
            for check in &scenario.checks {
                check_period(check.period, scenario)?;
                let bounds =
                    Bounds::new(index(&check.stock)?, &check.min, &check.max, &mut amount)?;
                schedule
                    .checks
                    .entry(check.period)
                    .or_default()
                    .push(bounds);
            }
            runs.push(self.execute(scenario, &opening, &operations, schedule)?);
        }
        Ok(runs)
    }

    pub(crate) fn validate_shape(&self) -> Result<(), FlowError> {
        identifier(&self.id)?;
        identifier(&self.period_unit)?;
        unique(self.stocks.iter().map(|s| s.id.as_str()), "stocks", 512)?;
        unique(self.rules.iter().map(|r| r.id.as_str()), "rules", 512)?;
        unique(
            self.scenarios.iter().map(|s| s.id.as_str()),
            "scenarios",
            64,
        )?;
        for stock in &self.stocks {
            identifier(&stock.unit)?;
        }
        // Limit both runtime work and trace size, even for syntactically small programs.
        let mut remaining = 200_000_usize;
        let mut width = self.stocks.len() + self.rules.len();
        for rule in &self.rules {
            if let Amount::Calculation(code) = &rule.limit {
                width = width.saturating_add(code.calc.len());
            }
            width = width
                .saturating_add(rule.inputs.len())
                .saturating_add(rule.outputs.len())
                .saturating_add(rule.conditions.len());
        }
        for scenario in &self.scenarios {
            if !(1..=MAX_PERIODS).contains(&scenario.periods) {
                return Err(Invalid(format!(
                    "periods must be between 1 and {MAX_PERIODS}"
                )));
            }
            let periods = usize::try_from(scenario.periods).map_err(|_| Budget)?;
            remaining = remaining
                .checked_sub(periods.saturating_mul(width))
                .and_then(|n| n.checked_sub(scenario.events.len()))
                .and_then(|n| n.checked_sub(scenario.checks.len()))
                .ok_or(Budget)?;
        }
        Ok(())
    }

    fn execute(
        &self,
        scenario: &Scenario,
        opening: &[u64],
        operations: &[Operation<'_>],
        mut schedule: Schedule,
    ) -> Result<Run, FlowError> {
        let mut run = Run {
            scenario: scenario.id.clone(),
            periods: Vec::new(),
            checks: Vec::new(),
            pending: Vec::new(),
        };
        let mut balances = opening.to_vec();
        let stock_id = |i: usize| self.stocks[i].id.clone();
        for period in 1..=scenario.periods {
            for (i, s) in self.stocks.iter().enumerate() {
                if s.renew {
                    balances[i] = opening[i];
                }
            }
            for (i, n) in schedule.inflows.remove(&period).unwrap_or_default() {
                balances[i] = exact(balances[i] + n, &self.stocks[i].id)?;
            }
            let mut steps = Vec::new();
            for op in operations {
                let unmet: Vec<_> = op
                    .conditions
                    .iter()
                    .filter(|b| !b.matches(&balances))
                    .map(|b| stock_id(b.index))
                    .collect();
                let limit = if unmet.is_empty() {
                    op.limit.evaluate(&balances)?
                } else {
                    0
                };
                let mut batches = limit;
                for &(i, n) in &op.inputs {
                    batches = batches.min(balances[i] / n);
                }
                let mut shortages = Vec::new();
                if unmet.is_empty() {
                    for &(i, n) in &op.inputs {
                        // Batches are bounded by available whole inputs, so this cannot underflow.
                        balances[i] -= batches * n;
                        if batches < limit && balances[i] < n {
                            shortages.push(stock_id(i));
                        }
                    }
                }
                if batches > 0 {
                    for &(i, n) in &op.outputs {
                        let amount = exact(
                            batches
                                .checked_mul(n)
                                .ok_or_else(|| Overflow(stock_id(i)))?,
                            &self.stocks[i].id,
                        )?;
                        let due = period + op.delay;
                        if op.delay == 0 {
                            balances[i] = exact(balances[i] + amount, &self.stocks[i].id)?;
                        } else if due <= scenario.periods {
                            schedule.inflows.entry(due).or_default().push((i, amount));
                        } else {
                            run.pending.push(Delivery {
                                period: due,
                                rule: op.id.into(),
                                stock: stock_id(i),
                                amount,
                            });
                        }
                    }
                }
                steps.push(Step {
                    rule: op.id.into(),
                    limit,
                    batches,
                    shortages,
                    unmet,
                });
            }
            for bounds in schedule.checks.remove(&period).unwrap_or_default() {
                run.checks.push(Finding {
                    period,
                    stock: stock_id(bounds.index),
                    min: bounds.min,
                    max: bounds.max,
                    actual: balances[bounds.index],
                    passed: bounds.matches(&balances),
                });
            }
            run.periods.push(Period {
                period,
                steps,
                balances: balances
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (stock_id(i), *n))
                    .collect(),
            });
        }
        Ok(run)
    }
}

struct Operation<'a> {
    id: &'a str,
    limit: Expression,
    delay: u32,
    inputs: Vec<(usize, u64)>,
    outputs: Vec<(usize, u64)>,
    conditions: Vec<Bounds>,
}

#[derive(Default)]
struct Schedule {
    inflows: BTreeMap<u32, Vec<(usize, u64)>>,
    checks: BTreeMap<u32, Vec<Bounds>>,
}

struct Bounds {
    index: usize,
    min: Option<u64>,
    max: Option<u64>,
}

impl Bounds {
    fn new(
        index: usize,
        min: &Option<Amount>,
        max: &Option<Amount>,
        amount: &mut impl FnMut(&Amount) -> Result<u64, FlowError>,
    ) -> Result<Self, FlowError> {
        let min = min.as_ref().map(&mut *amount).transpose()?;
        let max = max.as_ref().map(amount).transpose()?;
        if (min.is_none() && max.is_none()) || min.zip(max).is_some_and(|(lo, hi)| lo > hi) {
            return Err(Invalid(
                "provide a minimum or maximum in ascending order".into(),
            ));
        }
        Ok(Self { index, min, max })
    }

    fn matches(&self, balances: &[u64]) -> bool {
        let value = balances[self.index];
        self.min.is_none_or(|n| value >= n) && self.max.is_none_or(|n| value <= n)
    }
}

fn check_period(period: u32, scenario: &Scenario) -> Result<(), FlowError> {
    if !(1..=scenario.periods).contains(&period) {
        return Err(Invalid(format!("period {period} outside {}", scenario.id)));
    }
    Ok(())
}

pub(crate) fn identifier(name: &str) -> Result<(), FlowError> {
    if name.is_empty()
        || name.len() > 64
        || name.starts_with('-')
        || name.ends_with('-')
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(Invalid(
            "use 1 to 64 ASCII letters, digits or internal hyphens for identifiers and units"
                .into(),
        ));
    }
    Ok(())
}

fn unique<'a>(
    names: impl ExactSizeIterator<Item = &'a str>,
    kind: &str,
    max: usize,
) -> Result<(), FlowError> {
    if names.len() == 0 || names.len() > max {
        return Err(Invalid(format!("expected 1 to {max} {kind}")));
    }
    let mut ids = BTreeSet::new();
    for name in names {
        identifier(name)?;
        if !ids.insert(name) {
            return Err(Invalid(format!("duplicate identifier {name} in {kind}")));
        }
    }
    Ok(())
}

pub(crate) fn path_ref(doc: &str) -> Result<(), FlowError> {
    if doc.len() > 256
        || !doc.contains('/')
        || doc.split('/').any(|p| {
            p.is_empty()
                || p.starts_with('-')
                || !p
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
    {
        return Err(Invalid("expected a local document PathRef".into()));
    }
    Ok(())
}

fn validate_fact(fact: &Fact) -> Result<(), FlowError> {
    path_ref(&fact.document)?;
    let ptr = &fact.pointer;
    if ptr.len() > 512
        || !ptr.starts_with('/')
        || ptr.chars().any(char::is_control)
        || ptr
            .match_indices('~')
            .any(|(i, _)| !matches!(ptr.as_bytes().get(i + 1), Some(b'0' | b'1')))
    {
        return Err(Invalid(
            "expected a JSON Pointer to a company quantity".into(),
        ));
    }
    Ok(())
}

// The sum of two exact-range operands fits in u64. Multiplication uses checked_mul.
fn exact(n: u64, name: &str) -> Result<u64, FlowError> {
    if n > MAX_AMOUNT {
        return Err(Overflow(name.into()));
    }
    Ok(n)
}
