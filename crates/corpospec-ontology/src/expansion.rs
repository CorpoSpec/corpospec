//! Evaluate a local sales and treasury policy. See EXPANSION.md.
//! The selected scenario emits expected cash movements only if every gate passes.
use crate::{
    close::{Posting, date, valid_currency, valid_entity, valid_id},
    flow::{MAX_AMOUNT, engine::path_ref},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid expansion program. {0}")]
    Invalid(&'static str),
    #[error("Expansion arithmetic exceeds the exact integer range.")]
    Overflow,
}
type Result<T> = std::result::Result<T, Error>;
use Error::{Invalid, Overflow};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.expansion/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Expansion {
    pub version: Version,
    pub id: String,
    pub reviewed_on: String,
    pub parent: Location,
    pub local: Location,
    pub selected: String,
    pub gates: Vec<Gate>,
    pub policy: Policy,
    pub periods: Vec<Period>,
    pub scenarios: Vec<Scenario>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub entity: String,
    pub country: String,
    pub account: String,
    pub currency: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Operate,
    Registered,
    Remit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Gate {
    pub id: String,
    pub phase: Phase,
    pub owner: String,
    pub windows: Vec<Window>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub approved_on: String,
    pub from: String,
    pub through: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub evidence: String,
    pub opening_cash: u64,
    pub opening_sales: u64,
    pub opening_orders: u64,
    /// Reaching either supplied threshold applies the registered policy to the entire period.
    pub sales_threshold: Option<u64>,
    pub orders_threshold: Option<u64>,
    pub before: Tax,
    pub after: Tax,
    pub processor_bps: u64,
    pub per_order_fee: u64,
    pub fx_fee_bps: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Treatment {
    NoCollection,
    Exclusive,
    Inclusive,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Tax {
    pub treatment: Treatment,
    pub rate_bps: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Period {
    pub id: String,
    pub from: String,
    pub through: String,
    /// Quoted local minor units for one order before any exclusive tax.
    pub price: u64,
    pub unit_cost: u64,
    pub fixed_cost: u64,
    pub quote: Option<Quote>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub from_currency: String,
    pub to_currency: String,
    /// Parent minor units per local minor unit.
    pub numerator: u64,
    pub denominator: u64,
    pub issued_on: String,
    pub valid_through: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub orders: Vec<Orders>,
    pub reserve: u64,
    pub remit_bps: u64,
    pub minimum_contribution: i64,
    pub minimum_receipts: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Orders {
    pub period: String,
    pub quantity: u64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub id: String,
    pub reviewed_on: String,
    pub parent: Location,
    pub local: Location,
    pub selected: String,
    pub policy: Policy,
    pub quotes: BTreeMap<String, Quote>,
    pub readiness: Vec<Readiness>,
    pub passed: bool,
    pub scenarios: Vec<Outcome>,
    pub postings: Vec<Posting>,
}

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub period: String,
    pub gate: String,
    pub owner: String,
    pub phase: Phase,
    pub first_missing: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub id: String,
    pub passed: bool,
    pub holds: Vec<String>,
    /// Operating contribution before treasury fees, in local minor units.
    pub contribution: i64,
    pub closing_cash: i64,
    /// Total received in parent minor units.
    pub receipts: u64,
    pub periods: Vec<Projection>,
}

#[derive(Debug, Serialize)]
pub struct Projection {
    pub period: String,
    pub through: String,
    pub orders: u64,
    pub cumulative_sales: u64,
    pub cumulative_orders: u64,
    pub registered: bool,
    pub treatment: Treatment,
    pub gross_receipts: u64,
    pub tax: u64,
    pub processor: u64,
    pub cost: u64,
    pub contribution: i64,
    pub fx_fee: u64,
    pub remitted: u64,
    pub parent_receipt: u64,
    pub closing_cash: i64,
    pub rounding: Vec<Rounding>,
}

#[derive(Debug, Serialize)]
pub struct Rounding {
    pub item: Calculation,
    pub remainder: u64,
    pub denominator: u64,
    pub rounded_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Calculation {
    OrderTax,
    OrderProcessor,
    RemittanceLimit,
    FxFee,
    ParentReceipt,
}

const BPS: u64 = 10_000;

fn exact(n: u64) -> Result<u64> {
    (n <= MAX_AMOUNT).then_some(n).ok_or(Overflow)
}

fn signed(n: i64) -> Result<i64> {
    exact(n.unsigned_abs())?;
    Ok(n)
}

fn times(n: u64, units: u64) -> Result<u64> {
    exact(n.checked_mul(units).ok_or(Overflow)?)
}

// All operands are bounded on entry, and two u64 factors fit in u128.
// Round to nearest, ties to even. Never round a treasury limit upwards.
fn rate(
    n: u64,
    numerator: u64,
    denominator: u64,
    item: Calculation,
    log: &mut Vec<Rounding>,
) -> Result<u64> {
    let product = u128::from(n) * u128::from(numerator);
    let whole = product / u128::from(denominator);
    let remainder = (product % u128::from(denominator)) as u64;
    let up = item != Calculation::RemittanceLimit
        && (2 * remainder > denominator || (2 * remainder == denominator && whole % 2 == 1));
    if remainder != 0 {
        log.push(Rounding {
            item,
            remainder,
            denominator,
            rounded_up: up,
        });
    }
    exact(u64::try_from(whole + u128::from(up)).map_err(|_| Overflow)?)
}

fn day(s: &str) -> Result<NaiveDate> {
    date(s).ok_or(Invalid("Use real YYYY-MM-DD dates."))
}

fn unique<'a>(names: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for id in names {
        if !valid_id(id) || !seen.insert(id) {
            return Err(Invalid("Use distinct simple IDs within each collection."));
        }
    }
    Ok(())
}

impl Expansion {
    pub fn run(&self) -> Result<Report> {
        self.validate()?;
        // Coverage depends on dates alone. Compute it once for all scenarios.
        let mut readiness = Vec::new();
        for period in &self.periods {
            for gate in &self.gates {
                let from = if gate.phase == Phase::Remit {
                    &period.through
                } else {
                    &period.from
                };
                readiness.push(Readiness {
                    period: period.id.clone(),
                    gate: gate.id.clone(),
                    owner: gate.owner.clone(),
                    phase: gate.phase,
                    first_missing: gate.gap(from, &period.through, &self.reviewed_on)?,
                });
            }
        }
        let mut report = Report {
            version: self.version,
            id: self.id.clone(),
            reviewed_on: self.reviewed_on.clone(),
            parent: self.parent.clone(),
            local: self.local.clone(),
            selected: self.selected.clone(),
            policy: self.policy.clone(),
            quotes: self
                .periods
                .iter()
                .filter_map(|p| p.quote.clone().map(|q| (p.id.clone(), q)))
                .collect(),
            readiness,
            passed: false,
            scenarios: vec![],
            postings: vec![],
        };
        for scenario in &self.scenarios {
            let outcome = self.evaluate(scenario, &report.readiness)?;
            if self.selected == scenario.id && outcome.passed {
                report.passed = true;
                for line in &outcome.periods {
                    let mut post = |suffix: &str, location: &Location, amount: i64| {
                        if amount != 0 {
                            report.postings.push(Posting {
                                id: format!("{}-{}-{suffix}", self.id, line.period),
                                entity: location.entity.clone(),
                                account: location.account.clone(),
                                currency: location.currency.clone(),
                                date: line.through.clone(),
                                amount,
                            });
                        }
                    };
                    post("sales", &self.local, line.gross_receipts as i64);
                    post("tax", &self.local, -(line.tax as i64));
                    post("processor", &self.local, -(line.processor as i64));
                    post("cost", &self.local, -(line.cost as i64));
                    post("fx-fee", &self.local, -(line.fx_fee as i64));
                    post("remit", &self.local, -(line.remitted as i64));
                    post("receipt", &self.parent, line.parent_receipt as i64);
                }
            }
            report.scenarios.push(outcome);
        }
        Ok(report)
    }

    fn validate(&self) -> Result<()> {
        let as_of = day(&self.reviewed_on)?;
        if !valid_id(&self.id)
            || !(1..=120).contains(&self.periods.len())
            || !(1..=32).contains(&self.scenarios.len())
            || !(1..=64).contains(&self.gates.len())
        {
            return Err(Invalid(
                "Supply an ID, 1–120 periods, 1–32 scenarios and 1–64 gates.",
            ));
        }
        unique(self.periods.iter().map(|p| p.id.as_str()))?;
        unique(self.gates.iter().map(|g| g.id.as_str()))?;
        unique(self.scenarios.iter().map(|s| s.id.as_str()))?;
        if !self.scenarios.iter().any(|s| s.id == self.selected) {
            return Err(Invalid("Select a declared scenario."));
        }
        for l in [&self.local, &self.parent] {
            if !valid_entity(&l.entity)
                || !valid_id(&l.account)
                || !valid_currency(&l.currency)
                || l.country.len() != 2
                || !l.country.bytes().all(|c| c.is_ascii_uppercase())
            {
                return Err(Invalid(
                    "Check entity, account, country and currency codes.",
                ));
            }
        }
        if self.parent.entity == self.local.entity || self.parent.country == self.local.country {
            return Err(Invalid("Use distinct entities and countries."));
        }
        let p = &self.policy;
        if self.local.currency == self.parent.currency && p.fx_fee_bps != 0 {
            return Err(Invalid("Remove conversion fees for matching currencies."));
        }
        if p.sales_threshold.is_none() && p.orders_threshold.is_none() {
            return Err(Invalid("Set at least one registration threshold."));
        }
        for n in [
            p.opening_cash,
            p.opening_sales,
            p.opening_orders,
            p.per_order_fee,
            p.sales_threshold.unwrap_or(0),
            p.orders_threshold.unwrap_or(0),
        ] {
            exact(n)?;
        }
        for tax in [p.before, p.after] {
            if (tax.treatment == Treatment::NoCollection) != (tax.rate_bps == 0)
                || tax.rate_bps > BPS
            {
                return Err(Invalid(
                    "Use zero only with no_collection, otherwise 1–10000 tax basis points.",
                ));
            }
        }
        if p.processor_bps > BPS || p.fx_fee_bps > BPS {
            return Err(Invalid("Fees cannot exceed 10000 basis points."));
        }
        let mut evidence = BTreeSet::new();
        let mut record = |path: &str| {
            if path_ref(path).is_err() || !evidence.insert(path.to_owned()) {
                return Err(Invalid(
                    "Each policy, approval and FX quote needs a distinct evidence PathRef.",
                ));
            }
            Ok(())
        };
        record(&p.evidence)?;
        for phase in [Phase::Operate, Phase::Registered, Phase::Remit] {
            if !self.gates.iter().any(|g| g.phase == phase) {
                return Err(Invalid(
                    "Declare readiness gates for operate, registered and remit.",
                ));
            }
        }
        for gate in &self.gates {
            if path_ref(&gate.owner).is_err() || gate.windows.len() > 64 {
                return Err(Invalid(
                    "Use an owner PathRef and up to 64 windows per gate.",
                ));
            }
            let mut last = None;
            for w in &gate.windows {
                let start = day(&w.from)?;
                let end = day(&w.through)?;
                if start > end
                    || last.is_some_and(|prev| prev > start)
                    || day(&w.approved_on)? > end
                {
                    return Err(Invalid(
                        "Order approval windows by start date and check their validity.",
                    ));
                }
                last = Some(start);
                record(&w.evidence)?;
            }
        }
        let mut last = None;
        for period in &self.periods {
            let start = day(&period.from)?;
            let end = day(&period.through)?;
            if start > end
                || last.is_some_and(|prev: NaiveDate| prev.succ_opt() != Some(start))
                || !valid_id(&format!("{}-{}-processor", self.id, period.id))
            {
                return Err(Invalid(
                    "Use contiguous periods and short IDs for generated postings.",
                ));
            }
            last = Some(end);
            exact(period.price)?;
            exact(period.unit_cost)?;
            exact(period.fixed_cost)?;
            if let Some(q) = &period.quote {
                record(&q.evidence)?;
                let issued = day(&q.issued_on)?;
                if self.local.currency == self.parent.currency
                    || q.from_currency != self.local.currency
                    || q.to_currency != self.parent.currency
                    || q.denominator == 0
                    || q.numerator == 0
                    || issued > as_of
                    || issued > end
                    || day(&q.valid_through)? < end
                {
                    return Err(Invalid(
                        "Check the FX direction, positive ratio and settlement-date validity.",
                    ));
                }
                exact(q.numerator)?;
                exact(q.denominator)?;
            }
        }
        Ok(())
    }

    fn evaluate(&self, scenario: &Scenario, readiness: &[Readiness]) -> Result<Outcome> {
        if scenario.remit_bps > BPS || scenario.orders.len() != self.periods.len() {
            return Err(Invalid(
                "Provide 0–10000 remittance basis points and one order count per period.",
            ));
        }
        exact(scenario.reserve)?;
        exact(scenario.minimum_receipts)?;
        signed(scenario.minimum_contribution)?;
        let p = &self.policy;
        let mut outcome = Outcome {
            id: scenario.id.clone(),
            passed: false,
            holds: vec![],
            contribution: 0,
            closing_cash: p.opening_cash as i64,
            receipts: 0,
            periods: vec![],
        };
        let mut cumulative_sales = p.opening_sales;
        let mut cumulative_orders = p.opening_orders;
        for ((period, volume), checks) in self
            .periods
            .iter()
            .zip(&scenario.orders)
            .zip(readiness.chunks_exact(self.gates.len()))
        {
            if volume.period != period.id {
                return Err(Invalid(
                    "Align order counts with the declared period IDs in order.",
                ));
            }
            let orders = exact(volume.quantity)?;
            cumulative_orders = exact(cumulative_orders + orders)?;
            cumulative_sales = exact(cumulative_sales + times(period.price, orders)?)?;
            let registered = p.sales_threshold.is_some_and(|t| cumulative_sales >= t)
                || p.orders_threshold.is_some_and(|t| cumulative_orders >= t);
            let rule = if registered { p.after } else { p.before };
            let mut rounding = vec![];
            let divisor = if rule.treatment == Treatment::Inclusive {
                BPS + rule.rate_bps
            } else {
                BPS
            };
            let per_tax = rate(
                period.price,
                rule.rate_bps,
                divisor,
                Calculation::OrderTax,
                &mut rounding,
            )?;
            let gross = exact(
                period.price
                    + if rule.treatment == Treatment::Exclusive {
                        per_tax
                    } else {
                        0
                    },
            )?;
            let gross_receipts = times(gross, orders)?;
            let tax = times(per_tax, orders)?;
            let per_fee = rate(
                gross,
                p.processor_bps,
                BPS,
                Calculation::OrderProcessor,
                &mut rounding,
            )?;
            let processor = times(exact(per_fee + p.per_order_fee)?, orders)?;
            let cost = exact(times(period.unit_cost, orders)? + period.fixed_cost)?;
            let contribution =
                signed(gross_receipts as i64 - tax as i64 - processor as i64 - cost as i64)?;
            outcome.contribution = signed(outcome.contribution + contribution)?;
            let available = signed(outcome.closing_cash + contribution)?;
            if available < scenario.reserve as i64 {
                outcome
                    .holds
                    .push(format!("{} falls below the local reserve", period.id));
            }
            let surplus = (available - scenario.reserve as i64).max(0) as u64;
            let release = rate(
                surplus,
                scenario.remit_bps,
                BPS,
                Calculation::RemittanceLimit,
                &mut rounding,
            )?;
            let fx_fee = rate(
                release,
                p.fx_fee_bps,
                BPS,
                Calculation::FxFee,
                &mut rounding,
            )?;
            let remitted = release - fx_fee;
            let parent_receipt = if release == 0 {
                0
            } else if self.local.currency == self.parent.currency {
                remitted
            } else {
                let q = period
                    .quote
                    .as_ref()
                    .ok_or(Invalid("A remittance requires a dated quote."))?;
                let receipt = rate(
                    remitted,
                    q.numerator,
                    q.denominator,
                    Calculation::ParentReceipt,
                    &mut rounding,
                )?;
                if receipt == 0 {
                    return Err(Invalid(
                        "A nonzero remittance cannot vanish in fees or rounding.",
                    ));
                }
                receipt
            };
            outcome.closing_cash = signed(available - release as i64)?;
            outcome.receipts = exact(outcome.receipts + parent_receipt)?;
            for check in checks {
                match check.phase {
                    Phase::Registered if !registered => continue,
                    Phase::Remit if release == 0 => continue,
                    _ => {}
                }
                if let Some(gap) = &check.first_missing {
                    outcome.holds.push(format!(
                        "{} missing coverage for {} from {gap}",
                        period.id, check.gate
                    ));
                }
            }
            outcome.periods.push(Projection {
                period: period.id.clone(),
                through: period.through.clone(),
                orders,
                cumulative_sales,
                cumulative_orders,
                registered,
                treatment: rule.treatment,
                gross_receipts,
                tax,
                processor,
                cost,
                contribution,
                fx_fee,
                remitted,
                parent_receipt,
                closing_cash: outcome.closing_cash,
                rounding,
            });
        }
        if outcome.contribution < scenario.minimum_contribution {
            outcome
                .holds
                .push("Below minimum operating contribution".into());
        }
        if outcome.receipts < scenario.minimum_receipts {
            outcome.holds.push("Below minimum parent receipts".into());
        }
        outcome.passed = outcome.holds.is_empty();
        Ok(outcome)
    }
}

impl Gate {
    fn gap(&self, from: &str, through: &str, reviewed: &str) -> Result<Option<String>> {
        let mut needed = day(from)?;
        let until = day(through)?;
        let mut intervals = Vec::new();
        for w in &self.windows {
            if w.approved_on.as_str() <= reviewed {
                intervals.push((day(w.from.as_str().max(&w.approved_on))?, day(&w.through)?));
            }
        }
        intervals.sort_unstable();
        for (start, end) in intervals {
            if start > needed {
                break;
            }
            if end >= until {
                return Ok(None);
            }
            if end >= needed {
                needed = end.succ_opt().ok_or(Overflow)?;
            }
        }
        Ok(Some(needed.to_string()))
    }
}
