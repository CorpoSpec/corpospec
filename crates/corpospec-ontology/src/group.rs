//! Compose self-contained value flows under distinct owners. See GROUP.md.

mod report;
pub use report::{GroupPeriod, GroupRun, Movement, Report};

use crate::flow::{
    Amount, Flow, FlowError, Instruction, MAX_AMOUNT, Port, Rule, Scenario, Stock,
    engine::{identifier, path_ref},
};
use crate::reconcile;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, FlowError>;
use FlowError::Invalid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.group/v1")]
    V1,
}

/// An entity's flow ID identifies its owner within this group.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub version: Version,
    pub id: String,
    pub entities: Vec<Flow>,
    pub transfers: Vec<Transfer>,
}

/// All legs settle together, once per period in declaration order.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    pub id: String,
    pub from: String,
    pub to: String,
    pub limit: u64,
    pub send: Vec<Leg>,
    #[serde(default)]
    pub receive: Vec<Leg>,
}

/// Both owners must carry the same stock in the same unit.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Leg {
    pub stock: String,
    pub amount: u64,
}

fn qualify(owner: &str, name: &str) -> String {
    format!("{owner}--{name}")
}

impl Group {
    /// Lower to a single portable flow. Identifiers are owner--local or a
    /// transfer ID. The flow engine checks values and arithmetic at execution.
    pub fn compile(&self) -> Result<Flow> {
        if !(2..=64).contains(&self.entities.len()) || !(1..=256).contains(&self.transfers.len()) {
            return Err(Invalid("expected 2–64 entities and 1–256 transfers".into()));
        }
        let first = &self.entities[0];
        first.validate_shape()?;
        let mut joint = Flow {
            version: first.version,
            id: self.id.clone(),
            period_unit: first.period_unit.clone(),
            stocks: vec![],
            rules: vec![],
            scenarios: first
                .scenarios
                .iter()
                .map(|s| Scenario {
                    id: s.id.clone(),
                    periods: s.periods,
                    events: vec![],
                    checks: vec![],
                })
                .collect(),
        };
        let mut owners = BTreeSet::new();
        for entity in &self.entities {
            entity.validate_shape()?;
            // Every owner must be addressable by a reconciliation ledger.
            path_ref(&format!("entity/{}", entity.id))?;
            if entity.id.contains("--") || !owners.insert(&entity.id) {
                return Err(Invalid(
                    "expected distinct entity IDs without double hyphens".into(),
                ));
            }
            if entity.period_unit != joint.period_unit
                || entity.scenarios.len() != joint.scenarios.len()
            {
                return Err(Invalid(
                    "align period units and scenarios across owners".into(),
                ));
            }
            append_local(&mut joint, entity)?;
        }
        let stocks: BTreeMap<_, _> = joint.stocks.iter().map(|s| (s.id.as_str(), s)).collect();
        for transfer in &self.transfers {
            if !owners.contains(&transfer.from) || !owners.contains(&transfer.to) {
                return Err(Invalid(
                    "both transfer counterparties must be declared entities".into(),
                ));
            }
            joint.rules.push(transfer.settlement(&stocks)?);
        }
        // Per-owner checks cannot substitute for bounding the combined trace.
        joint.validate_shape()?;
        Ok(joint)
    }

    /// Reconcile one owner's gross movements, including all intercompany legs.
    /// The ledger must name the same owner as its qualified stock.
    pub fn reconcile<'a>(
        &self,
        ledger: &'a reconcile::Ledger,
    ) -> std::result::Result<reconcile::Report<'a>, reconcile::Error> {
        let owner = ledger.stock.split_once("--").map(|(owner, _)| owner);
        if owner.is_none() || owner != ledger.entity.strip_prefix("entity/") {
            return Err(reconcile::Error::Invalid(
                "ledger entity must own the selected group stock",
            ));
        }
        ledger.reconcile(&self.compile()?)
    }

    /// Run all scenarios and reconcile closing balances by stock and unit.
    pub fn run(&self) -> Result<Report> {
        let joint = self.compile()?;
        Report::from_runs(self, &joint, joint.run()?)
    }
}

