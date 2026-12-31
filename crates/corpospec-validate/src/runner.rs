use clap::{Parser, Subcommand};
use colored::Colorize;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::collect::collect_yaml_files;
use crate::error::{ValidationError, ValidationResult as Result};
use crate::layers::{
    bdr_completeness::layer5_with_records, cross_references::layer3_with_schemas,
    domain_consistency::layer4_for_root, layer1_yaml_syntax, layer2_schema_validation,
    layer6_scalar_style, layer7_company_completeness,
};
use crate::schemas::all_schemas;

/// Severity tier for a company completeness insight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum InsightSeverity {
    /// Critical gap — limits CorpoSpec usefulness.
    Suggestion,
    /// Valuable but functional without it.
    Info,
    /// Educational — explains what could exist.
    Hint,
}

/// Category of a company completeness insight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum InsightCategory {
    /// Entire pillar missing.
    Pillar,
    /// Expected file within a pillar missing.
    File,
    /// Optional field within an existing file not populated.
    Field,
}

/// A single company completeness insight.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub struct Insight {
    pub severity: InsightSeverity,
    pub category: InsightCategory,
    /// Path to the missing element, e.g. "financials/model.yaml" or "entity/company.yaml:/address".
    pub path: String,
    /// What is missing.
    pub message: String,
    /// Why it matters.
    pub reason: String,
}

/// Filter for Layer 7 insight output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum InsightFilter {
    /// Show all insights (suggestion + info + hint).
    All,
    /// Show only suggestions.
    Suggestions,
    /// Suppress Layer 7 entirely.
    None,
}

/// Structured validation report for programmatic consumers.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub struct ValidationReport {
    pub layers: Vec<LayerResult>,
    pub total_errors: usize,
    pub total_warnings: usize,
    pub total_insights: usize,
    pub passed: bool,
}

/// Result of a single validation layer.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub struct LayerResult {
    pub layer: u8,
    pub name: String,
    pub passed: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub insights: Vec<Insight>,
    pub file_count: Option<usize>,
}

#[derive(Parser)]
#[command(name = "corpospec-validate", version)]
#[command(about = "Validate a CorpoSpec repository against JSON Schema and consistency rules.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Validate the CorpoSpec repository (default when no subcommand given).
    Validate {
        /// Root directory of the CorpoSpec repository.
        #[arg(default_value = ".")]
        root: PathBuf,

        /// Run only a specific validation layer (1-7). Omit to run all.
        #[arg(long)]
        layer: Option<u8>,

        /// Custom CorpoSpec directory name (default: .corpospec).
        #[arg(long, default_value = ".corpospec")]
        corpospec_dir: String,

        /// Control Layer 7 (Company Completeness) insight output.
        #[arg(long, value_enum, default_value = "all")]
        insights: InsightFilter,
    },

    /// Generate JSON Schema files to schemas/ for editor support.
    GenerateSchemas {
        /// Root directory of the CorpoSpec repository.
        #[arg(default_value = ".")]
        root: PathBuf,
    },
}

/// Orchestrate all validation layers. Returns Ok(true) on success, Ok(false) on validation failure.
pub fn run(cli: &Cli) -> Result<bool> {
    match &cli.command {
        Some(Command::Validate {
            root,
            layer,
            corpospec_dir,
            insights,
        }) => run_validate(root, *layer, corpospec_dir, *insights),
        Some(Command::GenerateSchemas { root }) => run_generate_schemas(root),
        // Default: validate with root "." and all layers.
        None => run_validate(&PathBuf::from("."), None, ".corpospec", InsightFilter::All),
    }
}

