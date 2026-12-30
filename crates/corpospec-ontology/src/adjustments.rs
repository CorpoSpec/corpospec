//! Period adjustments on native, double-entry ledgers. The input remains
//! untouched. Both trials are independent observations. See ADJUSTMENTS.md.
use crate::{
    close::{date, valid_currency, valid_id},
    consolidation::{self, Balance, Basis, Book, Consolidation, Entity, Journal, Kind, Line},
    flow::{MAX_AMOUNT, engine::path_ref},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod calculate;
mod inventory;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid period adjustment: {0}")]
    Invalid(&'static str),
    #[error("adjustment exceeds the exact integer range")]
    Overflow,
    #[error(transparent)]
    Book(#[from] consolidation::Error),
}
use Error::{Invalid, Overflow};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.adjustments/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Adjustments {
    pub version: Version,
    pub book: Consolidation,
    pub rules: Vec<Rule>,
    pub trials: Vec<Trial>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Trial {
    pub entity: String,
    pub evidence: String,
    pub balances: Vec<Observation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub account: String,
    pub amount: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub entity: String,
    pub evidence: String,
    pub balance: String,
    pub income: String,
    pub treatment: Treatment,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Treatment {
    DeferredRevenue {
        total: i64,
        service_start: String,
        service_end: String,
    },
    Depreciation {
        cost: i64,
        residual: i64,
        in_service: String,
        through: String,
    },
    Amortization {
        cost: i64,
        in_service: String,
        through: String,
    },
    Impairment {
        recoverable: i64,
    },
    Accrual {
        amount: i64,
    },
    Reversal {
        amount: i64,
        accrued_on: String,
        prior_evidence: String,
    },
    Remeasurement {
        currency: String,
        foreign_amount: i64,
        quote: Quote,
    },
    InventoryDeferral {
        inventory: String,
        units: i64,
        remaining_units: i64,
        link: String,
        seller_cost: String,
        seller_inventory: String,
    },
    InventoryRelease {
        inventory: String,
        opening_units: i64,
        remaining_units: i64,
        price_per_unit: i64,
        cost_per_unit: i64,
        prior_evidence: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub as_of: String,
    pub numerator: i64,
    pub denominator: i64,
    pub evidence: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub passed: bool,
    pub before: consolidation::Report,
    pub schedules: Vec<Schedule>,
    pub adjusted: Consolidation,
    pub after: consolidation::Report,
}

#[derive(Debug, Serialize)]
pub struct Schedule {
    pub rule: Rule,
    pub currency: String,
    /// Signed native balances immediately before and after this rule.
    pub before: i64,
    pub after: i64,
    pub calculation: Calculation,
    /// No journal if no amount was recognized.
    pub journal: Option<Journal>,
    /// A proposal only. It has no current-period impact.
    pub reversal: Option<ProposedReversal>,
}

#[derive(Debug, Serialize)]
pub struct ProposedReversal {
    pub date: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Calculation {
    StraightLine {
        basis: i64,
        total_days: i64,
        elapsed_before: i64,
        elapsed_through: i64,
        recognized_before: i64,
        recognized_through: i64,
    },
    WriteDown {
        loss: i64,
    },
    Accrue,
    Reverse,
    Remeasure {
        /// Rounded magnitude minus exact magnitude, over the quote denominator.
        rounding_numerator: i64,
    },
    InventoryMargin {
        price_per_unit: i64,
        cost_per_unit: i64,
        margin_per_unit: i64,
        opening_deferred: i64,
        closing_deferred: i64,
    },
}

fn require(ok: bool, message: &'static str) -> Result<(), Error> {
    ok.then_some(()).ok_or(Invalid(message))
}

fn exact(n: i128) -> Result<i64, Error> {
    if n.unsigned_abs() > u128::from(MAX_AMOUNT) {
        return Err(Overflow);
    }
    Ok(n as i64)
}

fn positive(n: i64) -> Result<(), Error> {
    exact(n.into())?;
    require(n > 0, "expected a positive quantity or amount")
}

fn row<'a>(entity: &'a Entity, id: &str) -> Result<&'a Balance, Error> {
    entity
        .balances
        .iter()
        .find(|a| a.id == id)
        .ok_or(Invalid("unknown adjustment account"))
}

fn untouched(row: &Balance) -> bool {
    row.debits == 0 && row.credits == 0
}

struct Context<'a> {
    book: &'a Consolidation,
    prior: &'a consolidation::Report,
    sources: BTreeSet<String>,
    ids: BTreeSet<String>,
    // One rule per controlled account. A carrying value is retained only
    // where the final impairment test may follow the periodic charge.
    controlled: BTreeMap<(String, String), Option<i64>>,
    incomes: BTreeSet<(String, String)>,
    links: BTreeSet<String>,
    quotes: BTreeMap<String, (i128, i128)>,
}

impl Context<'_> {
    fn evidence(&mut self, reference: &str) -> Result<(), Error> {
        require(
            path_ref(reference).is_ok() && self.sources.insert(reference.into()),
            "use distinct local adjustment and trial evidence",
        )
    }

    fn reserve(&mut self, entity: &str, account: &str) -> Result<(), Error> {
        let key = (entity.to_owned(), account.to_owned());
        require(
            !self.incomes.contains(&key) && self.controlled.insert(key, None).is_none(),
            "dedicate each controlled account to one treatment",
        )
    }

    fn schedule(&mut self, rule: &Rule, index: usize) -> Result<Schedule, Error> {
        use Treatment::*;
        require(
            valid_id(&rule.id) && self.ids.insert(rule.id.clone()),
            "use a unique adjustment ID",
        )?;
        self.evidence(&rule.evidence)?;
        let entity = &self.prior.entities[index];
        let balance = row(entity, &rule.balance)?;
        let income = row(entity, &rule.income)?;
        let income_kind = if matches!(rule.treatment, DeferredRevenue { .. }) {
            Kind::Revenue
        } else {
            Kind::Expense
        };
        require(
            income.kind == income_kind,
            "check adjustment income or expense account",
        )?;
        let key = (entity.entity.clone(), balance.id.clone());
        let before = match self.controlled.get_mut(&key) {
            Some(value) if matches!(rule.treatment, Impairment { .. }) => value
                .take()
                .ok_or(Invalid("only one impairment may follow a periodic charge"))?,
            _ => {
                self.reserve(&entity.entity, &balance.id)?;
                balance.closing
            }
        };
        let (delta, calculation) = match &rule.treatment {
            InventoryDeferral { .. } | InventoryRelease { .. } => {
                self.reserve(&entity.entity, &income.id)?;
                self.inventory(index, rule, balance, income)?
            }
            _ => {
                let income_key = (entity.entity.clone(), income.id.clone());
                require(
                    !self.controlled.contains_key(&income_key),
                    "inventory costs require dedicated accounts",
                )?;
                self.incomes.insert(income_key);
                self.calculate(index, &rule.treatment, balance, before)?
            }
        };
        let after = exact(i128::from(before) + i128::from(delta))?;
        if matches!(rule.treatment, Depreciation { .. } | Amortization { .. }) {
            self.controlled.insert(key, Some(after));
        }
        let date = if matches!(rule.treatment, Reversal { .. }) {
            &self.book.start
        } else {
            &self.book.end
        };
        let lines = |n: i64| {
            vec![
                Line {
                    account: rule.balance.clone(),
                    amount: n,
                    posting: None,
                },
                Line {
                    account: rule.income.clone(),
                    amount: -n,
                    posting: None,
                },
            ]
        };
        let journal = (delta != 0).then(|| Journal {
            id: rule.id.clone(),
            date: date.clone(),
            evidence: rule.evidence.clone(),
            lines: lines(delta),
        });
        let reversal = if matches!(rule.treatment, Accrual { .. }) {
            let next = crate::close::date(date)
                .and_then(|d| d.succ_opt())
                .ok_or(Invalid("missing next period date"))?
                .to_string();
            require(
                crate::close::date(&next).is_some(),
                "reversal falls outside supported dates",
            )?;
            Some(ProposedReversal {
                date: next,
                lines: lines(-delta),
            })
        } else {
            None
        };
        Ok(Schedule {
            rule: rule.clone(),
            currency: entity.currency.clone(),
            before,
            after,
            calculation,
            journal,
            reversal,
        })
    }

    fn install_trials(
        &mut self,
        trials: &[Trial],
        adjusted: &mut Consolidation,
    ) -> Result<(), Error> {
        require(
            trials.len() == adjusted.books.len(),
            "provide one adjusted trial per entity",
        )?;
        let mut owners = BTreeSet::new();
        for trial in trials {
            let book = adjusted
                .books
                .iter_mut()
                .find(|b| b.entity == trial.entity)
                .ok_or(Invalid("unknown adjusted trial entity"))?;
            require(
                owners.insert(&trial.entity) && trial.balances.len() == book.accounts.len(),
                "supply each entity and account exactly once",
            )?;
            self.evidence(&trial.evidence)?;
            book.closing_evidence.clone_from(&trial.evidence);
            let mut amounts: BTreeMap<_, _> = trial
                .balances
                .iter()
                .map(|r| (r.account.as_str(), r.amount))
                .collect();
            for account in &mut book.accounts {
                account.closing = amounts
                    .remove(account.id.as_str())
                    .ok_or(Invalid("missing adjusted trial account"))?;
            }
        }
        Ok(())
    }
}

impl Adjustments {
    /// Verify the unadjusted ledger, post noncash rules, and compare the result
    /// against a second, independently supplied observed trial for every entity.
    pub fn run(&self) -> Result<Report, Error> {
        require(
            (1..=512).contains(&self.rules.len()),
            "supply 1 to 512 adjustment rules",
        )?;
        let before = self.book.run()?;
        let mut adjusted = self.book.clone();
        let mut context = Context {
            book: &self.book,
            prior: &before,
            sources: BTreeSet::new(),
            ids: BTreeSet::new(),
            controlled: BTreeMap::new(),
            incomes: BTreeSet::new(),
            links: BTreeSet::new(),
            quotes: BTreeMap::from([(self.book.reporting_currency.clone(), (1, 1))]),
        };
        for b in &self.book.books {
            context
                .sources
                .extend([b.opening_evidence.clone(), b.closing_evidence.clone()]);
            context.sources.extend(
                b.accounts
                    .iter()
                    .filter_map(|a| a.elimination.as_ref().map(|l| l.evidence.clone())),
            );
            for journal in &b.journals {
                context.sources.insert(journal.evidence.clone());
                context.ids.insert(journal.id.clone());
            }
        }
        for rate in &self.book.rates {
            context.sources.insert(rate.evidence.clone());
            if rate.basis == Basis::Closing {
                context.quotes.insert(
                    rate.currency.clone(),
                    calculate::ratio(rate.numerator.into(), rate.denominator.into()),
                );
            }
        }
        context.install_trials(&self.trials, &mut adjusted)?;
        let mut schedules = Vec::with_capacity(self.rules.len());
        let mut opening = vec![vec![]; adjusted.books.len()];
        for rule in &self.rules {
            let index = adjusted
                .books
                .iter()
                .position(|b| b.entity == rule.entity)
                .ok_or(Invalid("unknown adjustment entity"))?;
            let schedule = context.schedule(rule, index)?;
            if let Some(journal) = &schedule.journal {
                if matches!(rule.treatment, Treatment::Reversal { .. }) {
                    opening[index].push(journal.clone());
                } else {
                    adjusted.books[index].journals.push(journal.clone());
                }
            }
            schedules.push(schedule);
        }
        for (b, reversals) in adjusted.books.iter_mut().zip(opening) {
            b.journals.splice(0..0, reversals);
        }
        let after = adjusted.run()?;
        require(
            before.postings == after.postings,
            "adjustments cannot change cash postings",
        )?;
        Ok(Report {
            version: self.version,
            passed: before.passed && after.passed,
            before,
            after,
            schedules,
            adjusted,
        })
    }
}
