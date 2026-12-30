use std::path::Path;

use anyhow::{Result, bail};

use corpospec_validate::runner;

use crate::output::OutputFormat;

pub fn run(
    root: &Path,
    layer: Option<u8>,
    corpospec_dir: &str,
    format: OutputFormat,
) -> Result<()> {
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