fn run_validate(
    root: &Path,
    layer: Option<u8>,
    corpospec_dir: &str,
    insights: InsightFilter,
) -> Result<bool> {
    let report = run_structured_with_dir(root, layer, corpospec_dir, insights)?;

    // Print file count
    let file_count = report
        .layers
        .first()
        .and_then(|l| l.file_count)
        .unwrap_or(0);
    println!(
        "{} Found {} YAML files to validate.\n",
        "INFO".blue().bold(),
        file_count
    );

    // Print each layer's results
    for lr in &report.layers {
        if lr.layer <= 6 {
            if lr.errors.is_empty() && lr.warnings.is_empty() {
                println!(
                    "{} Layer {} ({}): passed.",
                    "PASS".green().bold(),
                    lr.layer,
                    lr.name
                );
            }
            for msg in &lr.errors {
                eprintln!("{} {}", "FAIL".red().bold(), msg);
            }
            for msg in &lr.warnings {
                eprintln!("{} {}", "WARN".yellow().bold(), msg);
            }
        } else if lr.layer == 7 && !lr.insights.is_empty() {
            // Layer 7: Company Completeness insights
            let sugg_count = lr
                .insights
                .iter()
                .filter(|i| i.severity == InsightSeverity::Suggestion)
                .count();
            let info_count = lr
                .insights
                .iter()
                .filter(|i| i.severity == InsightSeverity::Info)
                .count();
            let hint_count = lr
                .insights
                .iter()
                .filter(|i| i.severity == InsightSeverity::Hint)
                .count();

            let mut parts = Vec::new();
            if sugg_count > 0 {
                parts.push(format!("{} suggestions", sugg_count));
            }
            if info_count > 0 {
                parts.push(format!("{} info", info_count));
            }
            if hint_count > 0 {
                parts.push(format!("{} hint", hint_count));
            }

            println!(
                "\n{} Layer {} ({}): {}",
                "HINT".dimmed().bold(),
                lr.layer,
                lr.name,
                parts.join(", ")
            );
            println!();

            for insight in &lr.insights {
                let colored_tag = match insight.severity {
                    InsightSeverity::Suggestion => "SUGG".cyan().bold(),
                    InsightSeverity::Info => "INFO".blue().bold(),
                    InsightSeverity::Hint => "HINT".dimmed().bold(),
                };
                println!("{}  {}", colored_tag, insight.message);
                println!("      {}", insight.reason);
            }
        }
    }

    // Summary
    println!();
    if report.passed {
        if report.total_insights > 0 {
            println!(
                "{} All validations passed. {} warnings. {} insights.",
                "SUCCESS".green().bold(),
                report.total_warnings,
                report.total_insights,
            );
        } else {
            println!(
                "{} All validations passed. {} warnings.",
                "SUCCESS".green().bold(),
                report.total_warnings
            );
        }
    } else {
        println!(
            "{} {} errors, {} warnings.",
            "FAILED".red().bold(),
            report.total_errors,
            report.total_warnings
        );
    }

    Ok(report.passed)
}

/// Builder-style wrapper around [`run_structured_with_dir`].
///
/// Programmatic consumers (for example the MCP scaffold subsystem) need to
/// assemble a validation run piece by piece — picking a single layer or
/// suppressing insights — without touching the CLI-shaped free functions.
/// `ValidatorRunner` is the typed surface for that: all setters consume
/// `self` and return `Self`, and [`run`](ValidatorRunner::run) dispatches to
/// the existing implementation.
pub struct ValidatorRunner {
    layer: Option<u8>,
    corpospec_dir: String,
    insights: InsightFilter,
}

impl Default for ValidatorRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ValidatorRunner {
    /// Create a runner that will execute every layer against `.corpospec`
    /// with [`InsightFilter::All`].
    pub fn new() -> Self {
        Self {
            layer: None,
            corpospec_dir: ".corpospec".to_string(),
            insights: InsightFilter::All,
        }
    }

    /// Restrict execution to a single layer (1-7). `None` runs every layer.
    pub fn with_layer(mut self, layer: Option<u8>) -> Self {
        self.layer = layer;
        self
    }

    /// Control Layer 7 insight filtering. [`InsightFilter::None`] suppresses
    /// the layer entirely.
    pub fn with_insights(mut self, filter: InsightFilter) -> Self {
        self.insights = filter;
        self
    }

    /// Override the corpospec directory name (defaults to `.corpospec`).
    pub fn with_corpospec_dir(mut self, dir: impl Into<String>) -> Self {
        self.corpospec_dir = dir.into();
        self
    }

