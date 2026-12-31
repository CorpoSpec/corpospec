//! Match independently enumerated populations against every registered
//! document or every line in a named collection, without publishing keys.
mod compare;

use crate::inventory::Snapshot;
use anyhow::{Context, Result, anyhow, ensure};
use corpospec_validate::{InsightFilter, runner::run_structured_with_dir};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fmt::Write as _,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Independently reviewed expectations in a private local JSON file
    #[arg(long, required_unless_present = "schema")]
    plan: Option<PathBuf>,
    /// Print the population plan schema without reading a checkout
    #[arg(long, conflicts_with_all = ["plan", "html", "check", "require_schema", "require_all", "require_mapped"])]
    pub schema: bool,
    /// Require a document comparison for this registered type. Repeat to pin scope
    #[arg(long, value_name = "SLUG", requires = "check")]
    require_schema: Vec<String>,
    /// Require document comparisons for every registered type present
    #[arg(long, requires = "check")]
    require_all: bool,
    /// Fail if any local YAML files lack a registered type
    #[arg(long, requires = "check")]
    require_mapped: bool,
    /// Write a new offline review without filenames, keys or values
    #[arg(long)]
    html: Option<PathBuf>,
    /// Fail unless every expected row matches exactly once and no extra row exists
    #[arg(long)]
    pub check: bool,
}

/// An exact population for one company. Each comparison spans a whole
/// registered type, without a predicate that could hide unexpected rows.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    #[schemars(range(min = 1, max = 1))]
    pub version: u8,
    #[schemars(length(min = 1, max = 256))]
    pub company_id: String,
    #[schemars(length(min = 1, max = 512))]
    pub populations: Vec<Population>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Population {
    /// Registered type slug, for example training-completion.
    pub schema: String,
    /// Omit for documents. Otherwise a JSON pointer to a required nonempty array in each document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<String>,
    /// Exact document IDs that must have no entries for this top-level collection.
    /// These documents must exist. Missing or empty arrays in other records still fail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 50000))]
    pub empty_for: Vec<String>,
    /// Composite identity. Use $/id for document fields, $file for relative filenames,
    /// @/key for fields in each line or @ for a scalar line.
    #[schemars(length(min = 1, max = 16))]
    pub keys: Vec<String>,
    /// Additional columns to compare after joining on the key, in order.
    #[serde(default)]
    #[schemars(length(max = 32))]
    pub values: Vec<String>,
    /// Optional per-group count from another register. The group is a prefix of each row key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
    /// One tuple per expected row, key columns first, then value columns.
    #[schemars(length(min = 1, max = 50000))]
    pub expected: Vec<Vec<Cell>>,
}

/// Reconcile the distinct keys in each group against a declared count.
/// For example, count (batch, person) payslips by batch ID.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub schema: String,
    /// Parent columns matching the leading key columns in the child comparison.
    #[schemars(length(min = 1, max = 15))]
    pub keys: Vec<String>,
    /// Document selector for the nonnegative count in each parent.
    pub count: String,
}

#[derive(Debug, Serialize, Default)]
pub struct Totals {
    pub schema: &'static str,
    pub groups: usize,
    pub invalid: usize,
    pub short: usize,
    pub excess: usize,
    pub unassigned: usize,
}

/// Exact scalars only. Express money as integer minor units with currency.
/// Floating point, null and blank cells never supply evidence.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Cell {
    Text(#[schemars(length(min = 1, max = 4096))] String),
    Integer(#[schemars(range(min = -9007199254740991i64, max = 9007199254740991i64))] i64),
    Boolean(bool),
}

impl Plan {
    pub fn schema() -> Value {
        schemars::schema_for!(Self).into()
    }
    pub fn read(path: &Path) -> Result<Self> {
        const LIMIT: u64 = 8 * 1024 * 1024;
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Use a regular JSON file for the plan."
        );
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "Limit the plan to 8 MiB.");
        // Deserialize before mapping to JSON so duplicate assertions cannot collapse.
        serde_json::from_slice(&bytes)
            .map_err(|_| anyhow!("Check plan fields, scalar types and duplicate properties."))
    }
}

/// Set scope independently of the supplied plan, for example in CI.
#[derive(Default)]
pub struct Scope<'a> {
    pub required: &'a [String],
    pub all: bool,
    pub mapped: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub passed: bool,
    pub registered: usize,
    pub compared: usize,
    pub local: usize,
    pub local_blocking: bool,
    pub missing_schemas: Vec<&'static str>,
    pub comparisons: Vec<Comparison>,
}

#[derive(Debug, Serialize, Default)]
pub struct Comparison {
    pub passed: bool,
    pub pillar: &'static str,
    pub schema: &'static str,
    pub lines: bool,
    pub empty_expected: usize,
    pub empty_confirmed: usize,
    pub control: Option<Totals>,
    pub expected: usize,
    pub actual: usize,
    pub matched: usize,
    pub missing: usize,
    pub unexpected: usize,
    pub changed: usize,
    pub duplicates: usize,
    pub incomplete: usize,
    /// Up to 16 discrepancies per comparison, ordered deterministically.
    pub samples: Vec<Sample>,
}

