//! Reconcile independent native account statements against one stock.
//! See PORTFOLIO.md for units, quote provenance and rounding.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::flow::{
    Fact, Flow, MAX_AMOUNT,
    engine::{identifier, path_ref},
};
use crate::group::Group;
pub use crate::reconcile::Error;
use crate::reconcile::{self, Expected, Ledger, Line, Period, Recorded, Totals};
use Error::{Invalid, Overflow};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.portfolio/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Portfolio {
    pub version: Version,
    pub flow: String,
    pub scenario: String,
    pub entity: String,
    pub stock: String,
    /// Exact denomination of the projected stock.
    pub unit: String,
    pub accounts: Vec<Account>,
    pub quotes: Vec<Quote>,
}

/// Both lists use this account's native denomination.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub account: String,
    pub unit: String,
    pub expected: Vec<Expected>,
    pub recorded: Vec<Recorded>,
}

/// Base units per native unit, including any minor-unit scale.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub id: String,
    pub unit: String,
    pub period: u32,
    pub numerator: u64,
    pub denominator: u64,
    pub evidence: String,
}

#[derive(Debug, Serialize)]
pub struct Report<'a> {
    pub version: Version,
    pub flow: &'a str,
    pub scenario: &'a str,
    pub entity: &'a str,
    pub stock: &'a str,
    pub unit: &'a str,
    pub period_unit: String,
    /// Gross totals across accounts in the projected unit.
    pub periods: Vec<Period>,
    pub accounts: Vec<AccountReport<'a>>,
    pub quotes: &'a [Quote],
    passed: bool,
}

impl Report<'_> {
    /// Every native obligation and both base gross totals agree in every period.
    pub fn passed(&self) -> bool {
        self.passed
    }
}

#[derive(Debug, Serialize)]
pub struct AccountReport<'a> {
    pub account: &'a str,
    pub unit: &'a str,
    pub periods: Vec<AccountPeriod<'a>>,
    pub lines: Vec<Line<'a>>,
    pub passed: bool,
}

impl AccountReport<'_> {
    /// Native obligations match and no nonzero gross total vanished in conversion.
    pub fn passed(&self) -> bool {
        self.passed
    }
}

#[derive(Debug, Serialize)]
pub struct AccountPeriod<'a> {
    pub period: u32,
    pub quote: Option<&'a str>,
    pub expected: Totals,
    pub recorded: Totals,
    pub base_expected: Totals,
    pub base_recorded: Totals,
    pub rounding: Vec<Rounding>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Expected,
    Recorded,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Inflow,
    Outflow,
}

/// The fractional part before rounding equals remainder / denominator.
#[derive(Debug, Serialize)]
pub struct Rounding {
    pub side: Side,
    pub direction: Direction,
    pub remainder: u64,
    pub denominator: u64,
    pub rounded_up: bool,
}

type Rates<'a> = BTreeMap<(&'a str, u32), &'a Quote>;

impl Portfolio {
    pub fn reconcile(&self, flow: &Flow) -> Result<Report<'_>, Error> {
        self.reconcile_with(flow, |_| Err("provide a company fact resolver".into()))
    }

    /// Resolve each fact once across all accounts.
    pub fn reconcile_with(
        &self,
        flow: &Flow,
        resolve: impl FnMut(&Fact) -> Result<u64, String>,
    ) -> Result<Report<'_>, Error> {
        self.compare(
            self.scope()?.reconcile_with(flow, resolve)?.periods,
            &flow.period_unit,
        )
    }

    /// Require the declared entity to own the qualified group stock.
    pub fn reconcile_group(&self, group: &Group) -> Result<Report<'_>, Error> {
        let scope = self.scope()?;
        let projection = group.reconcile(&scope)?;
        self.compare(projection.periods, &projection.period_unit)
    }

    // Reuse the ledger's projection checks and full gross movement trace once.
    // Leave both lists empty until the native statements have been converted.
    fn scope(&self) -> Result<Ledger, Error> {
        if !(1..=64).contains(&self.accounts.len()) || self.quotes.len() > 10_000 {
            return Err(Invalid("use 1–64 accounts and at most 10,000 quotes"));
        }
        let mut rows = 0_usize;
        let mut names = BTreeSet::new();
        for a in &self.accounts {
            path_ref(&a.account)?;
            identifier(&a.unit)?;
            if !names.insert(&a.account) {
                return Err(Invalid("duplicate account"));
            }
            rows = rows
                .saturating_add(a.expected.len())
                .saturating_add(a.recorded.len());
            if rows > 10_000 {
                return Err(Invalid("use at most 10,000 entries across accounts"));
            }
        }
        Ok(Ledger {
            version: reconcile::Version::V1,
            flow: self.flow.clone(),
            scenario: self.scenario.clone(),
            entity: self.entity.clone(),
            stock: self.stock.clone(),
            unit: self.unit.clone(),
            account: self.accounts[0].account.clone(),
            expected: vec![],
            recorded: vec![],
        })
    }

    fn rates(&self, periods: usize) -> Result<Rates<'_>, Error> {
        let mut rates = Rates::new();
        let mut ids = BTreeSet::new();
        let mut evidence = BTreeSet::new();
        for q in &self.quotes {
            identifier(&q.id)?;
            path_ref(&q.evidence)?;
            if q.unit == self.unit || !self.accounts.iter().any(|a| a.unit == q.unit) {
                return Err(Invalid("quote a declared non-base account unit"));
            }
            if q.period == 0
                || q.period as usize > periods
                || !(1..=MAX_AMOUNT).contains(&q.numerator)
                || !(1..=MAX_AMOUNT).contains(&q.denominator)
            {
                return Err(Invalid("check the quote period and positive ratio"));
            }
            if !ids.insert(&q.id) || rates.insert((&q.unit, q.period), q).is_some() {
                return Err(Invalid("duplicate quote ID or unit and period"));
            }
            if !evidence.insert(&q.evidence) {
                return Err(Invalid("duplicate quote evidence"));
            }
        }
        for row in self.accounts.iter().flat_map(|a| &a.recorded) {
            if !evidence.insert(&row.evidence) {
                return Err(Invalid("duplicate portfolio evidence"));
            }
        }
        Ok(rates)
    }

    fn compare(&self, mut periods: Vec<Period>, period_unit: &str) -> Result<Report<'_>, Error> {
        let rates = self.rates(periods.len())?;
        let mut accounts = Vec::new();
        for account in &self.accounts {
            accounts.push(account.compare(self, &rates, &mut periods)?);
        }
        let passed = accounts.iter().all(AccountReport::passed)
            && periods
                .iter()
                .all(|p| p.expected == p.projected && p.recorded == p.expected);
        Ok(Report {
            version: self.version,
            flow: &self.flow,
            scenario: &self.scenario,
            entity: &self.entity,
            stock: &self.stock,
            unit: &self.unit,
            period_unit: period_unit.to_owned(),
            periods,
            accounts,
            quotes: &self.quotes,
            passed,
        })
    }
}

