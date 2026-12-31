use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use colored::Colorize;

mod cmd;
mod output;

use cmd::compliance::FrameworkArg;
use output::OutputFormat;

#[derive(Parser)]
#[command(name = "corpospec", version, about = "CorpoSpec Company as Code CLI")]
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

        #[command(flatten)]
        checks: cmd::validate::Checks,
    },

    /// Generate reports and check coverage
    Report {
        #[command(subcommand)]
        command: ReportCommand,
    },

    /// Explore the company lifecycle or enforce an evidence plan
    Lifecycle(cmd::lifecycle::Args),

    /// Project loan service, conversions, equity, ownership and covenant breaches
    Finance(cmd::close::Program),
    /// Translate entity books, eliminate reciprocal entries and reconcile balances
    Consolidate(cmd::close::Program),
    /// Allocate group equity and income across direct and indirect interests
    Ownership(cmd::reporting::Group),
    /// Schedule adjusting entries and reconcile an adjusted group book
    Adjust(cmd::reporting::Group),
    /// Reconcile signed updates continuously, with a durable checkpoint
    Monitor(cmd::monitor::Args),
    /// Compare cross-border launch scenarios and gate local cash transfers
    Expand(cmd::close::Program),
    /// Verify independently signed cash and operational observations offline
    VerifyEvents(cmd::close::Verify),
    /// Tie two operating plans to the group ledger and independent observations
    Close(cmd::close::Close),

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
        #[command(flatten)]
        cash: cmd::runway::CashOptions,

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
        #[command(flatten)]
        cash: cmd::runway::CashOptions,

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

        /// Scope the cap table to one issuing entity
        #[arg(long)]
        entity: Option<String>,

        /// Investment amount
        #[arg(long)]
        investment: f64,

        /// Pre-money valuation
        #[arg(long)]
        pre_money: f64,

        /// Additional pool as a percentage of post-round shares (0 to less than 100, e.g. 10 for 10%)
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

        /// Review date for contract expiration and metric coverage (YYYY-MM-DD, defaults to today UTC)
        #[arg(long)]
        as_of: Option<String>,

        /// Warn on known scopes older than the metric cadence. Requires an explicit review day
        #[arg(long, requires = "as_of")]
        metric_freshness: bool,

        /// Return a nonzero exit status after reporting consistency errors
        #[arg(long)]
        deny_errors: bool,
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

    /// Compute the expected content_hash for one YAML record without modifying it
    ContentHash { file: PathBuf },

    /// JSON Schema operations
    Schema {
        #[command(subcommand)]
        command: SchemaCommand,
    },

    /// Interactive terminal UI
    Tui(corpospec_tui::Options),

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
    /// Compare complete sets of records and lines with an independent list (private)
    Population(corpospec_report::population::Options),
    /// Compare import attempts with an expected set of source rows (private)
    Imports(corpospec_report::imports::Options),
    /// Compare local measurements with trusted signed observations (private)
    Confirmations(corpospec_report::confirmations::Options),
    /// Age invoices and check reciprocal cash applications by owner and currency (private)
    Collections(corpospec_report::collections::Options),
    /// Review disclosed emissions and compare an optional additive impact metric (private)
    Disclosure(corpospec_report::disclosure::Options),
    /// Review declared distributions, shareholder units and payment evidence (private)
    Distributions(corpospec_report::distributions::Options),
    /// Inspect field summaries, presence and withheld data by record type (private)
    Register(corpospec_report::register::Options),
    /// Replay dated entity changes and review outstanding handoffs (private)
    Transition(corpospec_report::transition::Options),
    /// Compare trial balances with the posted journal by account (private)
    TrialBalance(corpospec_report::trial_balance::Options),
    /// Trace typed record references and find evidence paths (private)
    Links(corpospec_report::links::Options),
    /// Check company outcomes from dated source values, costs and quantities (private)
    Measures(corpospec_report::measures::Options),
    /// Reconstruct and compare end-of-day stock by owner, location, item and lot (private)
    Stock(corpospec_report::stock::Options),
    /// Review retention holds, deadlines and completions as of a date (private)
    Retention(corpospec_report::retention::Options),
    /// Replay service bookings, cancellations and attendance as of a date (private)
    Sessions(corpospec_report::sessions::Options),
    /// Replay recurring terms, service activity and billing through a date (private)
    Subscriptions(corpospec_report::subscriptions::Options),
    /// Check mandatory training for current staff and delivered sessions (private)
    Training(corpospec_report::training::Options),
    /// Review funded appointments, due tasks and workforce readiness (private)
    Workforce(corpospec_report::workforce::Options),
    /// Review dated meeting actions, attendance, minutes and vote counts (private)
    Meetings(corpospec_report::meetings::Options),
    /// Review dated procedures, owners and supporting drills (private)
    Readiness(corpospec_report::readiness::Options),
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
        /// Write a new, value-free offline review
        #[arg(long)]
        html: Option<PathBuf>,
    },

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
        /// Choose founder-briefing, monthly-update, board-pack or data-room
        #[arg(long, default_value = "founder-briefing")]
        profile: String,
        /// Comma-separated section IDs to include
        #[arg(long)]
        sections: Option<String>,
        /// Preferred section order, as comma-separated IDs
        #[arg(long)]
        section_order: Option<String>,
        /// Reporting window (YYYY, YYYY-QN or YYYY-MM)
        #[arg(long)]
        period: Option<String>,
    },

    /// Count records using each field and show unused optional fields
    Fields {
        #[arg(default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: PathBuf,
        /// Add a data directory to the field counts (repeatable, relative to root)
        #[arg(long, conflicts_with = "sources")]
        also: Vec<PathBuf>,
        /// Write a new offline catalog of the combined field counts
        #[arg(long, conflicts_with_all = ["schema", "sources"])]
        html: Option<PathBuf>,
        /// Print a private local index of filenames and supplied field paths
        #[arg(long, conflicts_with = "schema")]
        sources: bool,
        /// Inspect all fields for one published schema
        #[arg(long)]
        schema: Option<String>,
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

    /// Inspect one embedded schema, including nested fields and references
    Show { slug: String },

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
            checks,
        } => cmd::validate::run(&root, layer, &corpospec_dir, format, checks),

        Commands::Report { command } => match command {
            ReportCommand::Generate {
                root,
                output,
                template_dir,
                font_path,
                corpospec_dir,
                profile,
                sections,
                section_order,
                period,
            } => cmd::report::run_generate(
                &root,
                &output,
                template_dir.as_deref(),
                font_path.as_deref(),
                corpospec_dir.as_deref(),
                corpospec_report::config::build_config(
                    &profile,
                    sections.as_deref(),
                    section_order.as_deref(),
                    period,
                ),
                format,
            ),
            ReportCommand::TrialBalance(options) => cmd::report::trial_balance(&options, format),
            ReportCommand::Population(options) => cmd::report::population(&options, format),
            ReportCommand::Imports(options) => cmd::report::imports(&options, format),
            ReportCommand::Confirmations(options) => cmd::report::confirmations(&options, format),
            ReportCommand::Collections(options) => cmd::report::collections(&options, format),
            ReportCommand::Disclosure(options) => cmd::report::disclosure(&options, format),
            ReportCommand::Distributions(options) => cmd::report::distributions(&options, format),
            ReportCommand::Register(options) => cmd::report::register(&options, format),
            ReportCommand::Transition(options) => cmd::report::transition(&options, format),
            ReportCommand::Links(options) => cmd::report::links(&options, format),
            ReportCommand::Measures(options) => cmd::report::measures(&options, format),
            ReportCommand::Stock(options) => cmd::report::stock(&options, format),
            ReportCommand::Retention(options) => cmd::report::retention(&options, format),
            ReportCommand::Sessions(options) => cmd::report::sessions(&options, format),
            ReportCommand::Subscriptions(options) => cmd::report::subscriptions(&options, format),
            ReportCommand::Training(options) => cmd::report::training(&options, format),
            ReportCommand::Workforce(options) => cmd::report::workforce(&options, format),
            ReportCommand::Meetings(options) => cmd::report::meetings(&options, format),
            ReportCommand::Readiness(options) => cmd::report::readiness(&options, format),
            ReportCommand::Pillars {
                root,
                require_link,
                corpospec_dir,
                check,
                html,
            } => cmd::report::pillars(
                &root,
                &corpospec_dir,
                &require_link,
                check,
                html.as_deref(),
                format,
            ),
            ReportCommand::Fields {
                root,
                corpospec_dir,
                schema,
                sources,
                also,
                html,
            } => cmd::report::fields(
                &root.join(corpospec_dir),
                &also
                    .into_iter()
                    .map(|dir| root.join(dir))
                    .collect::<Vec<_>>(),
                html.as_deref(),
                schema.as_deref(),
                sources,
                format,
            ),
            ReportCommand::Coverage { root } => cmd::report::run_coverage(&root, format),
        },

        Commands::Lifecycle(args) => cmd::lifecycle::run(args, format),
        Commands::Finance(args) => cmd::close::finance(args, format),
        Commands::Consolidate(args) => cmd::close::consolidate(args, format),
        Commands::Ownership(args) => cmd::reporting::ownership(args, format),
        Commands::Adjust(args) => cmd::reporting::adjust(args, format),
        Commands::Monitor(args) => cmd::monitor::run(args, format),
        Commands::Expand(args) => cmd::close::expand(args, format),
        Commands::VerifyEvents(args) => cmd::close::verify(args, format),
        Commands::Close(args) => cmd::close::run(args, format),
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
            cash,
            root,
            corpospec_dir,
            events_file,
            horizon,
        } => cmd::simulate::run(
            &root,
            &corpospec_dir,
            events_file.as_deref(),
            horizon,
            cash,
            format,
        ),

        Commands::Runway {
            cash,
            root,
            corpospec_dir,
        } => cmd::runway::run(&root, &corpospec_dir, cash, format),

        Commands::Dilution {
            root,
            corpospec_dir,
            investment,
            pre_money,
            option_pool,
            entity,
        } => cmd::dilution::run(
            &root,
            &corpospec_dir,
            investment,
            pre_money,
            option_pool,
            entity.as_deref(),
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
            as_of,
            metric_freshness,
            deny_errors,
        } => cmd::consistency::run(
            &root,
            &corpospec_dir,
            as_of,
            metric_freshness,
            deny_errors,
            format,
        ),

        Commands::Divergence {
            root,
            corpospec_dir,
        } => cmd::divergence::run(&root, &corpospec_dir, format),

        Commands::Tui(options) => options.run().map_err(Into::into),

        Commands::ContentHash { file } => cmd::schema::hash(&file, format),
        Commands::Schema { command } => match command {
            SchemaCommand::Generate { root } => cmd::schema::run_generate(&root, format),
            SchemaCommand::Show { slug } => cmd::schema::show(&slug, format),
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
