//! Deterministic, discrete-time value flows. See FLOW.md for execution semantics.
//! A Rust producer can construct a Flow directly, or send its JSON representation
//! to the CLI. This library never loads code or opens company files.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod calculation;
pub(crate) mod engine;

pub use calculation::{Calculation, Instruction, Operator};

/// Largest integer that survives a round trip through common JSON consumers.
pub const MAX_AMOUNT: u64 = (1 << 53) - 1;

#[derive(Debug, thiserror::Error)]
pub enum FlowError {
    #[error("invalid flow: {0}")]
    Invalid(String),
    #[error("flow exceeds the v1 execution budget")]
    Budget,
    #[error("quantity exceeds the exact integer range for {0}")]
    Overflow(String),
    #[error("cannot bind {document}#{pointer}: {reason}")]
    Binding {
        document: String,
        pointer: String,
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.flow/v1")]
    V1,
}

/// Exact integer input from a company document, addressed by local PathRef and JSON Pointer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub document: String,
    pub pointer: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Amount {
    Literal(u64),
    Fact(Fact),
    Calculation(Calculation),
}

impl From<u64> for Amount {
    fn from(value: u64) -> Self {
        Self::Literal(value)
    }
}

/// A program and the scenarios to execute against it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub version: Version,
    pub id: String,
    pub period_unit: String,
    pub stocks: Vec<Stock>,
    pub rules: Vec<Rule>,
    pub scenarios: Vec<Scenario>,
}

/// A count in a single declared unit. Renewing stocks reset at the start of every period.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Stock {
    pub id: String,
    pub unit: String,
    pub opening: Amount,
    #[serde(default)]
    pub renew: bool,
}

/// A transformation. The position in the rules array defines allocation priority.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    /// Maximum complete batches per period.
    pub limit: Amount,
    #[serde(default)]
    pub inputs: Vec<Port>,
    #[serde(default)]
    pub outputs: Vec<Port>,
    /// Periods between consuming inputs and receiving outputs.
    #[serde(default)]
    pub delay: u32,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: String::new(),
            limit: 1.into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            delay: 0,
            conditions: Vec::new(),
        }
    }
}

/// Quantity consumed or produced per batch.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub stock: String,
    pub amount: Amount,
}

/// Inclusive bounds evaluated before dispatch, once per rule per period.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub stock: String,
    pub min: Option<Amount>,
    pub max: Option<Amount>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub periods: u32,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub checks: Vec<Check>,
}

/// External inflow at the beginning of a one-based period.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub period: u32,
    pub stock: String,
    pub add: Amount,
}

/// Inclusive bounds on a closing stock balance.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub period: u32,
    pub stock: String,
    pub min: Option<Amount>,
    pub max: Option<Amount>,
}

/// Outcome of an independent run. Delayed deliveries past the horizon remain visible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Run {
    pub scenario: String,
    pub periods: Vec<Period>,
    pub pending: Vec<Delivery>,
    pub checks: Vec<Finding>,
}

impl Run {
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|finding| finding.passed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Period {
    pub period: u32,
    pub steps: Vec<Step>,
    pub balances: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub rule: String,
    pub limit: u64,
    pub batches: u64,
    /// Input stocks that could not supply one more batch below the limit.
    pub shortages: Vec<String>,
    /// Stocks whose preconditions failed.
    pub unmet: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Delivery {
    pub period: u32,
    pub rule: String,
    pub stock: String,
    pub amount: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub period: u32,
    pub stock: String,
    pub min: Option<u64>,
    pub max: Option<u64>,
    pub actual: u64,
    pub passed: bool,
}

/// Structural schema for the executable profile, separate from the document registry.
#[cfg(feature = "schema")]
pub fn schema() -> impl Serialize {
    schemars::schema_for!(Flow)
}