    /// Execute the configured run. Forwards to [`run_structured_with_dir`].
    pub fn run(self, root: &Path) -> Result<ValidationReport> {
        run_structured_with_dir(root, self.layer, &self.corpospec_dir, self.insights)
    }
}

/// Run validation and return structured results instead of printing.
pub fn run_structured(root: &Path, layer: Option<u8>) -> Result<ValidationReport> {
    run_structured_with_dir(root, layer, ".corpospec", InsightFilter::All)
}

/// Run validation with a custom corpospec directory name.
pub fn run_structured_with_dir(
    root: &Path,
    layer: Option<u8>,
    corpospec_dir: &str,
    insights: InsightFilter,
) -> Result<ValidationReport> {
    match layer {
        Some(7) if insights == InsightFilter::None => {
            return Err(ValidationError::msg(
                "Cannot run layer 7 with insights disabled. Select all insights or suggestions.",
            ));
        }
        Some(n) if !(1..=7).contains(&n) => {
            return Err(ValidationError::msg(format!(
                "Invalid layer {n}. Choose a layer from 1 to 7."
            )));
        }
        _ => {}
    }
    let root = root.canonicalize().map_err(|source| {
        ValidationError::msg(format!("Cannot resolve repository root: {source}"))
    })?;
    let data_root = root.join(corpospec_dir);

    if !data_root.is_dir() {
        return Err(ValidationError::msg(format!(
            "{corpospec_dir} directory not found at {}",
            root.display()
        )));
    }

    let selected = |n| layer.is_none_or(|value| value == n);
    let yaml_files = collect_yaml_files(&data_root)?;
    let mut layers = Vec::new();

    // Layers 5 and 6 read Markdown and raw YAML respectively. The other
    // passes need parsed YAML and must expose failures from that prerequisite.
    let parsed = if matches!(layer, Some(5 | 6)) {
        Vec::new()
    } else {
        let (parsed, errors, warnings) = layer1_yaml_syntax(&yaml_files);
        if selected(1) || !errors.is_empty() || !warnings.is_empty() {
            layers.push(LayerResult::diagnostics(
                1,
                "YAML Syntax",
                (errors, warnings),
            ));
        }
        parsed
    };

    if selected(2) || selected(3) {
        let schemas = all_schemas();
        if selected(2) {
            layers.push(LayerResult::diagnostics(
                2,
                "Schema Validation",
                layer2_schema_validation(&parsed, &schemas, &data_root),
            ));
        }
        if selected(3) {
            layers.push(LayerResult::diagnostics(
                3,
                "Cross-References",
                layer3_with_schemas(&parsed, &data_root, &schemas),
            ));
        }
    }
    if selected(4) {
        let (mut errors, warnings) = layer4_for_root(&parsed, &data_root);
        crate::layers::foundation::validate(&parsed, &data_root, &mut errors);
        layers.push(LayerResult::diagnostics(
            4,
            "Domain Consistency",
            (errors, warnings),
        ));
    }
    if selected(5) {
        layers.push(LayerResult::diagnostics(
            5,
            "BDR Completeness",
            layer5_with_records(&data_root, &parsed),
        ));
    }
    if selected(6) {
        layers.push(LayerResult::diagnostics(
            6,
            "Scalar Style",
            layer6_scalar_style(&yaml_files),
        ));
    }
    if selected(7) && insights != InsightFilter::None {
        layers.push(LayerResult {
            layer: 7,
            name: "Company Completeness".to_owned(),
            passed: true,
            errors: vec![],
            warnings: vec![],
            insights: layer7_company_completeness(&parsed, &data_root, insights),
            file_count: None,
        });
    }

    if let Some(first) = layers.first_mut() {
        first.file_count = Some(yaml_files.len());
    }
    Ok(ValidationReport {
        passed: layers.iter().all(|l| l.passed),
        total_errors: layers.iter().map(|l| l.errors.len()).sum(),
        total_warnings: layers.iter().map(|l| l.warnings.len()).sum(),
        total_insights: layers.iter().map(|l| l.insights.len()).sum(),
        layers,
    })
}

