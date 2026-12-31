use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use colored::Colorize;

use corpospec_report::config::build_config;
use corpospec_report::coverage;
use corpospec_report::generate;

#[derive(Parser)]
#[command(
    name = "corpospec-report",
    version,
    about = "Generate PDF company briefings from CorpoSpec data"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Compare complete sets of records and lines with an independent list (private)
    Population {
        #[command(flatten)]
        options: corpospec_report::population::Options,
        #[arg(long)]
        json: bool,
    },
    /// Compare import attempts with an expected set of source rows (private)
    Imports {
        #[command(flatten)]
        options: corpospec_report::imports::Options,
        #[arg(long)]
        json: bool,
    },
    #[cfg(feature = "confirmations")]
    /// Compare local measurements with trusted signed observations (private)
    Confirmations {
        #[command(flatten)]
        options: corpospec_report::confirmations::Options,
        #[arg(long)]
        json: bool,
    },
    /// Age invoices and check reciprocal cash applications by owner and currency (private)
    Collections {
        #[command(flatten)]
        options: corpospec_report::collections::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review disclosed emissions and compare an optional additive impact metric (private)
    Disclosure {
        #[command(flatten)]
        options: corpospec_report::disclosure::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review declared distributions, shareholder units and payment evidence (private)
    Distributions {
        #[command(flatten)]
        options: corpospec_report::distributions::Options,
        #[arg(long)]
        json: bool,
    },
    /// Inspect field summaries, presence and withheld data by record type (private)
    Register {
        #[command(flatten)]
        options: corpospec_report::register::Options,
        #[arg(long)]
        json: bool,
    },
    /// Replay dated entity changes and review outstanding handoffs (private)
    Transition {
        #[command(flatten)]
        options: corpospec_report::transition::Options,
        #[arg(long)]
        json: bool,
    },
    /// Check company outcomes from dated source values, costs and quantities (private)
    Measures {
        #[command(flatten)]
        options: corpospec_report::measures::Options,
        #[arg(long)]
        json: bool,
    },
    /// Reconstruct and compare end-of-day stock by owner, location, item and lot (private)
    Stock {
        #[command(flatten)]
        options: corpospec_report::stock::Options,
        #[arg(long)]
        json: bool,
    },
    /// Check mandatory training for current staff and delivered sessions (private)
    Training {
        #[command(flatten)]
        options: corpospec_report::training::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review dated meeting actions, attendance, minutes and vote counts (private)
    Meetings {
        #[command(flatten)]
        options: corpospec_report::meetings::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review dated procedures, owners and supporting drills (private)
    Readiness {
        #[command(flatten)]
        options: corpospec_report::readiness::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review funded appointments, due tasks and workforce readiness (private)
    Workforce {
        #[command(flatten)]
        options: corpospec_report::workforce::Options,
        #[arg(long)]
        json: bool,
    },
    /// Review retention holds, deadlines and completions as of a date (private)
    Retention {
        #[command(flatten)]
        options: corpospec_report::retention::Options,
        #[arg(long)]
        json: bool,
    },
    /// Replay service bookings, cancellations and attendance as of a date (private)
    Sessions {
        #[command(flatten)]
        options: corpospec_report::sessions::Options,
        #[arg(long)]
        json: bool,
    },
    /// Replay recurring terms, service activity and billing through a date (private)
    Subscriptions {
        #[command(flatten)]
        options: corpospec_report::subscriptions::Options,
        #[arg(long)]
        json: bool,
    },
    /// Trace typed record references and find evidence paths (private)
    Links {
        #[command(flatten)]
        options: corpospec_report::links::Options,
        #[arg(long)]
        json: bool,
    },
    /// Compare trial balances with the posted journal by account (private)
    TrialBalance {
        #[command(flatten)]
        options: corpospec_report::trial_balance::Options,
        #[arg(long)]
        json: bool,
    },
    /// Compare all pillars with governance/model.yaml and the declared manifest
    Pillars {
        #[arg(default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
        /// Require every source to link directly to a target, optionally at every instance
        /// of an exact field. Shared and cross-entity targets qualify. Any broken
        /// reference blocks this review (repeatable, implies --check).
        /// Select a nonempty subset by schema enum or boolean, for example
        /// 'trade-order[side=sell].party=customer'. Quote the full rule.
        #[arg(long, value_name = "SOURCE[.FIELD]=TARGET")]
        require_link: Vec<String>,
        /// Require a valid operating model and all specified minima
        #[arg(long)]
        check: bool,
        #[arg(long)]
        json: bool,
        /// Write a new, value-free offline review
        #[arg(long)]
        html: Option<PathBuf>,
    },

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

    /// Count records using each field, without printing company values
    Fields {
        #[arg(default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
        /// Add a data directory to the field counts (repeatable, relative to root)
        #[arg(long, conflicts_with = "sources")]
        also: Vec<PathBuf>,
        /// Write a new offline catalog of the combined field counts
        #[arg(long, conflicts_with_all = ["schema", "sources"])]
        html: Option<PathBuf>,
        /// Private local index of file and field names, including extensions
        #[arg(long, requires = "json", conflicts_with = "schema")]
        sources: bool,
        /// Inspect all fields of one schema by slug
        #[arg(long)]
        schema: Option<String>,
        /// Emit the complete field inventory as JSON
        #[arg(long)]
        json: bool,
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
        #[cfg(feature = "confirmations")]
        Some(CliCommand::Confirmations { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Collections { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Disclosure { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Distributions { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Register { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Transition { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Population { options, .. }) if options.schema => {
            println!("{}", corpospec_report::population::Plan::schema());
            Ok(())
        }
        Some(CliCommand::Population { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Imports { options, .. }) if options.schema => {
            println!("{}", corpospec_report::imports::Manifest::schema());
            Ok(())
        }
        Some(CliCommand::Imports { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Measures { options, .. }) if options.schema => {
            println!("{}", corpospec_report::measures::Plan::schema());
            Ok(())
        }
        Some(CliCommand::Measures { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Stock { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Training { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Meetings { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Readiness { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Workforce { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Retention { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Sessions { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Subscriptions { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Links { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            options.enforce(&report)?;
            Ok(())
        }),
        Some(CliCommand::TrialBalance { options, json }) => options.run().and_then(|report| {
            if json {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
                println!();
            } else {
                print!("{}", report.text());
            }
            if options.check {
                report.enforce()?;
            }
            Ok(())
        }),
        Some(CliCommand::Pillars {
            root,
            require_link,
            corpospec_dir,
            check,
            html,
            json,
        }) => {
            corpospec_report::pillars::Assessment::with_links(&root, &corpospec_dir, &require_link)
                .and_then(|audit| {
                    if let Some(path) = html {
                        audit.write_html(&path)?;
                    }
                    if json {
                        serde_json::to_writer_pretty(std::io::stdout().lock(), &audit)?;
                        println!();
                    } else {
                        print!("{}", audit.text());
                    }
                    if check || !require_link.is_empty() {
                        audit.enforce()?;
                    }
                    Ok(())
                })
        }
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
        Some(CliCommand::Fields {
            root,
            corpospec_dir,
            sources: true,
            ..
        }) => corpospec_report::inventory::Snapshot::sources(&root.join(corpospec_dir)).and_then(
            |sources| {
                serde_json::to_writer_pretty(std::io::stdout().lock(), &sources)?;
                println!();
                Ok(())
            },
        ),
        Some(CliCommand::Fields {
            root,
            corpospec_dir,
            schema,
            json,
            sources: false,
            also,
            html,
        }) => corpospec_report::inventory::Inventory::collect(
            &root.join(corpospec_dir),
            &also
                .into_iter()
                .map(|dir| root.join(dir))
                .collect::<Vec<_>>(),
        )
        .and_then(|usage| {
            if let Some(path) = html {
                usage.write_catalog(&path)?;
            }
            if json {
                if let Some(slug) = schema {
                    let schema = usage
                        .roots
                        .get(&slug)
                        .ok_or_else(|| anyhow::anyhow!("Unknown schema."))?;
                    println!("{}", serde_json::to_string_pretty(schema)?);
                } else {
                    println!("{}", serde_json::to_string_pretty(&usage)?);
                }
            } else {
                print!("{}", usage.render_text(schema.as_deref())?);
            }
            Ok(())
        }),
        Some(CliCommand::Coverage { root }) => {
            coverage::run_coverage_report(&root.join("schemas")).map_err(anyhow::Error::from)
        }
        None => {
            eprintln!("Usage: corpospec-report <generate|coverage|fields|pillars> [options]");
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
