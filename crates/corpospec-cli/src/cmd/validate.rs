use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use corpospec_validate::runner;

use crate::output::OutputFormat;

#[derive(clap::Args)]
pub struct Checks {
    /// Round-trip all YAML documents through their registered types before validation.
    #[arg(long)]
    roundtrip: bool,

    /// Require exactly these unregistered YAML paths, one per line (default: none).
    #[arg(long, requires = "roundtrip")]
    unclaimed_file: Option<PathBuf>,

    /// Require at least this many typed YAML documents.
    #[arg(long, requires = "roundtrip")]
    min_typed: Option<usize>,
}

pub fn run(
    root: &Path,
    layer: Option<u8>,
    corpospec_dir: &str,
    format: OutputFormat,
    checks: Checks,
) -> Result<()> {
    if checks.roundtrip {
        let allowed = checks
            .unclaimed_file
            .map(std::fs::read_to_string)
            .transpose()
            .map_err(|_| anyhow::anyhow!("Cannot read --unclaimed-file"))?
            .unwrap_or_default();
        let summary = corpospec_types::roundtrip::inspect(&root.join(corpospec_dir))
            .map_err(anyhow::Error::msg)?;
        summary
            .require(&allowed, checks.min_typed.unwrap_or(0))
            .map_err(anyhow::Error::msg)?;
        if matches!(format, OutputFormat::Text) {
            println!(
                "YAML round-trip passed. {} typed documents, {} unclaimed.",
                summary.typed,
                summary.unclaimed.len()
            );
        }
    }

    if !matches!(format, OutputFormat::Text) {
        let report = runner::ValidatorRunner::new()
            .with_layer(layer)
            .with_corpospec_dir(corpospec_dir)
            .run(root)?;
        crate::output::render(&report, format)?;
        if !report.passed {
            bail!("validation failed");
        }
        return Ok(());
    }

    let cli = runner::Cli {
        command: Some(runner::Command::Validate {
            root: root.to_path_buf(),
            layer,
            corpospec_dir: corpospec_dir.to_string(),
            insights: runner::InsightFilter::All,
        }),
    };

    let success = runner::run(&cli)?;
    if !success {
        bail!("validation failed");
    }

    Ok(())
}