impl Account {
    fn compare<'a>(
        &'a self,
        scope: &Portfolio,
        rates: &Rates<'a>,
        base: &mut [Period],
    ) -> Result<AccountReport<'a>, Error> {
        let mut native = base
            .iter()
            .map(|p| {
                (
                    p.period,
                    Period {
                        period: p.period,
                        ..Period::default()
                    },
                )
            })
            .collect();
        let lines = reconcile::match_lines(
            &scope.entity,
            &self.account,
            &self.unit,
            &self.expected,
            &self.recorded,
            &mut native,
        )?;
        let mut passed = lines.iter().all(|l| l.differences.is_empty());
        let mut periods = Vec::new();
        for (total, p) in base.iter_mut().zip(native.into_values()) {
            let quote = rates.get(&(self.unit.as_str(), p.period)).copied();
            let zero = Totals::default();
            if self.unit != scope.unit
                && quote.is_none()
                && (p.expected != zero || p.recorded != zero)
            {
                return Err(Invalid("missing quote for a native movement"));
            }
            let mut rounding = Vec::new();
            let expected = convert(&p.expected, quote, Side::Expected, &mut rounding)?;
            let recorded = convert(&p.recorded, quote, Side::Recorded, &mut rounding)?;
            passed &= p.expected == p.recorded
                && (p.expected.inflow == 0 || expected.inflow > 0)
                && (p.expected.outflow == 0 || expected.outflow > 0);
            for (dest, value) in [
                (&mut total.expected, &expected),
                (&mut total.recorded, &recorded),
            ] {
                reconcile::add(&mut dest.inflow, value.inflow)?;
                reconcile::add(&mut dest.outflow, value.outflow)?;
            }
            periods.push(AccountPeriod {
                period: p.period,
                quote: quote.map(|q| q.id.as_str()),
                expected: p.expected,
                recorded: p.recorded,
                base_expected: expected,
                base_recorded: recorded,
                rounding,
            });
        }
        Ok(AccountReport {
            account: &self.account,
            unit: &self.unit,
            periods,
            lines,
            passed,
        })
    }
}

fn convert(
    native: &Totals,
    quote: Option<&Quote>,
    side: Side,
    rounding: &mut Vec<Rounding>,
) -> Result<Totals, Error> {
    let mut price = |amount: u64, direction| -> Result<u64, Error> {
        let Some(q) = quote else { return Ok(amount) };
        // Both operands are bounded by 2^53 - 1. Retain the full product until
        // the one rounding decision for this account, period, side and direction.
        let product = u128::from(amount) * u128::from(q.numerator);
        let divisor = u128::from(q.denominator);
        let floor = product / divisor;
        let remainder = product % divisor;
        let up = remainder * 2 > divisor || (remainder * 2 == divisor && floor % 2 == 1);
        let value = floor + u128::from(up);
        if value > u128::from(MAX_AMOUNT) {
            return Err(Overflow);
        }
        if remainder != 0 {
            rounding.push(Rounding {
                side,
                direction,
                remainder: u64::try_from(remainder).map_err(|_| Overflow)?,
                denominator: q.denominator,
                rounded_up: up,
            });
        }
        u64::try_from(value).map_err(|_| Overflow)
    };
    Ok(Totals {
        inflow: price(native.inflow, Direction::Inflow)?,
        outflow: price(native.outflow, Direction::Outflow)?,
    })
}

/// Structural JSON Schema. Cross-account constraints are checked on execution.
#[cfg(feature = "schema")]
pub fn schema() -> impl Serialize {
    schemars::schema_for!(Portfolio)
}
