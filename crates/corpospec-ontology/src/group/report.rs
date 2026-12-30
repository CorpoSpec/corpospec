use super::{Group, Result, Transfer, Version};
use crate::flow::{Delivery, Finding, Flow, FlowError, MAX_AMOUNT, Run, Step};
use serde::Serialize;
use std::collections::BTreeMap;

/// Balances keyed first by stock ID and then by unit. Never imply conversion.
type Totals = BTreeMap<String, BTreeMap<String, u64>>;

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub id: String,
    pub period_unit: String,
    pub units: BTreeMap<String, String>,
    pub runs: Vec<GroupRun>,
}

#[derive(Debug, Serialize)]
pub struct GroupRun {
    pub scenario: String,
    pub periods: Vec<GroupPeriod>,
    pub checks: Vec<Finding>,
    pub pending: Vec<Delivery>,
}

#[derive(Debug, Serialize)]
pub struct GroupPeriod {
    pub period: u32,
    pub balances: BTreeMap<String, u64>,
    pub steps: Vec<Step>,
    pub transfers: Vec<Movement>,
    pub consolidated: Totals,
}

#[derive(Debug, Serialize)]
pub struct Movement {
    pub id: String,
    pub from: String,
    pub to: String,
    pub limit: u64,
    pub batches: u64,
    pub sent: BTreeMap<String, u64>,
    pub received: BTreeMap<String, u64>,
    pub shortages: Vec<String>,
}

fn label(name: &str) -> String {
    name.replacen("--", ".", 1)
}

impl Report {
    /// A valid simulation may have failed business checks.
    pub fn passed(&self) -> bool {
        self.runs.iter().all(|r| r.checks.iter().all(|c| c.passed))
    }

    pub(super) fn from_runs(group: &Group, joint: &Flow, runs: Vec<Run>) -> Result<Self> {
        let mut report = Report {
            version: group.version,
            id: group.id.clone(),
            period_unit: joint.period_unit.clone(),
            units: joint
                .stocks
                .iter()
                .map(|s| (label(&s.id), s.unit.clone()))
                .collect(),
            runs: Vec::new(),
        };
        let local_count = joint.rules.len() - group.transfers.len();
        for mut run in runs {
            for c in &mut run.checks {
                c.stock = label(&c.stock);
            }
            for d in &mut run.pending {
                d.stock = label(&d.stock);
                d.rule = label(&d.rule);
            }
            let mut periods = Vec::new();
            for mut day in run.periods {
                let mut balances = BTreeMap::new();
                let mut consolidated = Totals::new();
                for (id, value) in day.balances {
                    let qualified = label(&id);
                    let (_, stock) = qualified
                        .split_once('.')
                        .ok_or_else(|| FlowError::Invalid("unqualified balance".into()))?;
                    let total = consolidated
                        .entry(stock.to_owned())
                        .or_default()
                        .entry(report.units[&qualified].clone())
                        .or_default();
                    *total = total
                        .checked_add(value)
                        .filter(|sum| *sum <= MAX_AMOUNT)
                        .ok_or_else(|| FlowError::Overflow(format!("consolidated {stock}")))?;
                    balances.insert(qualified, value);
                }
                for step in &mut day.steps {
                    step.rule = label(&step.rule);
                    for stock in step.shortages.iter_mut().chain(&mut step.unmet) {
                        *stock = label(stock);
                    }
                }
                // Transfers follow local operations in the joint program. Keep
                // them in a separate audit trail, never in external production.
                let transfers = day
                    .steps
                    .drain(local_count..)
                    .zip(&group.transfers)
                    .map(|(step, terms)| Movement::settled(step, terms))
                    .collect();
                periods.push(GroupPeriod {
                    period: day.period,
                    balances,
                    steps: day.steps,
                    transfers,
                    consolidated,
                });
            }
            report.runs.push(GroupRun {
                scenario: run.scenario,
                periods,
                checks: run.checks,
                pending: run.pending,
            });
        }
        Ok(report)
    }
}

impl Movement {
    fn settled(step: Step, terms: &Transfer) -> Self {
        // The engine has checked every output's product against MAX_AMOUNT.
        let quantities = |legs: &[super::Leg]| {
            legs.iter()
                .map(|leg| (leg.stock.clone(), leg.amount * step.batches))
                .collect()
        };
        Self {
            id: step.rule,
            from: terms.from.clone(),
            to: terms.to.clone(),
            limit: step.limit,
            batches: step.batches,
            sent: quantities(&terms.send),
            received: quantities(&terms.receive),
            shortages: step.shortages,
        }
    }
}
