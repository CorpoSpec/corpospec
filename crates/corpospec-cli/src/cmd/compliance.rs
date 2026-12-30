use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use corpospec_ontology::{
    ComplianceCheckResult, ComplianceCheckStatus, ComplianceChecker, ComplianceFramework,
};

use crate::output::{self, OutputFormat};

/// CLI-level framework argument (maps to ontology ComplianceFramework).
#[derive(Debug, Clone, clap::ValueEnum)]
pub enum FrameworkArg {
    Soc2,
    Gdpr,
}

impl From<&FrameworkArg> for ComplianceFramework {
    fn from(arg: &FrameworkArg) -> Self {
        match arg {
            FrameworkArg::Soc2 => ComplianceFramework::Soc2,
            FrameworkArg::Gdpr => ComplianceFramework::Gdpr,
        }
    }
}

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    framework: &FrameworkArg,
    format: OutputFormat,
) -> Result<()> {
    super::analytics::Records::open(root, corpospec_dir_name)?;
    let corpospec_dir = root.join(corpospec_dir_name);
    let file_paths = corpospec_bridge::scan_file_paths(&corpospec_dir)
        .with_context(|| format!("scanning {} directory", corpospec_dir.display()))?;

    let ontology_framework = ComplianceFramework::from(framework);
    let result = ComplianceChecker::check(&ontology_framework, &file_paths);

    match format {
        OutputFormat::Text => print_text(&result),
        _ => output::render(
            &super::analytics::with_details(
                &result,
                serde_json::json!({"scope":"file_presence_only","note":SCOPE}),
            )?,
            format,
        )?,
    }
    Ok(())
}

const SCOPE: &str = "Path coverage only. Nonempty files count as present. Contents and control effectiveness are unverified.";
fn print_text(result: &ComplianceCheckResult) {
    println!("{}", "Compliance Assessment".bold());
    println!();
    println!("  {SCOPE}");
    println!("  Framework:       {:?}", result.framework);
    println!("  Path score     : {}", result.readiness_score);
    println!(
        "  Controls:        {}/{}",
        result.controls_present, result.controls_total
    );
    println!();

    for control in &result.controls {
        let status_str = match control.status {
            ComplianceCheckStatus::Present => "PRESENT".green().to_string(),
            ComplianceCheckStatus::Missing => "MISSING".red().to_string(),
            ComplianceCheckStatus::Partial => "RELATED PATH".yellow().to_string(),
        };
        println!("  [{}] {} — {}", status_str, control.id, control.name);
    }

    if !result.next_steps.is_empty() {
        println!();
        println!("  Next Steps:");
        for step in &result.next_steps {
            println!("    - {}", step);
        }
    }
}
