use std::path::Path;

use anyhow::Result;

use corpospec_report::{coverage, generate};

use crate::output::OutputFormat;

pub fn run_generate(
    root: &Path,
    output: &Path,
    template_dir: Option<&Path>,
    font_path: Option<&Path>,
    corpospec_dir: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    format.require_text("report generate")?;

    let config = corpospec_report::config::ReportConfig::default();
    generate::run_generate(
        root,
        output,
        template_dir,
        font_path,
        false,
        &config,
        corpospec_dir,
    )
    .map_err(anyhow::Error::from)
}

pub fn run_coverage(root: &Path, format: OutputFormat) -> Result<()> {
    format.require_text("report coverage")?;
    coverage::run_coverage_report(&root.join("schemas")).map_err(anyhow::Error::from)
}