impl LayerResult {
    fn diagnostics(layer: u8, name: &str, (errors, warnings): (Vec<String>, Vec<String>)) -> Self {
        Self {
            layer,
            name: name.to_owned(),
            passed: errors.is_empty(),
            errors,
            warnings,
            insights: vec![],
            file_count: None,
        }
    }
}

fn run_generate_schemas(root: &Path) -> Result<bool> {
    let root = root.canonicalize().map_err(|source| {
        ValidationError::msg(format!("Cannot resolve repository root: {source}"))
    })?;
    let schemas_dir = root.join("schemas");
    fs::create_dir_all(&schemas_dir).map_err(|source| ValidationError::io(&schemas_dir, source))?;

    let schemas = all_schemas();
    let mut count = 0;
    for (slug, value) in &schemas {
        let filename = format!("{slug}.schema.json");
        let path = schemas_dir.join(&filename);
        let content = serde_json::to_string_pretty(value)?;
        fs::write(&path, content).map_err(|source| ValidationError::io(&path, source))?;
        count += 1;
    }

    println!(
        "{} Generated {} schema files in {}",
        "SUCCESS".green().bold(),
        count,
        schemas_dir.display()
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::fs;
    use tempfile::TempDir;

    /// Create a minimal valid repo with data inside .corpospec/.
    /// Uses a path unmapped by schema_for_path so Layer 2 skips it.
    fn create_minimal_valid_repo(dir: &TempDir) {
        let data_root = dir.path().join(".corpospec");

        // journal/ has no schema mapping, so Layer 2 skips it.
        let journal_dir = data_root.join("journal");
        fs::create_dir_all(&journal_dir).unwrap();
        fs::write(journal_dir.join("2026-01-01.yaml"), "title: test entry").unwrap();
    }

    #[test]
    fn run_succeeds_on_valid_repo() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);

        let cli = Cli {
            command: Some(Command::Validate {
                root: dir.path().to_path_buf(),
                layer: None,
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let result = run(&cli).unwrap();
        assert!(result);
    }

    #[test]
    fn run_fails_when_corpospec_dir_missing() {
        let dir = TempDir::new().unwrap();
        let cli = Cli {
            command: Some(Command::Validate {
                root: dir.path().to_path_buf(),
                layer: None,
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let result = run(&cli);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains(".corpospec"));
    }

    #[test]
    fn run_fails_on_nonexistent_root() {
        let cli = Cli {
            command: Some(Command::Validate {
                root: TempDir::new().unwrap().path().join("missing"),
                layer: None,
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let result = run(&cli);
        assert!(result.is_err());
    }

    #[test]
    fn run_respects_layer_filter() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);

        let cli = Cli {
            command: Some(Command::Validate {
                root: dir.path().to_path_buf(),
                layer: Some(1),
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let result = run(&cli).unwrap();
        assert!(result);
    }

    #[test]
    fn run_reports_failure_on_invalid_yaml() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);

        // Add an invalid YAML file inside .corpospec/.
        let bad_dir = dir.path().join(".corpospec").join("bad");
        fs::create_dir_all(&bad_dir).unwrap();
        fs::write(bad_dir.join("broken.yaml"), "key: [invalid").unwrap();

        let cli = Cli {
            command: Some(Command::Validate {
                root: dir.path().to_path_buf(),
                layer: Some(1),
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let result = run(&cli).unwrap();
        assert!(!result);
    }

    #[test]
    fn run_each_layer_individually() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);

        for l in 1..=7 {
            let cli = Cli {
                command: Some(Command::Validate {
                    root: dir.path().to_path_buf(),
                    layer: Some(l),
                    corpospec_dir: ".corpospec".to_string(),
                    insights: InsightFilter::All,
                }),
            };
            let result = run(&cli).unwrap();
            assert!(result, "Layer {} should pass on valid repo", l);
        }
    }

    /// A bare `corpospec-validate` (no subcommand) must behave exactly like
    /// `corpospec-validate validate` with clap's declared defaults: root
    /// `"."`, all layers, `.corpospec`, `InsightFilter::All`.
    ///
    /// Asserted by equivalence rather than by inspecting the dispatch, so it
    /// holds without depending on what the working directory contains: if the
    /// `None` arm ever drifts to another subcommand or a different corpospec
    /// directory name, the two outcomes diverge here instead of silently
    /// changing what the bare invocation does.
    #[test]
    fn run_default_command_matches_explicit_validate_defaults() {
        fn outcome(cli: &Cli) -> std::result::Result<bool, String> {
            run(cli).map_err(|e| e.to_string())
        }

        let default_arm = outcome(&Cli { command: None });
        let explicit_arm = outcome(&Cli {
            command: Some(Command::Validate {
                root: PathBuf::from("."),
                layer: None,
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        });

        assert_eq!(
            default_arm, explicit_arm,
            "the no-subcommand arm must dispatch to Validate with clap's defaults"
        );
    }

    #[test]
    fn generate_schemas_creates_files() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();

        let cli = Cli {
            command: Some(Command::GenerateSchemas {
                root: dir.path().to_path_buf(),
            }),
        };
        let result = run(&cli).unwrap();
        assert!(result);

        let schemas_dir = dir.path().join("schemas");
        assert!(schemas_dir.is_dir());

        let count = fs::read_dir(&schemas_dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".schema.json")
            })
            .count();
        assert_eq!(count, 198);
    }

    #[test]
    fn generate_schemas_files_are_valid_json() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();

        let cli = Cli {
            command: Some(Command::GenerateSchemas {
                root: dir.path().to_path_buf(),
            }),
        };
        run(&cli).unwrap();

        let schemas_dir = dir.path().join("schemas");
        for entry in fs::read_dir(&schemas_dir).unwrap() {
            let entry = entry.unwrap();
            let content = fs::read_to_string(entry.path()).unwrap();
            let parsed: std::result::Result<Value, _> = serde_json::from_str(&content);
            assert!(parsed.is_ok(), "Invalid JSON in {}", entry.path().display());
        }
    }

    #[test]
    fn run_structured_on_valid_repo() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured(dir.path(), None).unwrap();
        assert!(report.passed);
        assert_eq!(report.total_errors, 0);
        // 6 validation layers + 1 insight layer
        assert_eq!(report.layers.len(), 7);
    }

    #[test]
    fn run_structured_single_layer() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured(dir.path(), Some(1)).unwrap();
        assert!(report.passed);
        assert_eq!(report.layers.len(), 1);
        assert_eq!(report.layers[0].layer, 1);
    }

    #[test]
    fn run_structured_reports_errors() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let bad_dir = dir.path().join(".corpospec").join("bad");
        fs::create_dir_all(&bad_dir).unwrap();
        fs::write(bad_dir.join("broken.yaml"), "key: [invalid").unwrap();
        let report = run_structured(dir.path(), Some(1)).unwrap();
        assert!(!report.passed);
        assert!(report.total_errors > 0);
    }

    #[test]
    fn run_structured_missing_corpospec_dir() {
        let dir = TempDir::new().unwrap();
        let result = run_structured(dir.path(), None);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains(".corpospec"));
    }

    #[test]
    fn custom_directory_names_are_literal_for_all_layers() {
        let dir = TempDir::new().unwrap();
        let data = dir.path().join("company[1]");
        fs::create_dir_all(data.join("governance/decisions")).unwrap();
        fs::write(
            data.join("governance/decisions/0001-missing.md"),
            "No frontmatter",
        )
        .unwrap();
        fs::create_dir_all(data.join("people/team")).unwrap();
        fs::write(
            data.join("people/team/member.yaml"),
            "id: people/team/member",
        )
        .unwrap();
        fs::write(data.join("manifest.yaml"), "pillars: [people]").unwrap();
        let report = ValidatorRunner::new()
            .with_corpospec_dir("company[1]")
            .run(dir.path())
            .unwrap();
        assert_eq!(report.layers[0].file_count, Some(2));
        assert!(
            report.layers[4]
                .errors
                .iter()
                .any(|e| e.contains("0001-missing.md"))
        );
        assert!(
            !report.layers[6]
                .insights
                .iter()
                .any(|i| i.path == "people/" || i.path == "people/team/*.yaml")
        );
    }

    #[test]
    fn structured_selection_checks_prerequisites_and_keeps_valid_files() {
        let dir = TempDir::new().unwrap();
        let data = dir.path().join(".corpospec");
        fs::create_dir_all(data.join("entity")).unwrap();
        fs::write(data.join("manifest.yaml"), "id: [").unwrap();
        fs::write(data.join("entity/company.yaml"), "{}").unwrap();
        for layer in [2, 3, 4, 7] {
            let report = ValidatorRunner::new()
                .with_layer(Some(layer))
                .run(dir.path())
                .unwrap();
            assert!(!report.passed, "layer {layer}");
            assert_eq!(report.layers[0].file_count, Some(2));
            assert_eq!(report.layers[0].layer, 1);
            assert_eq!(report.layers[0].errors.len(), 1);
            assert_eq!(report.layers[1].layer, layer);
            if layer == 2 {
                assert!(
                    report.layers[1]
                        .errors
                        .iter()
                        .any(|e| e.contains("company.yaml"))
                );
            }
            assert_eq!(
                report.total_errors,
                report.layers.iter().map(|l| l.errors.len()).sum::<usize>()
            );
        }
        for layer in [5, 6] {
            let report = run_structured(dir.path(), Some(layer)).unwrap();
            assert_eq!(report.layers.len(), 1);
            assert_eq!(report.layers[0].layer, layer);
        }
    }

    #[test]
    fn structured_selection_rejects_unknown_layers() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        for layer in [0, 8, 255] {
            assert!(matches!(
                run_structured(dir.path(), Some(layer)),
                Err(ValidationError::Other(message)) if message.contains(&format!("Invalid layer {layer}"))
            ));
        }
        let no_insights = ValidatorRunner::new()
            .with_layer(Some(7))
            .with_insights(InsightFilter::None);
        assert!(matches!(
            no_insights.run(dir.path()),
            Err(ValidationError::Other(message)) if message.contains("insights disabled")
        ));
    }

    #[test]
    fn run_structured_each_layer_individually() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        for l in 1..=7 {
            let report = run_structured(dir.path(), Some(l)).unwrap();
            assert!(report.passed, "Layer {} should pass on valid repo", l);
            assert_eq!(report.layers.len(), 1);
            assert_eq!(report.layers[0].layer, l);
            assert_eq!(report.layers[0].file_count, Some(1));
            assert!(!report.layers[0].name.is_empty());
        }
    }

    #[test]
    fn run_structured_layer1_file_count() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured(dir.path(), Some(1)).unwrap();
        assert_eq!(report.layers[0].file_count, Some(1));
    }

    #[test]
    fn run_structured_layer7_insights_never_affect_passed() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured(dir.path(), Some(7)).unwrap();
        assert!(report.passed);
        assert_eq!(report.total_errors, 0);
        // Layer 7 should produce insights on a minimal repo
        assert!(report.total_insights > 0);
    }

    #[test]
    fn run_structured_insights_none_suppresses_layer7() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report =
            run_structured_with_dir(dir.path(), None, ".corpospec", InsightFilter::None).unwrap();
        assert!(report.passed);
        // Layer 7 should not appear
        assert!(!report.layers.iter().any(|l| l.layer == 7));
        assert_eq!(report.total_insights, 0);
    }

    #[test]
    fn run_structured_insights_suggestions_filters() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured_with_dir(
            dir.path(),
            Some(7),
            ".corpospec",
            InsightFilter::Suggestions,
        )
        .unwrap();
        // All remaining insights should be suggestions only
        for insight in &report.layers[0].insights {
            assert_eq!(insight.severity, InsightSeverity::Suggestion);
        }
    }

    #[test]
    fn run_structured_validation_report_serializes() {
        let dir = TempDir::new().unwrap();
        create_minimal_valid_repo(&dir);
        let report = run_structured(dir.path(), Some(1)).unwrap();
        let json = serde_json::to_value(&report).unwrap();
        assert!(json.get("total_errors").is_some());
        assert!(json.get("total_warnings").is_some());
        assert!(json.get("total_insights").is_some());
        assert!(json.get("passed").is_some());
    }
}
