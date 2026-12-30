//! Evaluate company-specific evidence requirements on one immutable checkout.
//! No commands, credentials, clocks, network calls or side effects in a plan.
use crate::inventory::{Snapshot, matches_path, populated};
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

mod catalog;
mod html;

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: Version,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub enum Version {
    #[serde(rename = "corpospec.lifecycle/v1")]
    V1,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub title: String,
    /// Earlier stage IDs. A blocked stage cannot satisfy downstream checks.
    #[serde(default)]
    pub after: Vec<String>,
    pub checks: Vec<Check>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub schema: String,
    pub scope: Scope,
    /// Restrict the cohort to records with this exact scalar field value.
    #[serde(default)]
    pub select: Vec<Selection>,
    /// All tests must hold on the same record.
    pub tests: Vec<Test>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Any,
    All,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub field: String,
    pub value: Scalar,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Scalar {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

// YAML permits integral floats for schema integers. Keep comparisons exact
// within the safe binary64 integer range, without coercing strings or bools.
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        let n = value.as_f64()?;
        (value.is_f64() && n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0)
            .then_some(n as i64)
    })
}

impl Scalar {
    fn matches(&self, v: &Value) -> bool {
        match self {
            Self::Text(s) => v.as_str() == Some(s),
            Self::Integer(n) => integer(v) == Some(*n),
            Self::Boolean(b) => v.as_bool() == Some(*b),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "test", rename_all = "snake_case", deny_unknown_fields)]
pub enum Test {
    Present { field: String },
    Equals { field: String, value: Scalar },
    AtLeast { field: String, value: i64 },
    AtMost { field: String, value: i64 },
    Fresh { field: String, days: u32 },
    LinksTo { field: String, target: String },
}

impl Test {
    fn field(&self) -> &str {
        match self {
            Self::Present { field }
            | Self::Equals { field, .. }
            | Self::AtLeast { field, .. }
            | Self::AtMost { field, .. }
            | Self::Fresh { field, .. }
            | Self::LinksTo { field, .. } => field,
        }
    }
    fn matches(&self, v: &Value, as_of: Option<NaiveDate>, snapshot: &Snapshot) -> bool {
        match self {
            Self::Present { .. } => populated(v),
            Self::Equals { value, .. } => value.matches(v),
            Self::AtLeast { value, .. } => integer(v).is_some_and(|n| n >= *value),
            Self::AtMost { value, .. } => integer(v).is_some_and(|n| n <= *value),
            Self::Fresh { days, .. } => as_of
                .zip(v.as_str().and_then(date))
                .is_some_and(|(as_of, d)| (0..=i64::from(*days)).contains(&(as_of - d).num_days())),
            Self::LinksTo { target, .. } => v.as_str().is_some_and(|id| {
                !id.contains(':')
                    && corpospec_validate::refs::validate_path_ref_shape(id).is_ok()
                    && snapshot
                        .ids
                        .get(target.as_str())
                        .is_some_and(|ids| ids.contains(id))
            }),
        }
    }
}

fn date(s: &str) -> Option<NaiveDate> {
    if s.len() != 10 || s.starts_with("0000") {
        return None;
    }
    let d = NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?;
    (d.to_string() == s).then_some(d)
}

#[derive(Debug, Serialize)]
pub struct Assessment {
    pub version: &'static str,
    pub mode: &'static str,
    pub as_of: Option<String>,
    pub records: usize,
    pub invalid: usize,
    pub unmapped: usize,
    pub stages: Vec<Finding>,
    pub baseline_as_of: Option<String>,
    pub regressions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub after: Vec<String>,
    pub previous: Option<Status>,
    pub blocked_by: Vec<String>,
    pub checks: Vec<Evidence>,
}

#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Observed,
    Missing,
    Blocked,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "Observed",
            Self::Missing => "Missing",
            Self::Blocked => "Blocked",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Evidence {
    pub schema: String,
    pub selected: usize,
    pub matched: usize,
    pub invalid: usize,
    pub met: bool,
    pub tested_fields: BTreeSet<String>,
    pub failed_fields: BTreeSet<String>,
}

impl Plan {
    pub fn schema() -> Value {
        schemars::schema_for!(Plan).to_value()
    }