fn append_local(joint: &mut Flow, entity: &Flow) -> Result<()> {
    let own = |id: &str| qualify(&entity.id, id);
    let stocks: BTreeSet<_> = entity.stocks.iter().map(|s| s.id.as_str()).collect();
    let local = |stock: &mut String| -> Result<()> {
        if !stocks.contains(stock.as_str()) {
            return Err(Invalid(format!("unresolved local stock in {}", entity.id)));
        }
        *stock = own(stock);
        Ok(())
    };
    // An owner's program can refer only to its own stock names. Require
    // resolved input snapshots so a fact can never cross an owner boundary.
    let amount = |value: &mut Amount| -> Result<()> {
        let unbound = || Invalid("resolve company facts before composing owners".into());
        match value {
            Amount::Literal(_) => (),
            Amount::Fact(_) => return Err(unbound()),
            Amount::Calculation(code) => {
                for op in &mut code.calc {
                    match op {
                        Instruction::Fact { .. } => return Err(unbound()),
                        Instruction::Balance { balance } => local(balance)?,
                        _ => (),
                    }
                }
            }
        }
        Ok(())
    };
    for mut stock in entity.stocks.iter().cloned() {
        stock.id = own(&stock.id);
        amount(&mut stock.opening)?;
        joint.stocks.push(stock);
    }
    for mut rule in entity.rules.iter().cloned() {
        rule.id = own(&rule.id);
        amount(&mut rule.limit)?;
        for p in rule.inputs.iter_mut().chain(&mut rule.outputs) {
            local(&mut p.stock)?;
            amount(&mut p.amount)?;
        }
        for c in &mut rule.conditions {
            local(&mut c.stock)?;
            for bound in c.min.iter_mut().chain(&mut c.max) {
                amount(bound)?;
            }
        }
        joint.rules.push(rule);
    }
    for (s, combined) in entity.scenarios.iter().zip(&mut joint.scenarios) {
        if s.id != combined.id || s.periods != combined.periods {
            return Err(Invalid("align scenario IDs, order and horizons".into()));
        }
        for mut event in s.events.iter().cloned() {
            local(&mut event.stock)?;
            amount(&mut event.add)?;
            combined.events.push(event);
        }
        for mut check in s.checks.iter().cloned() {
            local(&mut check.stock)?;
            for bound in check.min.iter_mut().chain(&mut check.max) {
                amount(bound)?;
            }
            combined.checks.push(check);
        }
    }
    Ok(())
}

impl Transfer {
    fn settlement(&self, stocks: &BTreeMap<&str, &Stock>) -> Result<Rule> {
        identifier(&self.id)?;
        if self.id.contains("--")
            || self.from == self.to
            || self.send.is_empty()
            || self.limit > MAX_AMOUNT
        {
            return Err(Invalid(
                "check transfer ID, counterparties, limit and outgoing legs".into(),
            ));
        }
        let mut rule = Rule {
            id: self.id.clone(),
            limit: self.limit.into(),
            ..Rule::default()
        };
        let mut seen = BTreeSet::new();
        for (legs, src, dst) in [
            (&self.send, &self.from, &self.to),
            (&self.receive, &self.to, &self.from),
        ] {
            for leg in legs {
                identifier(&leg.stock)?;
                if !seen.insert(&leg.stock) || !(1..=MAX_AMOUNT).contains(&leg.amount) {
                    return Err(Invalid(
                        "expected distinct transfer stocks and positive amounts".into(),
                    ));
                }
                let port = |owner: &str| -> Result<&Stock> {
                    stocks
                        .get(qualify(owner, &leg.stock).as_str())
                        .copied()
                        .ok_or_else(|| Invalid(format!("unknown owner or stock on {}", self.id)))
                };
                let (debit, credit) = (port(src)?, port(dst)?);
                if debit.unit != credit.unit || debit.renew || credit.renew {
                    return Err(Invalid(format!(
                        "transfer {} requires matching units on persistent stocks",
                        self.id
                    )));
                }
                rule.inputs.push(Port {
                    stock: debit.id.clone(),
                    amount: leg.amount.into(),
                });
                rule.outputs.push(Port {
                    stock: credit.id.clone(),
                    amount: leg.amount.into(),
                });
            }
        }
        Ok(rule)
    }
}

/// Structural JSON Schema. Cross-entity constraints are checked on composition.
#[cfg(feature = "schema")]
pub fn schema() -> impl Serialize {
    schemars::schema_for!(Group)
}
