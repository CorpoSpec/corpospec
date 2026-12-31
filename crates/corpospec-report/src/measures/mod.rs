//! Evidence-bound, dimensional arithmetic on a single company checkout.
//! Plans contain data only. No shell, scripting, external references or plugins.
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

mod evaluate;
mod math;
mod sources;
mod view;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub enum Version {
    #[serde(rename = "corpospec.measures/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: Version,
    pub title: String,
    /// ID of the local entity. No implicit consolidation.
    pub entity: String,
    /// Inclusive measurement interval. Reports can be prepared after period end.
    pub start: String,
    pub end: String,
    pub as_of: String,
    #[schemars(length(min = 1, max = 128))]
    pub inputs: Vec<Input>,
    #[serde(default)]
    #[schemars(length(max = 128))]
    pub steps: Vec<Step>,
    #[schemars(length(min = 1, max = 128))]
    pub checks: Vec<Check>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub id: String,
    pub label: String,
    pub source: Source,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Field {
        /// Local record ID or extensionless filename.
        record: String,
        schema: String,
        /// Absolute JSON pointer to one scalar, Money, Quantity or currency/amount pair.
        pointer: String,
        /// Explicit scalar unit, or verify the unit read from a structured input.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        /// Read a scalar's currency from this pointer on the same record.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        currency: Option<String>,
        /// Denominator for rates, such as a unit price per kg.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<String>,
        /// Require this date on the record to fall within the inclusive interval.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        during: Option<String>,
        /// Explicitly disclose company-level inputs that lack entity ownership.
        #[serde(default)]
        company_scope: bool,
        /// Require contextual facts such as a fulfilled sale or a named order line.
        #[serde(default)]
        #[schemars(length(max = 12))]
        require: Vec<Condition>,
    },
    Stock {
        /// End-of-period balance of the specified revision. Omitted filters include all lots and bins.
        item: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lot: Option<String>,
    },
    /// A declared input assumption. Never counts as an observed source.
    Assumption {
        units: i64,
        #[schemars(range(max = 9))]
        scale: u8,
        unit: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub pointer: String,
    pub equals: Scalar,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Scalar {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub label: String,
    pub op: Op,
    pub left: String,
    pub right: String,
    /// Round this step only. Ties go away from zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 9))]
    pub round_to: Option<u8>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub label: String,
    pub left: String,
    pub comparison: Comparison,
    pub right: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equals,
    AtLeast,
    AtMost,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub title: String,
    pub entity: String,
    pub start: String,
    pub end: String,
    pub as_of: String,
    pub passed: bool,
    pub values: Vec<Reading>,
    pub checks: Vec<Finding>,
}

#[derive(Debug, Serialize)]
pub struct Reading {
    pub id: String,
    pub label: String,
    pub value: String,
    pub unit: String,
    /// field, stock, assumption, add, subtract, multiply or divide.
    pub kind: &'static str,
    pub inputs: Vec<String>,
    pub record: Option<String>,
    pub pointer: Option<String>,
    pub detail: String,
    pub company_scope: bool,
    pub round_to: Option<u8>,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub label: String,
    pub left: String,
    pub comparison: Comparison,
    pub right: String,
    pub difference: String,
    pub passed: bool,
}

impl Plan {
    pub fn schema() -> Value {
        schemars::schema_for!(Plan).to_value()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 1024 * 1024, "Limit a measure plan to 1 MiB.");
        let plan: Self = serde_json::from_slice(bytes).map_err(|_| {
            anyhow::anyhow!("Check the measure plan version, fields and duplicate keys.")
        })?;
        let raw: Value = serde_json::from_slice(bytes)?;
        corpospec_validate::schemas::validate_profile::<Self>(&raw).map_err(anyhow::Error::msg)?;
        Ok(plan)
    }
}

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Explicit local JSON plan to evaluate. No discovery or network requests.
    #[arg(long, required_unless_present = "schema")]
    plan: Option<PathBuf>,
    /// Print the plan input schema as JSON without reading a company.
    #[arg(long, conflicts_with_all = ["plan", "html", "check"])]
    pub schema: bool,
    /// Write a new offline private explanation of each result.
    #[arg(long)]
    html: Option<PathBuf>,
    /// Exit nonzero after reporting any failed comparison.
    #[arg(long)]
    pub check: bool,
}

/// Load an explicit local plan and return its report with the checked snapshot
/// used to calculate it. Interactive clients can inspect those same records.
pub fn review(
    root: &Path,
    corpospec_dir: &str,
    path: &Path,
) -> Result<(Report, crate::inventory::Snapshot)> {
    use std::{fs, io::Read};
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Supply a regular local JSON plan."
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    let plan = Plan::decode(&bytes)?;
    let snapshot = crate::stock::checked_snapshot(root, corpospec_dir)?;
    let report = plan.evaluate(&snapshot)?;
    Ok((report, snapshot))
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let path = self.plan.as_ref().context("Specify a measure plan file.")?;
        let (report, _) = review(&self.root, &self.corpospec_dir, path)?;
        if let Some(path) = &self.html {
            report.write_html(path)?;
        }
        Ok(report)
    }
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Some measurements differ from their comparison values. Review the report."
        );
        Ok(())
    }
}
