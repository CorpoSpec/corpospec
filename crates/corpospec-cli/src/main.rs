use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use colored::Colorize;

mod cmd;
mod output;

use cmd::compliance::FrameworkArg;
use output::OutputFormat;

#[derive(Parser)]
#[command(name = "corpospec", about = "CorpoSpec Company as Code CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Output format
    #[arg(long, global = true, default_value = "text")]
    format: OutputFormat,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate CorpoSpec repository
    Validate {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// Run only a specific validation layer (1-7)
        #[arg(long)]
        layer: Option<u8>,

        /// CorpoSpec directory name within the repository root (e.g. .corpospec, or `acme` under examples)
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },

    /// Generate reports and check coverage
    Report {
        #[command(subcommand)]
        command: ReportCommand,
    },

    /// Execute or compare value flow scenarios
    Flow {
        #[command(subcommand)]
        command: cmd::flow::Command,
    },

    /// Reconcile projected movements, transaction plans and recorded payments
    Reconcile(cmd::reconcile::Args),

    /// Compose owner flows with atomic intercompany transfers
    Group(cmd::group::Args),

    /// Replay evidence against an approved process map
    Process {
        /// CorpoSpec process map (YAML)
        map: PathBuf,
        /// Ordered activity evidence (JSON)
        events: PathBuf,
        /// Fail if another task is pending
        #[arg(long)]
        require_complete: bool,
        /// Require a specific terminal node, such as release
        #[arg(long)]
        require_end: Option<String>,
    },

    /// Verify and deliver one approved action to a local adapter
    Dispatch(cmd::dispatch::Args),

    /// Financial simulation
    Simulate {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,

        /// YAML file with simulation events
        #[arg(long)]
        events_file: Option<PathBuf>,

        /// Simulation horizon in months
        #[arg(long, default_value = "24")]
        horizon: usize,
    },

    /// Cash runway projection
    Runway {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },

    /// Equity dilution modeling
    Dilution {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,

        /// Investment amount
        #[arg(long)]
        investment: f64,

        /// Pre-money valuation
        #[arg(long)]
        pre_money: f64,

        /// New option pool percentage (0.0–1.0)
        #[arg(long, default_value = "0.0")]
        option_pool: f64,
    },

    /// Compliance readiness check
    Compliance {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,

        /// Compliance framework
        #[arg(long, value_enum)]
        framework: FrameworkArg,
    },

    /// Cross-pillar consistency checks
    Consistency {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },

    /// Projection vs. actual divergence detection
    Divergence {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },

    /// JSON Schema operations
    Schema {
        #[command(subcommand)]
        command: SchemaCommand,
    },

    /// Interactive terminal UI
    Tui {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },

    /// Initialize a new CorpoSpec repository
    Init {
        /// Target directory
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Company identifier (used as entity filename)
        #[arg(long)]
        company_id: String,

        /// ISO 3166-1 alpha-2 jurisdiction code
        #[arg(long, default_value = "US")]
        jurisdiction: String,
    },

    /// Pillar-aware inventory of the CorpoSpec repository
    Tree {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// CorpoSpec directory name within the repository root
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,
    },
}

#[derive(Subcommand)]
enum ReportCommand {
    /// Generate a PDF report
    Generate {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,

        /// Output PDF file path
        #[arg(short, long, default_value = "company-briefing.pdf")]
        output: PathBuf,

        /// Path to template directory
        #[arg(long)]
        template_dir: Option<PathBuf>,

        /// Additional font directory for Typst
        #[arg(long)]
        font_path: Option<PathBuf>,

        /// CorpoSpec directory name within the repository root (e.g. .corpospec, or `acme` under examples)
        #[arg(long)]
        corpospec_dir: Option<String>,
    },

    /// Check schema coverage of the data model (canonical schema fields vs Rust model)
    Coverage {
        /// Path to the repository root containing schemas/
        #[arg(default_value = ".")]
        root: PathBuf,
    },
}

#[derive(Subcommand)]
enum SchemaCommand {
    /// Generate JSON Schema files to schemas/
    Generate {
        /// Path to the repository root
        #[arg(default_value = ".")]
        root: PathBuf,
    },

    /// List all schema slugs
    List,

    /// List file path rules for the published schemas in registry order
    Paths,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let format = cli.format;

    let result = match cli.command {
        Commands::Validate {
            root,
            layer,
            corpospec_dir,
        } => cmd::validate::run(&root, layer, &corpospec_dir, format),

        Commands::Report { command } => match command {
            ReportCommand::Generate {
                root,
                output,
                template_dir,
                font_path,
                corpospec_dir,
            } => cmd::report::run_generate(
                &root,
                &output,
                template_dir.as_deref(),
                font_path.as_deref(),
                corpospec_dir.as_deref(),
                format,
            ),
            ReportCommand::Coverage { root } => cmd::report::run_coverage(&root, format),
        },

        Commands::Flow { command } => cmd::flow::run(command, format),
        Commands::Group(args) => cmd::group::run(args, format),
        Commands::Reconcile(args) => cmd::reconcile::run(args, format),
        Commands::Process {
            map,
            events,
            require_complete,
            require_end,
        } => cmd::process::run(
            &map,
            &events,
            require_complete,
            require_end.as_deref(),
            format,
        ),

        Commands::Dispatch(args) => cmd::dispatch::run(args, format),
        Commands::Simulate {
            root,
            corpospec_dir,
            events_file,
            horizon,
        } => cmd::simulate::run(
            &root,
            &corpospec_dir,
            events_file.as_deref(),
            horizon,
            format,
        ),

        Commands::Runway {
            root,
            corpospec_dir,
        } => cmd::runway::run(&root, &corpospec_dir, format),

        Commands::Dilution {
            root,
            corpospec_dir,
            investment,
            pre_money,
            option_pool,
        } => cmd::dilution::run(
            &root,
            &corpospec_dir,
            investment,
            pre_money,
            option_pool,
            format,
        ),

        Commands::Compliance {
            root,
            corpospec_dir,
            framework,
        } => cmd::compliance::run(&root, &corpospec_dir, &framework, format),

        Commands::Consistency {
            root,
            corpospec_dir,
        } => cmd::consistency::run(&root, &corpospec_dir, format),

        Commands::Divergence {
            root,
            corpospec_dir,
        } => cmd::divergence::run(&root, &corpospec_dir, format),

        Commands::Tui {
            root,
            corpospec_dir,
        } => corpospec_tui::run(root, corpospec_dir).map_err(Into::into),

        Commands::Schema { command } => match command {
            SchemaCommand::Generate { root } => cmd::schema::run_generate(&root, format),
            SchemaCommand::List => cmd::schema::run_list(format),
            SchemaCommand::Paths => cmd::schema::run_paths(format),
        },

        Commands::Init {
            path,
            company_id,
            jurisdiction,
        } => cmd::init::run(&path, &company_id, &jurisdiction),

        Commands::Tree {
            root,
            corpospec_dir,
        } => cmd::tree::run(&root, &corpospec_dir, format),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{} {:#}", "error:".red().bold(), e);
            ExitCode::from(1)
        }
    }
}
