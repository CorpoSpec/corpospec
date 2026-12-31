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
    config: Result<corpospec_report::config::ReportConfig, String>,
    format: OutputFormat,
) -> Result<()> {
    format.require_text("report generate")?;

    let config = config.map_err(anyhow::Error::msg)?;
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
    if !matches!(format, OutputFormat::Text) {
        let report = coverage::inspect(&root.join("schemas"))?;
        crate::output::render(&report, format)?;
        anyhow::ensure!(report.passed, "Schema coverage failed.");
        return Ok(());
    }
    coverage::run_coverage_report(&root.join("schemas")).map_err(anyhow::Error::from)
}

pub fn fields(
    dir: &Path,
    also: &[std::path::PathBuf],
    html: Option<&Path>,
    schema: Option<&str>,
    sources: bool,
    format: OutputFormat,
) -> Result<()> {
    if sources {
        let data = corpospec_report::inventory::Snapshot::sources(dir)?;
        if !matches!(format, OutputFormat::Text) {
            return crate::output::render(&data, format);
        }
        crate::output::text(|out| {
            for source in data {
                writeln!(
                    out,
                    "{:?}   {}   {}",
                    source.file,
                    source.status,
                    source.schema.unwrap_or("local")
                )?;
                for field in source.fields {
                    writeln!(out, "    {field:?}")?;
                }
            }

            Ok(())
        })?;
        return Ok(());
    }
    let inventory = corpospec_report::inventory::Inventory::collect(dir, also)?;
    if let Some(path) = html {
        inventory.write_catalog(path)?;
    }
    if matches!(format, OutputFormat::Text) {
        let text = inventory.render_text(schema)?;
        crate::output::text(|out| out.write_all(text.as_bytes()))?;
    } else if let Some(slug) = schema {
        crate::output::render(
            &inventory
                .roots
                .get(slug)
                .ok_or_else(|| anyhow::anyhow!("Unknown schema. Use corpospec schema list."))?,
            format,
        )?;
    } else {
        crate::output::render(&inventory, format)?;
    }
    Ok(())
}

pub fn pillars(
    root: &Path,
    dir: &str,
    rules: &[String],
    check: bool,
    html: Option<&Path>,
    format: OutputFormat,
) -> Result<()> {
    let audit = corpospec_report::pillars::Assessment::with_links(root, dir, rules)?;
    if let Some(path) = html {
        audit.write_html(path)?;
    }
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(audit.text().as_bytes()))?,
        _ => crate::output::render(&audit, format)?,
    }
    if check || !rules.is_empty() {
        audit.enforce()?;
    }
    Ok(())
}

pub fn trial_balance(
    options: &corpospec_report::trial_balance::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn confirmations(
    options: &corpospec_report::confirmations::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn collections(
    options: &corpospec_report::collections::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn disclosure(
    options: &corpospec_report::disclosure::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn distributions(
    options: &corpospec_report::distributions::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn register(options: &corpospec_report::register::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn transition(
    options: &corpospec_report::transition::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn links(options: &corpospec_report::links::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    options.enforce(&report)?;
    Ok(())
}

pub fn stock(options: &corpospec_report::stock::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn population(
    options: &corpospec_report::population::Options,
    format: OutputFormat,
) -> Result<()> {
    if options.schema {
        return crate::output::render(
            &corpospec_report::population::Plan::schema(),
            OutputFormat::Json,
        );
    }
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn imports(options: &corpospec_report::imports::Options, format: OutputFormat) -> Result<()> {
    if options.schema {
        return crate::output::render(
            &corpospec_report::imports::Manifest::schema(),
            OutputFormat::Json,
        );
    }
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn measures(options: &corpospec_report::measures::Options, format: OutputFormat) -> Result<()> {
    if options.schema {
        return crate::output::render(
            &corpospec_report::measures::Plan::schema(),
            OutputFormat::Json,
        );
    }
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn training(options: &corpospec_report::training::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn meetings(options: &corpospec_report::meetings::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn readiness(
    options: &corpospec_report::readiness::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn workforce(
    options: &corpospec_report::workforce::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn retention(
    options: &corpospec_report::retention::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn sessions(options: &corpospec_report::sessions::Options, format: OutputFormat) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}

pub fn subscriptions(
    options: &corpospec_report::subscriptions::Options,
    format: OutputFormat,
) -> Result<()> {
    let report = options.run()?;
    match format {
        OutputFormat::Text => crate::output::text(|out| out.write_all(report.text().as_bytes()))?,
        _ => crate::output::render(&report, format)?,
    }
    if options.check {
        report.enforce()?;
    }
    Ok(())
}