    /// Check the wire shape as well as Serde types (including duplicate keys).
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 1024 * 1024, "Limit a plan to 1 MiB.");
        let plan = serde_json::from_slice(bytes)
            .map_err(|_| anyhow::anyhow!("Check plan fields, version and duplicate keys."))?;
        let raw: Value = serde_json::from_slice(bytes)?;
        corpospec_validate::schemas::validate_profile::<Self>(&raw).map_err(anyhow::Error::msg)?;
        Ok(plan)
    }

    /// Replay one plan on two company checkouts. Same-day comparisons
    /// isolate document changes. Different reference dates include ageing.
    pub fn compare(
        &self,
        before: &Snapshot,
        now: &Snapshot,
        earlier: Option<&str>,
        later: Option<&str>,
    ) -> Result<Assessment> {
        let identity = |s: &Snapshot| s.documents["manifest"][0]["company_id"].clone();
        ensure!(
            identity(before) == identity(now),
            "Compare checkouts of the same company."
        );
        let baseline_day = earlier.or(later);
        ensure!(
            baseline_day <= later,
            "The baseline date cannot follow the assessment date."
        );
        let baseline = self.evaluate(before, baseline_day)?;
        let mut current = self.evaluate(now, later)?;
        current.baseline_as_of = baseline.as_of;
        for (stage, old) in current.stages.iter_mut().zip(baseline.stages) {
            stage.previous = Some(old.status);
            if old.status == Status::Observed && stage.status != Status::Observed {
                current.regressions.push(stage.id.clone());
            }
        }
        Ok(current)
    }

    pub fn evaluate(&self, snapshot: &Snapshot, as_of: Option<&str>) -> Result<Assessment> {
        let day = as_of
            .map(|s| date(s).context("Supply a real --as-of date in YYYY-MM-DD."))
            .transpose()?;
        ensure!((1..=64).contains(&self.stages.len()), "Use 1 to 64 stages.");
        let mut report = Assessment::new(snapshot, "plan", as_of);
        let mut seen = BTreeSet::new();
        let mut failed = BTreeSet::new();
        let mut work = 0usize;
        for stage in &self.stages {
            let id = &stage.id;
            ensure!(
                !id.is_empty()
                    && id.len() <= 64
                    && id.split('-').all(|s| !s.is_empty()
                        && s.bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())),
                "Use short lower-case stage IDs with single hyphens."
            );
            ensure!(
                !stage.title.trim().is_empty()
                    && stage.title.len() <= 160
                    && !stage.title.chars().any(char::is_control),
                "Give {id} a short single-line title."
            );
            let mut unique = BTreeSet::new();
            for parent in &stage.after {
                ensure!(
                    seen.contains(parent) && unique.insert(parent),
                    "Stage {id} must reference distinct earlier stages."
                );
            }
            ensure!(seen.insert(id.clone()), "Duplicate stage {id}.");
            ensure!(
                (1..=32).contains(&stage.checks.len()),
                "Use 1 to 32 checks in {id}."
            );
            let blocked_by: Vec<_> = stage
                .after
                .iter()
                .filter(|s| failed.contains(*s))
                .cloned()
                .collect();
            let mut checks = Vec::new();
            for check in &stage.checks {
                let schema = &check.schema;
                let usage = snapshot.inventory.roots.get(schema).with_context(|| {
                    format!("Unknown schema in {id}. Use corpospec schema list.")
                })?;
                ensure!(
                    (1..=16).contains(&check.tests.len()) && check.select.len() <= 8,
                    "Use 1 to 16 tests and at most 8 selectors per check."
                );
                work += usage.records * (check.tests.len() + check.select.len());
                ensure!(
                    work <= 2_000_000,
                    "Plan exceeds two million record comparisons."
                );
                for field in check
                    .select
                    .iter()
                    .map(|s| &s.field)
                    .map(String::as_str)
                    .chain(check.tests.iter().map(Test::field))
                {
                    ensure!(
                        usage.fields.contains_key(field),
                        "Unknown {schema} field in {id}. Use report fields --schema {schema}."
                    );
                }
                for test in &check.tests {
                    match test {
                        Test::Fresh { .. } => ensure!(
                            day.is_some(),
                            "Freshness in {id} requires --as-of YYYY-MM-DD."
                        ),
                        Test::LinksTo { target, .. } => ensure!(
                            snapshot
                                .inventory
                                .roots
                                .get(target)
                                .is_some_and(|r| r.fields.contains_key("id")),
                            "Expected a published link target with an ID in {id}."
                        ),
                        _ => (),
                    }
                }
                let mut selected = 0;
                let mut matched = 0;
                let mut failed_fields = BTreeSet::new();
                for record in snapshot
                    .documents
                    .get(schema.as_str())
                    .into_iter()
                    .flatten()
                {
                    if !check
                        .select
                        .iter()
                        .all(|s| matches_path(record, &s.field, true, &|v| s.value.matches(v)))
                    {
                        continue;
                    }
                    selected += 1;
                    let mut pass = true;
                    for test in &check.tests {
                        if !matches_path(record, test.field(), true, &|v| {
                            test.matches(v, day, snapshot)
                        }) {
                            pass = false;
                            failed_fields.insert(test.field().to_string());
                        }
                    }
                    matched += usize::from(pass);
                }
                let met = usage.invalid == 0
                    && matched > 0
                    && (matches!(check.scope, Scope::Any) || selected == matched);
                if met {
                    failed_fields.clear();
                }
                checks.push(Evidence {
                    schema: schema.clone(),
                    selected,
                    matched,
                    invalid: usage.invalid,
                    met,
                    tested_fields: check.tests.iter().map(|t| t.field().to_string()).collect(),
                    failed_fields,
                });
            }
            let status = if !blocked_by.is_empty() {
                Status::Blocked
            } else if checks.iter().all(|c| c.met) {
                Status::Observed
            } else {
                Status::Missing
            };
            if status != Status::Observed {
                failed.insert(id.clone());
            }
            report.stages.push(Finding {
                id: id.clone(),
                title: stage.title.clone(),
                after: stage.after.clone(),
                previous: None,
                status,
                blocked_by,
                checks,
            });
        }
        Ok(report)
    }
}

impl Assessment {
    fn new(snapshot: &Snapshot, mode: &'static str, as_of: Option<&str>) -> Self {
        let i = &snapshot.inventory;
        Self {
            version: "corpospec.assessment/v1",
            mode,
            as_of: as_of.map(String::from),
            records: i.records,
            invalid: i.invalid,
            unmapped: i.unmapped,
            stages: Vec::new(),
            regressions: vec![],
            baseline_as_of: None,
        }
    }

    pub fn observed(&self, id: &str) -> Result<bool> {
        ensure!(
            self.mode == "plan",
            "Require a stage only with an explicit plan."
        );
        let stage = self
            .stages
            .iter()
            .find(|s| s.id == id)
            .context("Unknown required stage.")?;
        Ok(stage.status == Status::Observed)
    }
}
