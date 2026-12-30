//! Common-currency group reporting for the first period after acquisition.
//! The simple wholly owned, multi-currency profile remains in consolidation.
//! See OWNERSHIP.md for the scope and accounting conventions.

use crate::{
    close::{Posting, date, valid_currency, valid_entity, valid_id},
    consolidation::{Book, JournalControl, Kind, Link},
    flow::{MAX_AMOUNT, engine::path_ref},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod model;
mod trial;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid ownership close: {0}")]
    Invalid(&'static str),
    #[error("ownership amount exceeds the exact integer range")]
    Overflow,
}

type Result<T> = std::result::Result<T, Error>;
use Error::Invalid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.ownership/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Ownership {
    pub version: Version,
    pub id: String,
    pub parent: String,
    pub currency: String,
    pub start: String,
    pub end: String,
    pub interests: Vec<Interest>,
    pub joint_ventures: Vec<JointControl>,
    pub books: Vec<Book>,
    pub reported: Reported,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Interest {
    pub owner: String,
    pub investee: String,
    pub account: String,
    pub economic_bps: u32,
    pub voting_bps: u32,
    pub cost: u64,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct JointControl {
    pub entity: String,
    pub evidence: String,
}

/// Independently supplied group controls. No amount here feeds a calculation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Reported {
    pub evidence: String,
    pub cash: i64,
    pub assets: i64,
    pub liabilities: i64,
    pub goodwill: i64,
    pub equity_method_investments: i64,
    pub revenue: i64,
    pub expenses: i64,
    pub equity_method_income: i64,
    pub parent_income: i64,
    pub nci_income: i64,
    pub parent_equity: i64,
    pub nci_equity: i64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub id: String,
    pub parent: String,
    pub currency: String,
    pub start: String,
    pub end: String,
    pub entities: Vec<Entity>,
    pub interests: Vec<Holding>,
    pub eliminations: Vec<Elimination>,
    pub statements: Statements,
    pub reported: Reported,
    pub differences: Vec<String>,
    pub passed: bool,
    /// Cash movements in the full consolidation perimeter only.
    pub postings: Vec<Posting>,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Parent,
    Subsidiary,
    Associate,
    JointVenture,
}

impl Method {
    fn consolidated(self) -> bool {
        matches!(self, Method::Parent | Method::Subsidiary)
    }
}

#[derive(Debug, Serialize)]
pub struct Entity {
    pub entity: String,
    pub method: Method,
    pub joint_control_evidence: Option<String>,
    /// Direct economic and voting blocks held by fully consolidated entities.
    pub economic_bps: u32,
    pub voting_bps: u32,
    /// Sum of economic path products, serialized without floating point.
    pub parent_economic_fraction: String,
    pub opening_evidence: String,
    pub closing_evidence: String,
    pub balances: Vec<Balance>,
    pub journals: Vec<JournalControl>,
    pub native_cash: i64,
    pub native_assets: i64,
    pub native_liabilities: i64,
    pub native_revenue: i64,
    pub native_expenses: i64,
    pub opening_equity: i64,
    pub native_income: i64,
    /// Share of results in equity-method investments owned by this entity.
    pub equity_method_income: i64,
    pub parent_income: i64,
    pub nci_income: i64,
    pub opening_nci: i64,
    pub goodwill: i64,
}

#[derive(Debug, Serialize)]
pub struct Balance {
    pub account: String,
    pub kind: Kind,
    pub opening: i64,
    pub debits: i64,
    pub credits: i64,
    pub closing: i64,
    pub reported: i64,
}

#[derive(Debug, Serialize)]
pub struct Holding {
    #[serde(flatten)]
    pub interest: Interest,
    pub parent_economic_fraction: String,
    pub equity_method_income: i64,
    /// Zero when the interest is eliminated against subsidiary equity.
    pub carrying_value: i64,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Elimination {
    Acquisition {
        investee: String,
        debit_opening_equity: i64,
        debit_goodwill: i64,
        credit_investments: i64,
        credit_nci: i64,
    },
    Reciprocal {
        id: String,
        evidence: String,
        debit_entity: String,
        debit_account: String,
        credit_entity: String,
        credit_account: String,
        amount: i64,
    },
}

#[derive(Debug, Serialize)]
pub struct Statements {
    pub cash: i64,
    pub assets: i64,
    pub liabilities: i64,
    pub goodwill: i64,
    pub equity_method_investments: i64,
    pub revenue: i64,
    pub expenses: i64,
    pub equity_method_income: i64,
    pub net_income: i64,
    pub parent_income: i64,
    pub nci_income: i64,
    pub parent_equity: i64,
    pub nci_equity: i64,
    pub equity: i64,
    pub difference: i64,
}

fn check(condition: bool, reason: &'static str) -> Result<()> {
    condition.then_some(()).ok_or(Invalid(reason))
}

fn exact(n: i128) -> Result<i64> {
    if n.unsigned_abs() > u128::from(MAX_AMOUNT) {
        Err(Error::Overflow)
    } else {
        Ok(n as i64)
    }
}

fn document<'a>(seen: &mut BTreeSet<&'a str>, value: &'a str) -> Result<()> {
    check(
        path_ref(value).is_ok() && seen.insert(value),
        "use distinct local evidence references",
    )
}

impl Ownership {
    /// Rebuild every trial from its journals, then close the group. Invalid
    /// structures return an error. Reported differences retain the calculation.
    pub fn run(&self) -> Result<Report> {
        let mut documents = BTreeSet::new();
        document(&mut documents, &self.reported.evidence)?;
        let trials = trial::load(self, &mut documents)?;
        model::close(self, trials, &mut documents)
    }
}
