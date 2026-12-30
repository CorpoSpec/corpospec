use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use colored::Colorize;

use corpospec_report::config::{ReportConfig, ReportProfile, SectionId};
use corpospec_report::coverage;
use corpospec_report::generate;

#[derive(Parser)]
#[command(
    name = "corpospec-report",
    about = "Generate PDF company briefings from CorpoSpec data"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Generate a PDF report from a .corpospec directory
    Generate {
        /// Path to the repository root containing .corpospec/
        #[arg(default_value = ".")]
        root: PathBuf,

        /// Output PDF file path
        #[arg(short, long, default_value = "company-briefing.pdf")]
        output: PathBuf,

        /// Path to template directory (auto-detected if not specified)
        #[arg(long)]
        template_dir: Option<PathBuf>,

        /// Additional font directory for Typst (defaults to {root}/{corpospec-dir}/brand/fonts)
        #[arg(long)]
        font_path: Option<PathBuf>,

        /// CorpoSpec directory name within the repository root (e.g. .corpospec, or `acme` under examples)
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,

        /// Report profile: founder-briefing, monthly-update, board-pack, data-room
        #[arg(long, default_value = "founder-briefing")]
        profile: String,

        /// Comma-separated section IDs to include (overrides profile defaults)
        #[arg(long)]
        sections: Option<String>,

        /// Comma-separated section IDs defining render order (reorders without changing selection)
        #[arg(long)]
        section_order: Option<String>,

        /// Period filter: YYYY-QN (quarter), YYYY-MM (month), YYYY (year)
        #[arg(long)]
        period: Option<String>,
    },

    /// Verify schema coverage of the data model (every canonical JSON-schema
    /// field has a matching Rust model field). Template rendering coverage is
    /// verified separately by the corpospec-report integration tests, not by
    /// this command.
    Coverage {
        /// Path to the repository root containing schemas/
        #[arg(default_value = ".")]
        root: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Some(CliCommand::Generate {
            root,
            output,
            template_dir,
            font_path,
            corpospec_dir,
            profile,
            sections,
            section_order,
            period,
        }) => {
            let config = match build_config(
                &profile,
                sections.as_deref(),
                section_order.as_deref(),
                period,
            ) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{} {}", "error:".red().bold(), e);
                    return ExitCode::from(2);
                }
            };

            generate::run_generate(
                &root,
                &output,
                template_dir.as_deref(),
                font_path.as_deref(),
                false,
                &config,
                Some(&corpospec_dir),
            )
            .map_err(anyhow::Error::from)
        }
        Some(CliCommand::Coverage { root }) => {
            coverage::run_coverage_report(&root.join("schemas")).map_err(anyhow::Error::from)
        }
        None => {
            eprintln!("Usage: corpospec-report <generate|coverage> [options]");
            eprintln!("Run with --help for details.");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{} {:#}", "error:".red().bold(), e);
            ExitCode::from(1)
        }
    }
}

fn build_config(
    profile_str: &str,
    sections_str: Option<&str>,
    section_order_str: Option<&str>,
    period: Option<String>,
) -> Result<ReportConfig, String> {
    let profile: ReportProfile = profile_str.parse()?;
    let mut config = ReportConfig::from_profile(profile);

    // --sections overrides the profile default section list
    if let Some(sections) = sections_str {
        let parsed: Result<Vec<SectionId>, String> =
            sections.split(',').map(|s| s.trim().parse()).collect();
        config.sections = parsed?;
    }

    // --section-order reorders the existing sections
    if let Some(order) = section_order_str {
        let order_ids: Result<Vec<SectionId>, String> =
            order.split(',').map(|s| s.trim().parse()).collect();
        let order_ids = order_ids?;

        // Reorder: sections in order_ids come first (in specified order),
        // then remaining sections in their original order.
        let mut reordered = Vec::new();
        for id in &order_ids {
            if config.sections.contains(id) {
                reordered.push(*id);
            }
        }
        for id in &config.sections {
            if !reordered.contains(id) {
                reordered.push(*id);
            }
        }
        config.sections = reordered;
    }

    if let Some(p) = period {
        config = config.with_period(p);
    }

    Ok(config)
}
