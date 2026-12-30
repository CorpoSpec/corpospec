use crate::output::{self, OutputFormat};
use anyhow::{Context, Result, bail, ensure};
use corpospec_report::{
    inventory::Snapshot,
    lifecycle::{Assessment, Plan},
};
use std::{fs::File, io::Read, path::PathBuf};

#[derive(clap::Args)]
pub struct Args {
    /// Repository containing the company data directory
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: PathBuf,
    /// Evaluate a JSON lifecycle plan instead of exploring the catalog
    #[arg(long, conflicts_with = "schema")]
    plan: Option<PathBuf>,
    /// Reproducible reference date for freshness checks (YYYY-MM-DD)
    #[arg(long, requires = "plan")]
    as_of: Option<String>,
    /// Fail after reporting if the selected stage has missing or blocked evidence
    #[arg(long, requires = "plan")]
    require: Option<String>,
    /// Compare with another company data directory using the same plan
    #[arg(long, requires = "plan")]
    baseline: Option<PathBuf>,
    /// Earlier reference date (defaults to --as-of for both snapshots)
    #[arg(long,requires_all=["baseline","as_of"])]
    baseline_as_of: Option<String>,
    /// Fail if any observed stage became missing or blocked
    #[arg(long, requires = "baseline")]
    deny_regression: bool,
    /// Create a new, interactive offline field and evidence explorer
    #[arg(long, conflicts_with = "schema")]
    html: Option<PathBuf>,
    /// Print the lifecycle plan input schema
    #[arg(long)]
    schema: bool,
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    if args.schema {
        return output::render(
            &Plan::schema(),
            if matches!(format, OutputFormat::Text) {
                OutputFormat::Json
            } else {
                format
            },
        );
    }
    let snapshot = Snapshot::load(&args.root.join(args.corpospec_dir))?;
    let assessment = if let Some(path) = args.plan {
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Use a regular JSON plan file."
        );
        let mut bytes = Vec::new();
        File::open(path)?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        let plan = Plan::decode(&bytes)?;
        if let Some(earlier) = args.baseline {
            plan.compare(
                &Snapshot::load(&earlier)?,
                &snapshot,
                args.baseline_as_of.as_deref(),
                args.as_of.as_deref(),
            )?
        } else {
            plan.evaluate(&snapshot, args.as_of.as_deref())?
        }
    } else {
        Assessment::explore(&snapshot)
    };
    let required = args
        .require
        .as_deref()
        .map(|id| assessment.observed(id))
        .transpose()?;
    if let Some(path) = args.html {
        let html = snapshot.html(&assessment)?;
        // Never overwrite a record, existing report or symlink target.
        let mut file = File::create_new(&path).context("Choose a new path for the HTML report.")?;
        std::io::Write::write_all(&mut file, html.as_bytes())?;
        file.sync_all()?;
    }
    match format {
        OutputFormat::Text => {
            crate::output::text(|out| {
                writeln!(
                    out,
                    "Company lifecycle   {} records   {} invalid   {} unmapped",
                    assessment.records, assessment.invalid, assessment.unmapped
                )?;
                if assessment.mode == "catalog" {
                    writeln!(
                        out,
                        "Explore record types by purpose. Presence alone cannot establish readiness.\n"
                    )?;
                } else {
                    writeln!(
                        out,
                        "Only the specified checks and dependencies are tested.\n"
                    )?;
                }
                for stage in &assessment.stages {
                    writeln!(
                        out,
                        "{:<10} {:<15} {}",
                        stage.status.label(),
                        stage.id,
                        stage.title
                    )?;
                    if let Some(previous) = stage.previous
                        && previous != stage.status
                    {
                        writeln!(out, "           Previously {}", previous.label())?;
                    }
                    if !stage.blocked_by.is_empty() {
                        writeln!(
                            out,
                            "           Waiting for {}",
                            stage.blocked_by.join(", ")
                        )?;
                    }
                    if assessment.mode == "catalog" {
                        let mut roots = stage
                            .checks
                            .iter()
                            .filter(|c| c.met)
                            .map(|c| format!("{} ({})", c.schema, c.matched))
                            .collect::<Vec<_>>();
                        if roots.is_empty() {
                            roots.push(format!(
                                "Try corpospec report fields --schema {}",
                                stage.checks[0].schema
                            ));
                        }
                        writeln!(out, "           {}", roots.join(", "))?;
                    } else {
                        for c in &stage.checks {
                            let fields = c
                                .failed_fields
                                .iter()
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", ");
                            writeln!(
                                out,
                                "           {:<7} {}   {}/{} matched   {} invalid   {}",
                                if c.met { "Met" } else { "Review" },
                                c.schema,
                                c.matched,
                                c.selected,
                                c.invalid,
                                fields
                            )?;
                        }
                    }
                }

                Ok(())
            })?;
        }
        _ => output::render(&assessment, format)?,
    }
    if args.deny_regression && !assessment.regressions.is_empty() {
        bail!(
            "Previously observed stages lost evidence: {}",
            assessment.regressions.join(", ")
        );
    }
    if required == Some(false) {
        bail!("Required lifecycle stage has missing or blocked evidence.");
    }
    Ok(())
}