#[derive(Debug, Serialize)]
pub struct Sample {
    pub issue: &'static str,
    /// One-based position in the expected list.
    pub expected: Option<usize>,
    /// One-based position among files of this type, sorted by relative path.
    pub document: Option<usize>,
    pub line: Option<usize>,
    /// One-based position in keys followed by values.
    pub column: Option<usize>,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let plan = Plan::read(self.plan.as_deref().context("Specify --plan.")?)?;
        let report = review(
            &self.root,
            &self.corpospec_dir,
            &plan,
            Scope {
                required: &self.require_schema,
                all: self.require_all,
                mapped: self.require_mapped,
            },
        )?;
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("explorer.html"), &report, path)?;
        }
        Ok(report)
    }
}

// Account for lookalike files before the inventory discards local bodies.
// A .yml file can be a genuine extension, but must never hide an extra
// record under a registered collection or singleton.
fn check_path(path: &str) -> Result<()> {
    let lower = path.to_ascii_lowercase();
    let message = "Use canonical paths and extensions for registered records.";
    if lower.starts_with("governance/decisions/") {
        ensure!(
            path.starts_with("governance/decisions/") && path.ends_with(".md"),
            message
        );
    } else if !lower.ends_with(".md") {
        ensure!(path.ends_with(".yaml") || path.ends_with(".yml"), message);
        let canonical = lower
            .strip_suffix(".yml")
            .map(|stem| format!("{stem}.yaml"));
        if let Some(expected) =
            corpospec_types::root_for_path(canonical.as_deref().unwrap_or(&lower))
        {
            ensure!(
                path.ends_with(".yaml")
                    && corpospec_types::root_for_path(path)
                        .is_some_and(|r| r.slug == expected.slug),
                message
            );
        }
    }
    Ok(())
}

/// Review a stable local checkout. The report never includes untrusted
/// selectors, source names, file paths or data from either input.
pub fn review(root: &Path, dir: &str, plan: &Plan, scope: Scope<'_>) -> Result<Report> {
    corpospec_validate::schemas::validate_profile::<Plan>(&serde_json::to_value(plan)?)
        .map_err(|_| anyhow!("Check the plan version, list sizes, columns and scalar limits."))?;
    let invalid =
        || anyhow!("Check registered records, IDs, paths and references with corpospec validate.");
    let snapshot =
        Snapshot::load_with_path_check(&root.join(dir), check_path).map_err(|_| invalid())?;
    if snapshot.inventory().invalid != 0
        || !run_structured_with_dir(root, None, dir, InsightFilter::None)
            .map_err(|_| invalid())?
            .passed
        || crate::links::Report::all(&snapshot)
            .map_err(|_| invalid())?
            .has_blocking_references()
    {
        return Err(invalid());
    }
    compare::reconcile(&snapshot, plan, scope)
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Resolve the population differences before relying on these records."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut out = format!(
            "{}   {} of {} registered documents compared   {} local files outside scope\n",
            if self.passed { "MATCH" } else { "HOLD" },
            self.compared,
            self.registered,
            self.local
        );
        if self.local_blocking {
            out.push_str(
                "Mapped files required. Review local files with report fields --sources.\n",
            );
        }
        for slug in &self.missing_schemas {
            writeln!(out, "  No document comparison for {slug}").unwrap();
        }
        for (i, c) in self.comparisons.iter().enumerate() {
            writeln!(out,"  {}. {} / {}   {} of {} {} matched   {} missing   {} extra   {} changed   {} duplicates   {} incomplete",
                i+1, c.pillar,c.schema,c.matched,c.expected,if c.lines {"lines"} else {"documents"},
                c.missing,c.unexpected,c.changed,c.duplicates,c.incomplete).unwrap();
            if c.empty_expected != 0 {
                writeln!(
                    out,
                    "     {} of {} expected empty collections confirmed",
                    c.empty_confirmed, c.empty_expected
                )
                .unwrap();
            }
            if let Some(t) = &c.control {
                writeln!(
                    out,
                    "     {}   {} groups   {} invalid   {} short   {} excess   {} unassigned",
                    t.schema, t.groups, t.invalid, t.short, t.excess, t.unassigned
                )
                .unwrap();
            }
            for s in &c.samples {
                write!(out, "     {}", s.issue).unwrap();
                for (label, n) in [
                    ("expected", s.expected),
                    ("document", s.document),
                    ("line", s.line),
                    ("column", s.column),
                ] {
                    if let Some(n) = n {
                        write!(out, "   {label} {n}").unwrap();
                    }
                }
                out.push('\n');
            }
        }
        out.push_str("Only the selected columns are compared. Verify the source list and its date separately.\n");
        out
    }
}
